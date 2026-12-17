//! Sessions started from a work item (#489): the item's panel starts them
//! and lists them, and its board card shows where each stands, with the
//! pull request's checks and the sub-sessions under it.

use dioxus::prelude::*;
use protocol::types::{
    ChecksState, PullRequestState, StartWorkSessionRequest, WorkItem, WorkItemPullRequest,
    WorkItemSession, WorkSessionStatus,
};

use crate::ai_elements::dot_matrix::{DotMatrix, DotMatrixState};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{relative, t, tf};
use crate::messages::host_error;
use crate::settings::{Failure, Load, OUTLINE};

const SMALL: &str = "text-xs text-muted-foreground";

pub fn status_label(status: WorkSessionStatus) -> String {
    t(match status {
        WorkSessionStatus::Running => "work.sessions.running",
        WorkSessionStatus::NeedsInput => "work.sessions.needsInput",
        WorkSessionStatus::Review => "work.sessions.review",
        WorkSessionStatus::Done => "work.sessions.done",
        WorkSessionStatus::Idle => "work.sessions.idle",
    })
}

/// The dot pattern that shows `status`.
pub fn dot_state(status: WorkSessionStatus) -> DotMatrixState {
    match status {
        WorkSessionStatus::Running => DotMatrixState::Thinking,
        WorkSessionStatus::NeedsInput => DotMatrixState::Waiting,
        WorkSessionStatus::Review => DotMatrixState::Info,
        WorkSessionStatus::Done => DotMatrixState::Success,
        WorkSessionStatus::Idle => DotMatrixState::Idle,
    }
}

pub fn checks_label(checks: Option<ChecksState>) -> String {
    t(match checks {
        Some(ChecksState::Pending) => "work.sessions.checksPending",
        Some(ChecksState::Passing) => "work.sessions.checksPassing",
        Some(ChecksState::Failing) => "work.sessions.checksFailing",
        None => "work.sessions.checksNone",
    })
}

fn pull_request_state_label(state: PullRequestState) -> String {
    t(match state {
        PullRequestState::Open => "work.sessions.prOpen",
        PullRequestState::Draft => "work.sessions.prDraft",
        PullRequestState::Merged => "work.sessions.prMerged",
        PullRequestState::Closed => "work.sessions.prClosed",
    })
}

/// The sessions in `all` with no parent among them, each with the
/// sub-sessions started under it, oldest first.
pub fn tree(all: &[WorkItemSession]) -> Vec<(WorkItemSession, Vec<WorkItemSession>)> {
    let known = |id: &str| all.iter().any(|s| s.session.id == id);
    all.iter()
        .filter(|s| s.parent_session_id.as_deref().is_none_or(|p| !known(p)))
        .map(|main| {
            let subs = all
                .iter()
                .filter(|s| s.parent_session_id.as_deref() == Some(main.session.id.as_str()))
                .cloned()
                .collect();
            (main.clone(), subs)
        })
        .collect()
}

/// One session's line: its status as dots and words, its title as a link,
/// and when it started and last changed.
#[component]
pub fn SessionLine(session: WorkItemSession) -> Element {
    let label = status_label(session.status);
    let started = relative(session.linked_at);
    let updated = relative(session.session.updated_at);
    let project = session.session.project_id.clone().unwrap_or_default();
    rsx! {
        div {
            class: "flex min-w-0 items-center gap-2",
            "data-session": "{session.session.id}",
            "data-status": session.status.as_str(),
            DotMatrix { state: dot_state(session.status), label: label.clone() }
            span { class: "shrink-0 text-xs font-medium", "{label}" }
            Link {
                class: "min-w-0 truncate text-xs underline-offset-2 hover:underline",
                to: Route::ProjectSession {
                    id: project,
                    session_id: session.session.id.clone(),
                },
                onclick: |e: MouseEvent| e.stop_propagation(),
                "{session.session.title}"
            }
        }
        p { class: SMALL,
            {tf("work.sessions.times", &[("started", &started), ("updated", &updated)])}
        }
    }
}

/// The sessions on a card: each main session with its sub-sessions
/// listed under it.
#[component]
pub fn SessionsSummary(sessions: Vec<WorkItemSession>) -> Element {
    if sessions.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "flex flex-col gap-1", "data-sessions": "true",
            for (main, subs) in tree(&sessions) {
                div { key: "{main.session.id}", class: "flex flex-col gap-1",
                    SessionLine { session: main.clone() }
                    if !subs.is_empty() {
                        ul {
                            class: "flex flex-col gap-1 border-l pl-2",
                            "data-sub-sessions": "{main.session.id}",
                            "aria-label": t("work.sessions.subSessions"),
                            for sub in subs {
                                li { key: "{sub.session.id}", SessionLine { session: sub.clone() } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The pull request's state and checks, linked to its page.
#[component]
pub fn PullRequestStatus(pull_request: WorkItemPullRequest) -> Element {
    let pr = &pull_request.pull_request;
    let number = pr.number.to_string();
    let checks = pull_request.checks;
    let checks_class = match checks {
        Some(ChecksState::Failing) => "text-xs text-destructive",
        Some(ChecksState::Passing) => "text-xs text-emerald-600",
        _ => SMALL,
    };
    rsx! {
        div {
            class: "flex flex-wrap items-center gap-2",
            "data-pull-request": "{number}",
            "data-checks": checks.map(|c| match c {
                ChecksState::Pending => "pending",
                ChecksState::Passing => "passing",
                ChecksState::Failing => "failing",
            }).unwrap_or("none"),
            a {
                class: "text-xs underline underline-offset-2",
                href: "{pr.url}",
                target: "_blank",
                rel: "noopener noreferrer",
                onclick: |e: MouseEvent| e.stop_propagation(),
                {tf("work.sessions.pullRequest", &[("number", &number)])}
            }
            span { class: SMALL, {pull_request_state_label(pr.state)} }
            span { class: checks_class, {checks_label(checks)} }
        }
    }
}

/// The item panel's sessions: Start session, and each session started
/// from the item with a way to start a sub-session under it.
#[component]
pub fn WorkItemSessions(item: WorkItem) -> Element {
    let host = use_host();
    let mut sessions = use_signal(|| Load::<Vec<WorkItemSession>>::Reading);
    let mut error = use_signal(|| None::<String>);
    let mut starting = use_signal(|| false);
    let path = format!("/api/work-items/{}/sessions", item.id);

    let read_host = host.clone();
    let read_path = path.clone();
    let _read = use_resource(move || {
        let host = read_host.clone();
        let path = read_path.clone();
        async move {
            sessions.set(match host.get::<Vec<WorkItemSession>>(&path).await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });

    let start = move |parent: Option<String>| {
        let host = host.clone();
        let path = path.clone();
        error.set(None);
        starting.set(true);
        spawn(async move {
            let body = StartWorkSessionRequest {
                parent_session_id: parent,
                message: None,
            };
            match host.post::<_, WorkItemSession>(&path, &body).await {
                Ok(started) => {
                    if let Load::Ready(all) = &mut *sessions.write() {
                        all.push(started);
                    } else {
                        sessions.set(Load::Ready(vec![started]));
                    }
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            starting.set(false);
        });
    };
    let mut start_main = start.clone();
    let has_repository = item.project_id.is_some();
    rsx! {
        div { class: "flex items-center justify-between gap-2 pt-2",
            h3 { class: "text-sm font-medium", {t("work.sessions.heading")} }
            button {
                class: OUTLINE,
                "data-action": "start-session",
                disabled: !has_repository || starting(),
                onclick: move |_| start_main(None),
                {t("work.sessions.start")}
            }
        }
        if !has_repository {
            p { class: SMALL, {t("work.sessions.needsRepository")} }
        }
        if let Some(why) = error() {
            Failure { text: Some(why) }
        }
        match sessions() {
            Load::Reading => rsx! { p { class: SMALL, {t("work.sessions.reading")} } },
            Load::Failed(why) => rsx! { Failure { text: Some(why) } },
            Load::Ready(all) if all.is_empty() => rsx! { p { class: SMALL, {t("work.sessions.none")} } },
            Load::Ready(all) => rsx! {
                ul { class: "flex flex-col gap-3",
                    for (main, subs) in tree(&all) {
                        li { key: "{main.session.id}", class: "flex flex-col gap-1",
                            SessionLine { session: main.clone() }
                            for sub in subs {
                                div { key: "{sub.session.id}", class: "border-l pl-2",
                                    SessionLine { session: sub.clone() }
                                }
                            }
                            button {
                                class: "self-start text-xs underline underline-offset-2",
                                "data-action": "start-sub-session",
                                disabled: starting(),
                                onclick: {
                                    let mut start = start.clone();
                                    let id = main.session.id.clone();
                                    move |_| start(Some(id.clone()))
                                },
                                {t("work.sessions.startSub")}
                            }
                        }
                    }
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::{ApprovalMode, Session, SessionKind, SessionPullRequest};

    pub fn linked(id: &str, parent: Option<&str>, status: WorkSessionStatus) -> WorkItemSession {
        WorkItemSession {
            work_item_id: "w1".into(),
            session: Session {
                id: id.into(),
                project_id: Some("p1".into()),
                kind: SessionKind::Project,
                folder: None,
                title: format!("Session {id}"),
                created_at: 0,
                updated_at: 0,
                running: status == WorkSessionStatus::Running,
                awaiting_approval: false,
                model: None,
                approval_mode: ApprovalMode::default(),
                work_mode: Default::default(),
                pinned: false,
                archived: false,
                chat_folder_id: None,
                agent: None,
                worktree: None,
            },
            parent_session_id: parent.map(Into::into),
            status,
            linked_at: 0,
        }
    }

    #[test]
    fn sub_sessions_sit_under_the_session_they_started_from() {
        let all = vec![
            linked("a", None, WorkSessionStatus::Running),
            linked("b", Some("a"), WorkSessionStatus::Idle),
            linked("c", Some("gone"), WorkSessionStatus::Review),
        ];
        let tree = tree(&all);
        assert_eq!(
            tree.iter()
                .map(|(main, subs)| (
                    main.session.id.as_str(),
                    subs.iter()
                        .map(|s| s.session.id.as_str())
                        .collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>(),
            vec![("a", vec!["b"]), ("c", vec![])]
        );
    }

    #[derive(Clone, Debug, PartialEq, Routable)]
    enum Harness {
        #[route("/:..segments")]
        Frame { segments: Vec<String> },
    }

    #[component]
    fn Frame(segments: Vec<String>) -> Element {
        let _ = segments;
        rsx! {
            SessionsSummary {
                sessions: vec![
                    linked("a", None, WorkSessionStatus::Running),
                    linked("b", Some("a"), WorkSessionStatus::NeedsInput),
                ],
            }
            PullRequestStatus {
                pull_request: WorkItemPullRequest {
                    pull_request: SessionPullRequest {
                        number: 12,
                        url: "https://github.com/o/r/pull/12".into(),
                        title: "Fix".into(),
                        state: PullRequestState::Open,
                    },
                    checks: Some(ChecksState::Failing),
                },
            }
        }
    }

    #[test]
    fn a_card_shows_its_sessions_sub_sessions_and_checks() {
        fn view() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            dioxus::history::provide_history_context(std::rc::Rc::new(
                dioxus::history::MemoryHistory::with_initial_path("/work"),
            ));
            rsx! { Router::<Harness> {} }
        }
        let mut dom = VirtualDom::new(view);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("data-status=\"running\""), "{html}");
        assert!(html.contains("data-sub-sessions=\"a\""), "{html}");
        assert!(
            html.contains("href=\"/repositories/p1/sessions/b\""),
            "{html}"
        );
        assert!(html.contains("Needs your input"), "{html}");
        assert!(html.contains("data-checks=\"failing\""), "{html}");
        assert!(html.contains("Checks failing"), "{html}");
        assert!(html.contains("PR #12"), "{html}");
    }
}
