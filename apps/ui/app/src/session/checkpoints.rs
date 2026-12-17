//! A checkpoint's line in the timeline (PRD 2.0 §8.3): compare it with the
//! files now, and put the files back as they were after a confirmation.
//! The server saves the files as they are first, so a restore can be undone.

use dioxus::prelude::*;
use protocol::types::{
    Checkpoint, CheckpointChange, PinCheckpointRequest, RestoreCheckpointRequest,
};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::shell::encode;
use crate::views::diff::DiffView;

const ACTION: &str = "inline-flex h-6 items-center rounded-md px-2 text-xs text-muted-foreground hover:bg-muted hover:text-foreground disabled:opacity-50";

/// Compare, Restore and Keep for checkpoint `number` of `session_id`. A
/// kept (pinned) checkpoint is never removed by retention (#506).
#[component]
pub fn CheckpointActions(session_id: ReadSignal<String>, number: u32) -> Element {
    let host = use_host();
    let mut changes = use_signal(|| None::<Vec<CheckpointChange>>);
    let mut open = use_signal(|| false);
    let mut confirming = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut pinned = use_signal(|| None::<bool>);
    let reader = host.clone();
    let _pins = use_resource(move || {
        let host = reader.clone();
        let path = format!("/api/sessions/{}/checkpoints", encode(&session_id()));
        async move {
            if let Ok(list) = host.get::<Vec<Checkpoint>>(&path).await {
                let found = list.iter().find(|c| c.number == number);
                pinned.set(found.map(|c| c.pinned));
            }
        }
    });
    let base = move || {
        format!(
            "/api/sessions/{}/checkpoints/{number}",
            encode(&session_id.peek())
        )
    };
    let compare_host = host.clone();
    let compare = move |_| {
        if open() {
            open.set(false);
            return;
        }
        open.set(true);
        error.set(None);
        let host = compare_host.clone();
        let path = format!("{}/changes", base());
        spawn(async move {
            match host.get::<Vec<CheckpointChange>>(&path).await {
                Ok(list) => changes.set(Some(list)),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let pin_host = host.clone();
    let pin = move |_| {
        let Some(now) = pinned() else { return };
        let host = pin_host.clone();
        let path = format!("{}/pin", base());
        error.set(None);
        spawn(async move {
            let body = PinCheckpointRequest { pinned: !now };
            match host.put::<_, Checkpoint>(&path, &body).await {
                Ok(point) => pinned.set(Some(point.pinned)),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let restore = move |_| {
        let host = host.clone();
        let path = format!("{}/restore", base());
        busy.set(true);
        error.set(None);
        spawn(async move {
            match host
                .post::<_, Checkpoint>(&path, &RestoreCheckpointRequest { confirm: true })
                .await
            {
                Ok(_) => {
                    confirming.set(false);
                    changes.set(None);
                    open.set(false);
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    rsx! {
        div { class: "flex flex-col items-center gap-1",
            div { class: "flex items-center gap-1",
                button {
                    r#type: "button",
                    class: ACTION,
                    "aria-expanded": open(),
                    onclick: compare,
                    {t("session.checkpoint.compare")}
                }
                button {
                    r#type: "button",
                    class: ACTION,
                    disabled: busy(),
                    onclick: move |_| confirming.set(true),
                    {t("session.checkpoint.restore")}
                }
                if let Some(kept) = pinned() {
                    button {
                        r#type: "button",
                        class: ACTION,
                        "aria-pressed": kept,
                        title: t("session.checkpoint.keepHint"),
                        onclick: pin,
                        if kept {
                            {t("session.checkpoint.kept")}
                        } else {
                            {t("session.checkpoint.keep")}
                        }
                    }
                }
            }
            if confirming() {
                RestoreConfirm {
                    number,
                    busy: busy(),
                    onconfirm: restore,
                    oncancel: move |_| confirming.set(false),
                }
            }
            if let Some(why) = error() {
                p { role: "alert", class: "text-xs text-destructive", "{why}" }
            }
            if open() {
                match changes() {
                    Some(list) => rsx! { CheckpointChanges { changes: list } },
                    None => rsx! {
                        p { class: "text-xs text-muted-foreground", {t("session.checkpoint.loading")} }
                    },
                }
            }
        }
    }
}

/// The question before a restore, with what it will do.
#[component]
pub fn RestoreConfirm(
    number: u32,
    busy: bool,
    onconfirm: EventHandler<()>,
    oncancel: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            role: "alertdialog",
            "aria-label": t("session.checkpoint.restore"),
            class: "flex flex-col items-center gap-2 rounded-lg border bg-card p-3 text-xs",
            p { class: "max-w-md text-center",
                {tf("session.checkpoint.confirm", &[("number", &number.to_string())])}
            }
            div { class: "flex gap-2",
                button {
                    r#type: "button",
                    class: "inline-flex h-7 items-center rounded-md bg-destructive px-3 font-medium text-white disabled:opacity-50",
                    disabled: busy,
                    onclick: move |_| onconfirm.call(()),
                    if busy {
                        {t("session.checkpoint.restoring")}
                    } else {
                        {t("session.checkpoint.restoreFiles")}
                    }
                }
                button {
                    r#type: "button",
                    class: "inline-flex h-7 items-center rounded-md border px-3",
                    disabled: busy,
                    onclick: move |_| oncancel.call(()),
                    {t("session.checkpoint.cancel")}
                }
            }
        }
    }
}

/// Each file that changed since the checkpoint, opening to its diff.
#[component]
pub fn CheckpointChanges(changes: Vec<CheckpointChange>) -> Element {
    if changes.is_empty() {
        return rsx! {
            p { class: "text-xs text-muted-foreground", {t("session.checkpoint.noChanges")} }
        };
    }
    rsx! {
        ul {
            "aria-label": t("session.checkpoint.changes"),
            class: "flex w-full flex-col gap-1 text-left text-xs",
            for change in changes {
                li { key: "{change.path}",
                    details {
                        summary { class: "flex cursor-pointer items-center gap-2",
                            span { class: "text-muted-foreground", {change_label(&change.change)} }
                            span { class: "min-w-0 truncate font-mono", "{change.path}" }
                            span { class: "ml-auto text-green-700 dark:text-green-400", "+{change.additions}" }
                            span { class: "text-red-700 dark:text-red-400", "−{change.deletions}" }
                        }
                        DiffView { diff: change.diff.clone() }
                    }
                }
            }
        }
    }
}

fn change_label(change: &str) -> String {
    t(match change {
        "added" => "session.checkpoint.added",
        "deleted" => "session.checkpoint.deleted",
        _ => "session.checkpoint.modified",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_changes_list_names_each_file_with_its_counts() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            let changes = vec![
                CheckpointChange {
                    path: "src/main.rs".into(),
                    change: "modified".into(),
                    diff: "@@ -1 +1 @@\n-old\n+new\n".into(),
                    additions: 1,
                    deletions: 1,
                },
                CheckpointChange {
                    path: "notes.md".into(),
                    change: "added".into(),
                    diff: String::new(),
                    additions: 3,
                    deletions: 0,
                },
            ];
            rsx! { CheckpointChanges { changes } }
        }
        let html = render(app);
        assert!(
            html.contains(">Changed<") && html.contains(">src/main.rs<"),
            "{html}"
        );
        assert!(html.contains(">New<") && html.contains(">+3<"), "{html}");
        assert!(html.contains("data-kind=\"added\""), "{html}");
    }

    #[test]
    fn nothing_changed_says_so_and_the_question_says_what_a_restore_does() {
        fn empty() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! { CheckpointChanges { changes: Vec::new() } }
        }
        assert!(render(empty).contains("No files changed since this checkpoint."));
        fn confirm() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! { RestoreConfirm { number: 3, busy: false, onconfirm: |_| {}, oncancel: |_| {} } }
        }
        let html = render(confirm);
        assert!(html.contains("checkpoint 3"), "{html}");
        assert!(html.contains("saved as a new checkpoint first"), "{html}");
        assert!(html.contains(">Restore files<"), "{html}");
    }
}
