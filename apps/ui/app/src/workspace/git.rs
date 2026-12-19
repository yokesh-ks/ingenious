//! The git bar over the changes list: the branch, a commit message the
//! agent can draft, Commit, Push and Open pull request, and where the
//! session's pull request stands on GitHub (Issue #629).

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    CommitMessageDraft, CommitRequest, CommitResult, GitStatus, PullRequestResult,
    PullRequestState, PushResult, SessionPullRequest,
};
use transport::Connector;

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;

/// How often an open panel asks GitHub where the pull request stands.
pub const PULL_REQUEST_REFRESH_MS: u64 = 60_000;

const BUTTON: &str = "inline-flex h-7 items-center gap-1.5 rounded-md border border-border px-2.5 text-xs font-medium hover:bg-accent disabled:pointer-events-none disabled:opacity-50";

/// What the bar is doing, so only one request runs at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Busy {
    Drafting,
    Committing,
    Pushing,
    Opening,
}

/// The words for a pull request's state.
pub fn state_label(state: PullRequestState) -> String {
    t(match state {
        PullRequestState::Open => "git.pullRequestBadge.open",
        PullRequestState::Draft => "git.pullRequestBadge.draft",
        PullRequestState::Merged => "git.pullRequestBadge.merged",
        PullRequestState::Closed => "git.pullRequestBadge.closed",
    })
}

/// The branch as the bar names it.
pub fn branch_label(status: &GitStatus) -> String {
    match (&status.branch, status.detached) {
        (Some(branch), true) => tf("git.gitBadge.detachedAt", &[("branch", branch)]),
        (Some(branch), false) => branch.clone(),
        (None, _) => t("git.gitBadge.unknown"),
    }
}

/// The bar. `version` is bumped after a commit, so the changes list reads
/// the folder again.
#[component]
pub fn GitBar(base: String, version: Signal<u64>) -> Element {
    let host = use_host();
    let mut status = use_signal(|| None::<GitStatus>);
    let mut pull = use_signal(|| None::<SessionPullRequest>);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| None::<Busy>);
    let mut error = use_signal(|| None::<String>);
    let mut notice = use_signal(|| None::<String>);
    let mut pull_version = use_signal(|| 0u32);

    let _status = use_resource({
        let host = host.clone();
        let url = format!("{base}/git/status");
        move || {
            let _ = version();
            let host = host.clone();
            let url = url.clone();
            async move {
                if let Ok(found) = host.get::<GitStatus>(&url).await {
                    status.set(Some(found));
                }
            }
        }
    });

    // Read now, then again every minute while the panel is open.
    let _pull = use_resource({
        let host = host.clone();
        let url = format!("{base}/pull-request");
        move || {
            let _ = pull_version();
            let host = host.clone();
            let url = url.clone();
            async move {
                let timer = transport::DefaultConnector::default();
                loop {
                    if let Ok(found) = host.get::<Option<SessionPullRequest>>(&url).await {
                        pull.set(found);
                    }
                    timer
                        .sleep(std::time::Duration::from_millis(PULL_REQUEST_REFRESH_MS))
                        .await;
                }
            }
        }
    });

    let run = {
        let host = host.clone();
        let base = base.clone();
        move |what: Busy| {
            if busy().is_some() {
                return;
            }
            busy.set(Some(what));
            error.set(None);
            notice.set(None);
            let host = host.clone();
            let base = base.clone();
            spawn(async move {
                let failed = match what {
                    Busy::Drafting => host
                        .post::<_, CommitMessageDraft>(&format!("{base}/commit-message"), &())
                        .await
                        .map(|draft| message.set(draft.message))
                        .err(),
                    Busy::Committing => {
                        let request = CommitRequest {
                            message: message().trim().to_string(),
                        };
                        match host
                            .post::<_, CommitResult>(&format!("{base}/git/commit"), &request)
                            .await
                        {
                            Ok(done) => {
                                message.set(String::new());
                                notice.set(Some(tf(
                                    "workspace.git.committed",
                                    &[("sha", &done.sha), ("summary", &done.summary)],
                                )));
                                version += 1;
                                None
                            }
                            Err(e) => Some(e),
                        }
                    }
                    Busy::Pushing => match host
                        .post::<_, PushResult>(&format!("{base}/git/push"), &())
                        .await
                    {
                        Ok(done) => {
                            notice.set(Some(tf(
                                "workspace.git.pushed",
                                &[("branch", &done.branch), ("remote", &done.remote)],
                            )));
                            None
                        }
                        Err(e) => Some(e),
                    },
                    Busy::Opening => match host
                        .post::<_, PullRequestResult>(&format!("{base}/pull-request"), &())
                        .await
                    {
                        Ok(_) => {
                            pull_version += 1;
                            None
                        }
                        Err(e) => Some(e),
                    },
                };
                if let Some(e) = failed {
                    error.set(Some(host_error(&e)));
                }
                busy.set(None);
            });
        }
    };
    let (mut draft, mut commit, mut push, mut open) = (run.clone(), run.clone(), run.clone(), run);

    let changed = status
        .read()
        .as_ref()
        .is_some_and(|s| s.staged + s.changed > 0);
    let can_commit = changed && !message.read().trim().is_empty() && busy().is_none();
    let working = busy();

    rsx! {
        section {
            class: "flex flex-col gap-2 border-b border-border px-3 py-2",
            "aria-label": t("git.gitBadge.gitStatus"),
            div { class: "flex min-w-0 items-center gap-2 text-xs",
                Icon { icon: IconType::GitBranch, class: "size-3.5 flex-none text-muted-foreground" }
                span { class: "min-w-0 flex-1 truncate font-medium",
                    {status.read().as_ref().map(branch_label).unwrap_or_else(|| t("common.loading"))}
                }
                if let Some(pr) = pull() {
                    a {
                        class: "inline-flex flex-none items-center gap-1 rounded-full border border-border px-2 py-0.5 hover:bg-accent",
                        href: "{pr.url}",
                        target: "_blank",
                        rel: "noreferrer",
                        title: "{pr.title}",
                        {
                            tf(
                                "git.pullRequestBadge.pullRequest",
                                &[("number", &pr.number.to_string()), ("label", &state_label(pr.state))],
                            )
                        }
                    }
                }
            }
            textarea {
                class: "min-h-14 w-full resize-y rounded-md border border-border bg-background px-2 py-1.5 text-xs outline-none focus:ring-1 focus:ring-ring",
                "aria-label": t("workspace.git.message"),
                placeholder: t("workspace.git.message"),
                value: "{message}",
                oninput: move |e| message.set(e.value()),
            }
            div { class: "flex flex-wrap items-center gap-1.5",
                button {
                    class: BUTTON,
                    disabled: !changed || working.is_some(),
                    onclick: move |_| draft(Busy::Drafting),
                    {t(if working == Some(Busy::Drafting) { "workspace.git.drafting" } else { "workspace.git.draft" })}
                }
                button {
                    class: "{BUTTON} bg-primary text-primary-foreground hover:bg-primary/90",
                    disabled: !can_commit,
                    onclick: move |_| commit(Busy::Committing),
                    {t(if working == Some(Busy::Committing) { "workspace.git.committing" } else { "workspace.git.commit" })}
                }
                button {
                    class: BUTTON,
                    disabled: working.is_some(),
                    onclick: move |_| push(Busy::Pushing),
                    {t(if working == Some(Busy::Pushing) { "workspace.git.pushing" } else { "workspace.git.push" })}
                }
                button {
                    class: BUTTON,
                    disabled: working.is_some() || pull.read().is_some(),
                    onclick: move |_| open(Busy::Opening),
                    {
                        t(
                            if working == Some(Busy::Opening) {
                                "workspace.git.openingPullRequest"
                            } else {
                                "session.sessionRowActions.openPullRequest"
                            },
                        )
                    }
                }
            }
            if let Some(done) = notice() {
                p { class: "text-xs text-muted-foreground", role: "status", "{done}" }
            }
            if let Some(why) = error() {
                p { class: "text-xs text-destructive", role: "alert", "{why}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(branch: Option<&str>, detached: bool) -> GitStatus {
        GitStatus {
            branch: branch.map(str::to_string),
            detached,
            staged: 0,
            changed: 0,
        }
    }

    #[test]
    fn the_branch_is_named_or_its_detached_commit() {
        assert_eq!(branch_label(&status(Some("main"), false)), "main");
        assert_eq!(
            branch_label(&status(Some("abc123"), true)),
            "detached at abc123"
        );
        assert_eq!(branch_label(&status(None, false)), "unknown");
    }

    #[test]
    fn every_pull_request_state_has_words() {
        for (state, words) in [
            (PullRequestState::Open, "Open"),
            (PullRequestState::Draft, "Draft"),
            (PullRequestState::Merged, "Merged"),
            (PullRequestState::Closed, "Closed"),
        ] {
            assert_eq!(state_label(state), words);
        }
    }

    #[test]
    fn the_bar_renders_before_anything_loads() {
        let mut dom = VirtualDom::new(|| {
            use_hook(|| provide_context(crate::host::offline_host()));
            let version = use_signal(|| 0u64);
            rsx! {
                GitBar { base: "/api/sessions/s1".to_string(), version }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Open pull request"), "{html}");
        assert!(html.contains("Commit"), "{html}");
    }
}
