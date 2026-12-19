//! The owner's comments on an artifact (issue #459): threads left in the app
//! or through the artifact's link, replies, resolving a thread, and sending
//! a thread to the agent with the artifact it is about. A comment the owner
//! writes that mentions `@agent` is sent at once; the host decides that, so
//! the panel only says so.

use dioxus::prelude::*;
use protocol::types::{
    ArtifactComment, OwnerArtifactCommentRequest, ResolveArtifactCommentRequest,
};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{relative, t, tf};
use crate::messages::host_error;
use crate::settings::{GHOST, OUTLINE, PRIMARY};
use crate::shell::encode;
use components::icon::{Icon, IconType};

const PANEL: &str = "absolute right-0 top-full z-30 mt-1 flex max-h-[32rem] w-96 flex-col gap-3 overflow-y-auto rounded-lg border bg-popover p-3 text-popover-foreground shadow-md";
const AREA: &str = "min-h-16 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";
const SMALL: &str = "text-xs text-muted-foreground";
const ACTION: &str = "text-xs font-medium text-primary hover:underline disabled:opacity-50";

/// One thread: its first comment and the replies, oldest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Thread {
    pub first: ArtifactComment,
    pub replies: Vec<ArtifactComment>,
}

/// Groups comments into threads, in the order their first comments came.
/// A reply whose first comment is missing starts a thread of its own.
pub fn threads(comments: &[ArtifactComment]) -> Vec<Thread> {
    let mut out: Vec<Thread> = Vec::new();
    for comment in comments {
        let parent = comment
            .parent_id
            .and_then(|parent| out.iter_mut().find(|t| t.first.id == parent));
        match parent {
            Some(thread) => thread.replies.push(comment.clone()),
            None => out.push(Thread {
                first: comment.clone(),
                replies: Vec::new(),
            }),
        }
    }
    out
}

/// Puts `changed` in place of the comment with its id, or adds it.
pub fn with_comment(list: &[ArtifactComment], changed: ArtifactComment) -> Vec<ArtifactComment> {
    let mut out = list.to_vec();
    match out.iter_mut().find(|c| c.id == changed.id) {
        Some(slot) => *slot = changed,
        None => out.push(changed),
    }
    out
}

/// Who a comment is from, as the panel shows it.
pub fn author_of(comment: &ArtifactComment) -> String {
    if comment.by_owner {
        t("artifacts.comments.you")
    } else {
        comment.author.clone()
    }
}

fn comments_path(artifact_id: &str) -> String {
    format!("/api/artifacts/{}/comments", encode(artifact_id))
}

fn comment_path(artifact_id: &str, comment_id: i64, action: &str) -> String {
    format!("{}/{comment_id}/{action}", comments_path(artifact_id))
}

/// A card's Comments button and its panel.
#[component]
pub fn ArtifactCommentsButton(artifact_id: String, title: String) -> Element {
    let mut open = use_signal(|| false);
    let heading = tf("artifacts.comments.heading", &[("title", &title)]);
    rsx! {
        div { class: "relative",
            button {
                r#type: "button",
                class: GHOST,
                aria_expanded: open(),
                aria_haspopup: "dialog",
                "data-action": "artifact-comments",
                onclick: move |_| open.toggle(),
                Icon { icon: IconType::MessageSquare, class: "size-3.5" }
                {t("artifacts.comments.button")}
            }
            if open() {
                div {
                    role: "dialog",
                    aria_label: "{heading}",
                    class: PANEL,
                    onkeydown: move |e: KeyboardEvent| {
                        if e.key() == Key::Escape {
                            open.set(false);
                        }
                    },
                    p { class: "text-sm font-medium", "{heading}" }
                    CommentsPanel { artifact_id: artifact_id.clone() }
                }
            }
        }
    }
}

/// The threads on one artifact and the form to start one.
#[component]
pub fn CommentsPanel(artifact_id: String) -> Element {
    let host = use_host();
    let mut comments = use_signal(Vec::<ArtifactComment>::new);
    let mut note = use_signal(|| None::<(bool, String)>);
    let path = comments_path(&artifact_id);
    let _read = use_resource({
        let host = host.clone();
        let path = path.clone();
        move || {
            let host = host.clone();
            let path = path.clone();
            async move {
                match host.get::<Vec<ArtifactComment>>(&path).await {
                    Ok(found) => comments.set(found),
                    Err(e) => note.set(Some((false, host_error(&e)))),
                }
            }
        }
    });
    let changed = use_callback(move |comment: ArtifactComment| {
        let next = with_comment(&comments.read(), comment);
        comments.set(next);
    });
    let failed = use_callback(move |why: String| note.set(Some((false, why))));
    let sent = use_callback(move |_: ()| note.set(Some((true, t("artifacts.comments.sent")))));
    let list = threads(&comments());
    rsx! {
        if list.is_empty() {
            p { class: "text-sm text-muted-foreground", {t("artifacts.comments.none")} }
        }
        ul { class: "flex flex-col gap-3",
            for thread in list {
                ThreadView {
                    key: "{thread.first.id}",
                    artifact_id: artifact_id.clone(),
                    thread: thread.clone(),
                    onchange: changed,
                    onerror: failed,
                    onsent: sent,
                }
            }
        }
        Composer {
            artifact_id: artifact_id.clone(),
            parent_id: None,
            onsaved: move |comment: ArtifactComment| {
                let sent_now = comment.sent_session_id.is_some();
                changed.call(comment);
                if sent_now {
                    sent.call(());
                }
            },
            onerror: failed,
        }
        if let Some((ok, text)) = note() {
            p { role: if ok { "status" } else { "alert" }, class: if ok { "text-xs" } else { "text-xs text-destructive" }, "{text}" }
        }
    }
}

/// One thread with its replies and actions.
#[component]
fn ThreadView(
    artifact_id: String,
    thread: Thread,
    onchange: Callback<ArtifactComment>,
    onerror: Callback<String>,
    onsent: Callback<()>,
) -> Element {
    let host = use_host();
    let mut replying = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let first = thread.first.clone();
    let resolved = first.resolved;
    let toggle = {
        let host = host.clone();
        let path = comment_path(&artifact_id, first.id, "resolve");
        move |_| {
            let host = host.clone();
            let path = path.clone();
            busy.set(true);
            spawn(async move {
                let body = ResolveArtifactCommentRequest {
                    resolved: !resolved,
                };
                match host.post::<_, ArtifactComment>(&path, &body).await {
                    Ok(changed) => onchange.call(changed),
                    Err(e) => onerror.call(host_error(&e)),
                }
                busy.set(false);
            });
        }
    };
    let send = {
        let host = host.clone();
        let last = thread.replies.last().unwrap_or(&first).id;
        let path = comment_path(&artifact_id, last, "send");
        move |_| {
            let host = host.clone();
            let path = path.clone();
            busy.set(true);
            spawn(async move {
                match host.post_for::<ArtifactComment>(&path).await {
                    Ok(changed) => {
                        onchange.call(changed);
                        onsent.call(());
                    }
                    Err(e) => onerror.call(tf(
                        "artifacts.comments.couldNotSend",
                        &[("error", &host_error(&e))],
                    )),
                }
                busy.set(false);
            });
        }
    };
    let session = std::iter::once(&first)
        .chain(thread.replies.iter())
        .rev()
        .find_map(|c| c.sent_session_id.clone());
    rsx! {
        li {
            class: if resolved { "flex flex-col gap-2 rounded-md border p-2 opacity-70" } else { "flex flex-col gap-2 rounded-md border p-2" },
            "data-thread": "{first.id}",
            CommentLine { comment: first.clone() }
            if !thread.replies.is_empty() {
                ul { class: "ml-3 flex flex-col gap-2 border-l pl-2",
                    for reply in thread.replies.iter() {
                        li { key: "{reply.id}", CommentLine { comment: reply.clone() } }
                    }
                }
            }
            div { class: "flex flex-wrap items-center gap-3",
                if resolved {
                    span { class: SMALL, {t("artifacts.comments.resolved")} }
                }
                button { r#type: "button", class: ACTION, onclick: move |_| replying.toggle(), "data-action": "reply-comment",
                    {t("artifacts.comments.reply")}
                }
                button { r#type: "button", class: ACTION, disabled: busy(), onclick: toggle, "data-action": "resolve-comment",
                    if resolved { {t("artifacts.comments.reopen")} } else { {t("artifacts.comments.resolve")} }
                }
                button { r#type: "button", class: ACTION, disabled: busy(), onclick: send, "data-action": "send-comment",
                    {t("artifacts.comments.sendToAgent")}
                }
                if let Some(session_id) = session {
                    Link { class: ACTION, to: Route::Chat { session_id }, {t("artifacts.comments.openChat")} }
                }
            }
            if replying() {
                Composer {
                    artifact_id: artifact_id.clone(),
                    parent_id: Some(first.id),
                    onsaved: move |comment: ArtifactComment| {
                        let sent_now = comment.sent_session_id.is_some();
                        onchange.call(comment);
                        replying.set(false);
                        if sent_now {
                            onsent.call(());
                        }
                    },
                    onerror,
                }
            }
        }
    }
}

#[component]
fn CommentLine(comment: ArtifactComment) -> Element {
    let who = author_of(&comment);
    rsx! {
        div { class: "flex flex-col gap-0.5 text-sm",
            p { class: SMALL,
                {tf("artifacts.share.comments.by", &[("author", &who), ("when", &relative(comment.created_at))])}
            }
            p { class: "whitespace-pre-wrap", "{comment.body}" }
        }
    }
}

/// The box to write a comment or a reply.
#[component]
fn Composer(
    artifact_id: String,
    parent_id: Option<i64>,
    onsaved: EventHandler<ArtifactComment>,
    onerror: Callback<String>,
) -> Element {
    let host = use_host();
    let mut body = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let path = comments_path(&artifact_id);
    let save = move |e: FormEvent| {
        e.prevent_default();
        if body().trim().is_empty() {
            return;
        }
        let host = host.clone();
        let path = path.clone();
        busy.set(true);
        spawn(async move {
            let request = OwnerArtifactCommentRequest {
                body: body(),
                parent_id,
            };
            match host.post::<_, ArtifactComment>(&path, &request).await {
                Ok(saved) => {
                    body.set(String::new());
                    onsaved.call(saved);
                }
                Err(e) => onerror.call(host_error(&e)),
            }
            busy.set(false);
        });
    };
    let label = if parent_id.is_some() {
        t("artifacts.comments.replyLabel")
    } else {
        t("artifacts.comments.newLabel")
    };
    rsx! {
        form { class: "flex flex-col gap-1", onsubmit: save,
            label { class: "flex flex-col gap-1 text-sm",
                "{label}"
                textarea { class: AREA, rows: 2, value: "{body}", oninput: move |e| body.set(e.value()) }
            }
            p { class: SMALL, {t("artifacts.comments.mentionHint")} }
            button {
                r#type: "submit",
                class: if parent_id.is_some() { "{OUTLINE} self-start" } else { "{PRIMARY} self-start" },
                disabled: busy() || body().trim().is_empty(),
                {t("artifacts.comments.add")}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment(id: i64, parent_id: Option<i64>, by_owner: bool) -> ArtifactComment {
        ArtifactComment {
            id,
            author: "Sam".into(),
            body: format!("c{id}"),
            created_at: id,
            parent_id,
            resolved: false,
            by_owner,
            sent_session_id: None,
        }
    }

    #[test]
    fn comments_group_into_threads_in_order() {
        let list = [
            comment(1, None, true),
            comment(2, None, false),
            comment(3, Some(1), false),
            comment(4, Some(9), true),
        ];
        let got = threads(&list);
        let shape: Vec<(i64, Vec<i64>)> = got
            .iter()
            .map(|t| (t.first.id, t.replies.iter().map(|r| r.id).collect()))
            .collect();
        assert_eq!(shape, [(1, vec![3]), (2, vec![]), (4, vec![])]);
    }

    #[test]
    fn a_changed_comment_takes_its_place() {
        let list = [comment(1, None, true), comment(2, None, false)];
        let mut changed = comment(1, None, true);
        changed.resolved = true;
        let got = with_comment(&list, changed);
        assert!(got[0].resolved);
        assert_eq!(got.len(), 2);
        assert_eq!(with_comment(&list, comment(5, None, true)).len(), 3);
    }

    #[test]
    fn the_panel_shows_threads_and_actions() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_context_provider(crate::host::offline_host);
            rsx! { ArtifactCommentsButton { artifact_id: "a1".to_string(), title: "Roadmap".to_string() } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("data-action=\"artifact-comments\""));
        assert!(!html.contains("role=\"dialog\""), "closed until pressed");
    }
}
