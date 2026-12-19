//! The files with uncommitted changes: each one's diff, and buttons to
//! stage it or throw its changes away.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{DiscardRequest, StageRequest, WorkingChange};

use crate::host::use_host;
use crate::i18n::{count, t, tf, tn};
use crate::messages::host_error;
use crate::views::diff::DiffView;
use crate::views::modal::Modal;

const SMALL: &str = "inline-flex h-6 items-center rounded-md px-2 text-xs font-medium";

/// The list. `version` is bumped elsewhere when a file is saved, and here
/// after a change, so every view of the folder reads it again.
#[component]
pub fn ChangesList(base: String, version: Signal<u64>) -> Element {
    let host = use_host();
    let mut files = use_signal(|| None::<Vec<WorkingChange>>);
    let mut error = use_signal(|| None::<String>);
    let mut discarding = use_signal(|| None::<String>);
    let mut reload = use_signal(|| 0u32);
    let list_url = format!("{base}/git/changes");

    let _loaded = use_resource({
        let host = host.clone();
        move || {
            let _ = (version(), reload());
            let host = host.clone();
            let url = list_url.clone();
            async move {
                match host.get::<Vec<WorkingChange>>(&url).await {
                    Ok(list) => {
                        files.set(Some(list));
                        error.set(None);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            }
        }
    });

    let stage_host = host.clone();
    let stage_url = format!("{base}/git/stage");
    let onstage = use_callback(move |(path, staged): (String, bool)| {
        let host = stage_host.clone();
        let url = stage_url.clone();
        spawn(async move {
            match host
                .post::<_, Vec<WorkingChange>>(&url, &StageRequest { path, staged })
                .await
            {
                Ok(list) => files.set(Some(list)),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    });

    let discard_url = format!("{base}/git/discard");
    let confirm_discard = move |_| {
        let Some(path) = discarding.take() else {
            return;
        };
        let host = host.clone();
        let url = discard_url.clone();
        spawn(async move {
            match host
                .post::<_, Vec<WorkingChange>>(&url, &DiscardRequest { path })
                .await
            {
                Ok(list) => {
                    files.set(Some(list));
                    version += 1;
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let header = files.read().as_ref().map(|list| {
        let (total, n) = (list.len() as i64, count(list.len() as u64));
        tn("workspace.changes.count", total, &[("count", &n)])
    });

    rsx! {
        div { class: "flex flex-col",
            div { class: "flex items-center gap-2 border-b border-border px-3 py-1.5",
                span { class: "flex-1 text-xs text-muted-foreground", role: "status",
                    {header.unwrap_or_else(|| t("common.loading"))}
                }
                button {
                    class: "inline-flex size-6 items-center justify-center rounded-md text-muted-foreground hover:bg-accent",
                    "aria-label": t("workspacePanel.fileTab.reload"),
                    title: t("workspacePanel.fileTab.reload"),
                    onclick: move |_| reload += 1,
                    Icon { icon: IconType::RefreshCw, class: "size-3.5" }
                }
            }
            if let Some(why) = error() {
                p { class: "px-3 py-2 text-xs text-destructive", role: "alert", "{why}" }
            }
            if let Some(list) = files() {
                if list.is_empty() {
                    p { class: "px-3 py-2 text-xs text-muted-foreground", {t("workspace.changes.none")} }
                }
                ul {
                    for change in list {
                        ChangeRow {
                            key: "{change.path}",
                            change,
                            onstage,
                            ondiscard: move |path| discarding.set(Some(path)),
                        }
                    }
                }
            }
            if let Some(path) = discarding() {
                Modal {
                    title: t("workspace.changes.discardTitle"),
                    description: tf("workspace.changes.discardBody", &[("path", &path)]),
                    onclose: move |_| discarding.set(None),
                    footer: rsx! {
                        button {
                            class: "{SMALL} h-8 px-3 hover:bg-accent",
                            onclick: move |_| discarding.set(None),
                            {t("common.cancel")}
                        }
                        button {
                            class: "{SMALL} h-8 bg-destructive px-3 text-white",
                            onclick: confirm_discard,
                            {t("workspace.changes.discard")}
                        }
                    },
                }
            }
        }
    }
}

/// What a row's badge says about the file.
pub fn state_key(change: &WorkingChange) -> &'static str {
    match (change.untracked, change.staged, change.unstaged) {
        (true, _, _) => "workspace.changes.new",
        (false, true, false) => "workspace.changes.staged",
        (false, true, true) => "workspace.changes.partlyStaged",
        _ => "workspace.changes.modified",
    }
}

#[component]
pub fn ChangeRow(
    change: WorkingChange,
    onstage: EventHandler<(String, bool)>,
    ondiscard: EventHandler<String>,
) -> Element {
    let mut open = use_signal(|| false);
    let fully_staged = change.staged && !change.unstaged;
    let stage_path = change.path.clone();
    let discard_path = change.path.clone();
    rsx! {
        li { class: "border-b border-border",
            div { class: "flex items-center gap-2 px-2 py-1",
                button {
                    class: "flex min-w-0 flex-1 items-center gap-1.5 text-left",
                    "aria-expanded": open(),
                    onclick: move |_| open.toggle(),
                    Icon {
                        icon: if open() { IconType::ChevronDown } else { IconType::ChevronRight },
                        class: "size-3.5 shrink-0 text-muted-foreground",
                    }
                    span { class: "truncate font-mono text-xs", title: "{change.path}", "{change.path}" }
                }
                span { class: "shrink-0 text-xs tabular-nums text-emerald-600 dark:text-emerald-400",
                    // i18n: not translatable (a count of added lines).
                    "+{change.additions}"
                }
                span { class: "shrink-0 text-xs tabular-nums text-red-600 dark:text-red-400",
                    // i18n: not translatable (a count of removed lines).
                    "−{change.deletions}"
                }
                span { class: "shrink-0 rounded bg-muted px-1.5 text-[10px] text-muted-foreground",
                    {t(state_key(&change))}
                }
                button {
                    class: "{SMALL} hover:bg-accent",
                    onclick: move |_| onstage.call((stage_path.clone(), !fully_staged)),
                    {t(if fully_staged { "workspace.changes.unstage" } else { "workspace.changes.stage" })}
                }
                button {
                    class: "inline-flex size-6 items-center justify-center rounded-md text-muted-foreground hover:bg-accent hover:text-destructive",
                    "aria-label": tf("workspace.changes.discardFile", &[("path", &change.path)]),
                    title: t("workspace.changes.discard"),
                    onclick: move |_| ondiscard.call(discard_path.clone()),
                    Icon { icon: IconType::Undo2, class: "size-3.5" }
                }
            }
            if open() {
                div { class: "px-2 pb-2",
                    if change.diff.is_empty() {
                        p { class: "text-xs text-muted-foreground", {t("workspace.changes.noDiff")} }
                    } else {
                        DiffView { diff: change.diff.clone() }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::dioxus_core::VirtualDom;

    fn change(staged: bool, unstaged: bool, untracked: bool) -> WorkingChange {
        WorkingChange {
            path: "src/a.rs".into(),
            staged,
            unstaged,
            untracked,
            diff: "@@ -1 +1 @@\n-old\n+new\n".into(),
            additions: 1,
            deletions: 1,
        }
    }

    #[test]
    fn each_file_says_how_far_it_is_staged() {
        assert_eq!(
            state_key(&change(false, true, true)),
            "workspace.changes.new"
        );
        assert_eq!(
            state_key(&change(true, false, false)),
            "workspace.changes.staged"
        );
        assert_eq!(
            state_key(&change(true, true, false)),
            "workspace.changes.partlyStaged"
        );
        assert_eq!(
            state_key(&change(false, true, false)),
            "workspace.changes.modified"
        );
    }

    #[test]
    fn a_row_offers_stage_and_discard() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                ChangeRow {
                    change: change(false, true, false),
                    onstage: |_| {},
                    ondiscard: |_| {},
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("src/a.rs"), "{html}");
        assert!(html.contains(&t("workspace.changes.stage")), "{html}");
        assert!(html.contains("+1"), "{html}");
    }

    #[test]
    fn a_staged_row_offers_unstage() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                ChangeRow {
                    change: change(true, false, false),
                    onstage: |_| {},
                    ondiscard: |_| {},
                }
            }
        });
        dom.rebuild_in_place();
        assert!(dioxus_ssr::render(&dom).contains(&t("workspace.changes.unstage")));
    }
}
