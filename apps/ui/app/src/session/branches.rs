//! Branches of a conversation (PRD 2.0 §7, issue #462). Editing one of the
//! user's messages, or asking for another reply to it, starts a new session
//! that carries on from just before it; the original stays as it was. The
//! switcher over the transcript moves between the sessions of one
//! conversation, and lists them again after a reload because the host
//! keeps the group.

use dioxus::prelude::*;
use protocol::types::{BranchSessionRequest, Session, SessionBranch};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::session::lists::use_lists;
use crate::shell::encode;
use components::icon::{Icon, IconType};

const BUTTON: &str = "inline-flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground disabled:opacity-40";

/// Starts a branch before the user's message with the given log number:
/// with the edited text, or with `None` for another reply to the message as
/// it was. Provided by the session page to each user message.
#[derive(Clone, Copy)]
pub struct EditBranch(pub Callback<(u64, Option<String>)>);

/// Where a branch opens in the app.
pub fn branch_route(session_id: String, project_id: Option<String>) -> Route {
    match project_id {
        Some(id) => Route::ProjectSession { id, session_id },
        None => Route::Chat { session_id },
    }
}

/// Where `current` sits among `branches`, counted from 1, and the sessions
/// before and after it. `None` when it is not one of them.
pub fn position<'a>(
    branches: &'a [SessionBranch],
    current: &str,
) -> Option<(usize, Option<&'a SessionBranch>, Option<&'a SessionBranch>)> {
    let at = branches.iter().position(|b| b.session_id == current)?;
    let before = at.checked_sub(1).and_then(|i| branches.get(i));
    Some((at + 1, before, branches.get(at + 1)))
}

/// Provides [`EditBranch`] for the open session; a failed branch says why
/// in `error`.
pub fn use_edit_branch_provider(session_id: ReadSignal<String>, mut error: Signal<Option<String>>) {
    let host = use_host();
    let lists = use_lists();
    let start = use_callback(move |(seq, text): (u64, Option<String>)| {
        let host = host.clone();
        let path = format!("/api/sessions/{}/branch", encode(&session_id.peek()));
        error.set(None);
        spawn(async move {
            let request = BranchSessionRequest { seq, text };
            match host.post::<_, Session>(&path, &request).await {
                Ok(branch) => {
                    lists.bump();
                    navigator().push(branch_route(branch.id, branch.project_id));
                }
                Err(e) => error.set(Some(tf(
                    "session.branches.couldNotBranch",
                    &[("error", &host_error(&e))],
                ))),
            }
        });
    });
    use_context_provider(|| EditBranch(start));
}

/// "Branch 2 of 3" with the way to the one before and after, shown when the
/// conversation has more than one session.
#[component]
pub fn BranchSwitcher(session_id: ReadSignal<String>) -> Element {
    let host = use_host();
    let lists = use_lists();
    let found = use_resource(move || {
        let host = host.clone();
        let id = session_id();
        let _ = lists.read();
        async move {
            host.get::<Vec<SessionBranch>>(&format!("/api/sessions/{}/branches", encode(&id)))
                .await
                .ok()
        }
    });
    let Some(Some(branches)) = found() else {
        return rsx! {};
    };
    if branches.len() < 2 {
        return rsx! {};
    }
    let current = session_id();
    let Some((at, before, after)) = position(&branches, &current) else {
        return rsx! {};
    };
    let label = tf(
        "session.branches.position",
        &[
            ("at", &at.to_string()),
            ("count", &branches.len().to_string()),
        ],
    );
    let before = before.map(|b| branch_route(b.session_id.clone(), b.project_id.clone()));
    let after = after.map(|b| branch_route(b.session_id.clone(), b.project_id.clone()));
    rsx! {
        div {
            class: "flex items-center gap-0.5 text-xs text-muted-foreground",
            role: "group",
            aria_label: t("session.branches.switcher"),
            "data-testid": "branch-switcher",
            button {
                r#type: "button",
                class: BUTTON,
                disabled: before.is_none(),
                aria_label: t("session.branches.previous"),
                onclick: move |_| {
                    if let Some(route) = before.clone() {
                        navigator().push(route);
                    }
                },
                Icon { icon: IconType::ChevronLeft, class: "size-3.5" }
            }
            span { class: "tabular-nums", Icon { icon: IconType::GitBranch, class: "mr-1 inline size-3.5" } "{label}" }
            button {
                r#type: "button",
                class: BUTTON,
                disabled: after.is_none(),
                aria_label: t("session.branches.next"),
                onclick: move |_| {
                    if let Some(route) = after.clone() {
                        navigator().push(route);
                    }
                },
                Icon { icon: IconType::ChevronRight, class: "size-3.5" }
            }
        }
    }
}

/// The box that edits one of the user's messages before it branches.
#[component]
pub fn EditMessage(
    text: String,
    onsave: EventHandler<String>,
    oncancel: EventHandler<()>,
) -> Element {
    let mut draft = use_signal(|| text.clone());
    let unchanged = draft().trim().is_empty() || draft().trim() == text.trim();
    rsx! {
        form {
            class: "flex w-full max-w-[85%] flex-col gap-2",
            onsubmit: move |e: FormEvent| {
                e.prevent_default();
                if !draft().trim().is_empty() {
                    onsave.call(draft());
                }
            },
            textarea {
                class: "min-h-20 w-full rounded-2xl border border-input bg-transparent px-4 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring",
                aria_label: t("session.branches.editLabel"),
                value: "{draft}",
                oninput: move |e| draft.set(e.value()),
            }
            p { class: "text-xs text-muted-foreground", {t("session.branches.editHint")} }
            div { class: "flex justify-end gap-2",
                button {
                    r#type: "button",
                    class: "inline-flex h-7 items-center rounded-md px-2.5 text-xs hover:bg-muted",
                    onclick: move |_| oncancel.call(()),
                    {t("session.branches.cancel")}
                }
                button {
                    r#type: "submit",
                    class: "inline-flex h-7 items-center rounded-md bg-primary px-2.5 text-xs text-primary-foreground disabled:opacity-50",
                    disabled: unchanged,
                    {t("session.branches.saveAndBranch")}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch(id: &str, seq: Option<u64>) -> SessionBranch {
        SessionBranch {
            session_id: id.into(),
            project_id: None,
            title: "Plan".into(),
            created_at: 1,
            seq,
        }
    }

    #[test]
    fn the_position_counts_from_one_with_its_neighbours() {
        let list = [
            branch("a", None),
            branch("b", Some(3)),
            branch("c", Some(3)),
        ];
        let (at, before, after) = position(&list, "b").unwrap();
        assert_eq!(at, 2);
        assert_eq!(before.unwrap().session_id, "a");
        assert_eq!(after.unwrap().session_id, "c");
        let (at, before, after) = position(&list, "a").unwrap();
        assert_eq!(
            (at, before.is_none(), after.unwrap().session_id.as_str()),
            (1, true, "b")
        );
        assert!(position(&list, "z").is_none());
    }

    #[test]
    fn a_branch_opens_where_its_session_lives() {
        assert_eq!(
            branch_route("s".into(), Some("p".into())),
            Route::ProjectSession {
                id: "p".into(),
                session_id: "s".into()
            }
        );
        assert_eq!(
            branch_route("c".into(), None),
            Route::Chat {
                session_id: "c".into()
            }
        );
    }

    #[test]
    fn the_edit_box_starts_with_the_message() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! { EditMessage { text: "plan a trip".to_string(), onsave: |_| {}, oncancel: |_| {} } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("plan a trip"));
        assert!(html.contains("Save and branch"));
        assert!(
            html.contains("disabled"),
            "nothing to save until it changes"
        );
    }
}
