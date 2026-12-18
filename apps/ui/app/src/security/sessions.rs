//! Security Hub sessions (PRD 2.0 §13, #549): the sessions scans ran in
//! and the ones started with Fix with Ingenious, active ones first, each
//! fix with the state of its pull request.

use dioxus::prelude::*;
use protocol::types::{PullRequestState, SecuritySession};
use transport::{Connector, DefaultConnector};

use super::{Empty, NOTE, SECTIONS, SMALL};
use crate::app::Route;
use crate::i18n::{relative, t, tf};
use crate::settings::{Failure, Load, use_load};

// i18n: not translatable (host paths).
const SESSIONS: &str = "/api/security/sessions";
const POLL: std::time::Duration = std::time::Duration::from_secs(10);

/// The label key and badge colours of a pull request state.
pub(super) fn pull_request_style(state: PullRequestState) -> (&'static str, &'static str) {
    match state {
        PullRequestState::Open => (
            "security.sessions.pr.open",
            "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300",
        ),
        PullRequestState::Draft => (
            "security.sessions.pr.draft",
            "bg-muted text-muted-foreground",
        ),
        PullRequestState::Merged => (
            "security.sessions.pr.merged",
            "bg-violet-500/15 text-violet-700 dark:text-violet-300",
        ),
        PullRequestState::Closed => (
            "security.sessions.pr.closed",
            "bg-red-500/15 text-red-700 dark:text-red-300",
        ),
    }
}

/// Active sessions, then past ones; each group newest first as listed.
fn split(all: Vec<SecuritySession>) -> (Vec<SecuritySession>, Vec<SecuritySession>) {
    all.into_iter().partition(|s| s.running)
}

#[component]
pub fn Sessions() -> Element {
    let (sessions, mut again) = use_load::<Vec<SecuritySession>>(SESSIONS);
    // Re-read the list so running sessions and pull requests stay current.
    let _live = use_resource(move || async move {
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(POLL).await;
            again += 1;
        }
    });
    match sessions() {
        Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
        Load::Failed(why) => rsx! { Failure { text: Some(why) } },
        Load::Ready(all) if all.is_empty() => rsx! { Empty { text: t(SECTIONS[7].empty) } },
        Load::Ready(all) => {
            let (active, past) = split(all);
            rsx! {
                if !active.is_empty() {
                    SessionGroup { label: t("security.sessions.active"), sessions: active }
                }
                if !past.is_empty() {
                    SessionGroup { label: t("security.sessions.past"), sessions: past }
                }
            }
        }
    }
}

#[component]
fn SessionGroup(label: String, sessions: Vec<SecuritySession>) -> Element {
    rsx! {
        section { class: "flex flex-col gap-2", "aria-label": "{label}",
            h3 { class: "text-sm font-medium", {label.clone()} }
            ul { class: "flex flex-col divide-y rounded-md border",
                for session in sessions {
                    SessionRow { key: "{session.session_id}", session }
                }
            }
        }
    }
}

#[component]
fn SessionRow(session: SecuritySession) -> Element {
    let kind = if session.kind == "scan" {
        t("security.sessions.kind.scan")
    } else {
        t("security.sessions.kind.fix")
    };
    rsx! {
        li { class: "flex flex-col gap-1 px-3 py-2",
            div { class: "flex flex-wrap items-center gap-2",
                span { class: "rounded bg-muted px-1.5 py-0.5 text-xs", {kind} }
                span { class: "min-w-0 flex-1 truncate text-sm font-medium", {session.title.clone()} }
                if let Some(pr) = session.pull_request.clone() {
                    PullRequestBadge { number: pr.number, url: pr.url, state: pr.state }
                }
                if let Some(project) = session.project_id.clone() {
                    Link {
                        class: "text-sm underline underline-offset-2",
                        to: Route::ProjectSession { id: project, session_id: session.session_id.clone() },
                        {t("security.sessions.open")}
                    }
                }
            }
            p { class: SMALL,
                {match &session.finding_title {
                    Some(finding) => tf(
                        "security.sessions.fixes",
                        &[("finding", finding), ("when", &relative(session.created_at))],
                    ),
                    None => tf("security.sessions.started", &[("when", &relative(session.created_at))]),
                }}
            }
        }
    }
}

#[component]
fn PullRequestBadge(number: i64, url: String, state: PullRequestState) -> Element {
    let (key, badge) = pull_request_style(state);
    rsx! {
        a {
            class: "rounded px-1.5 py-0.5 text-xs font-medium {badge}",
            href: "{url}",
            target: "_blank",
            rel: "noreferrer",
            {tf(key, &[("number", &number.to_string())])}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str, running: bool) -> SecuritySession {
        SecuritySession {
            session_id: id.into(),
            project_id: None,
            title: id.into(),
            kind: "remediation".into(),
            running,
            scan_id: None,
            finding_id: None,
            finding_title: None,
            pull_request: None,
            created_at: 0,
        }
    }

    #[test]
    fn active_sessions_come_apart_from_past_ones_in_order() {
        let (active, past) = split(vec![
            session("a", false),
            session("b", true),
            session("c", false),
        ]);
        let ids =
            |v: &[SecuritySession]| v.iter().map(|s| s.session_id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&active), ["b"]);
        assert_eq!(ids(&past), ["a", "c"]);
        assert_eq!(
            pull_request_style(PullRequestState::Merged).0,
            "security.sessions.pr.merged"
        );
    }
}
