//! Archives and Trash (#500): items taken off the board, each restorable.
//! Trash keeps an item for a set number of days, then the host removes it.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::BinnedWorkItem;

use crate::host::use_host;
use crate::i18n::{date, t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, Load, OUTLINE};
use crate::shell::encode;

const NOTE: &str = "text-sm text-muted-foreground";

/// How many days Trash keeps an item; the host's own figure.
pub const TRASH_DAYS: u32 = 30;

fn item_path(id: &str) -> String {
    format!("/api/work-items/{}", encode(id))
}

/// The Archives page (`trash: false`) or the Trash page (`trash: true`).
#[component]
pub fn BinPage(trash: bool) -> Element {
    let host = use_host();
    let mut items = use_signal(|| Load::<Vec<BinnedWorkItem>>::Reading);
    let mut error = use_signal(|| None::<String>);
    let mut emptying = use_signal(|| false);
    let list = if trash {
        "/api/work-items/trash"
    } else {
        "/api/work-items/archived"
    };

    let load_host = host.clone();
    use_effect(move || {
        let host = load_host.clone();
        spawn(async move {
            match host.get::<Vec<BinnedWorkItem>>(list).await {
                Ok(found) => items.set(Load::Ready(found)),
                Err(e) => items.set(Load::Failed(host_error(&e))),
            }
        });
    });

    // Each change takes the item off this page once the host agrees.
    let act_host = host.clone();
    let act = move |(id, forever): (String, bool)| {
        let host = act_host.clone();
        error.set(None);
        spawn(async move {
            let answer = if forever {
                host.delete(&format!("{}/forever", item_path(&id))).await
            } else {
                host.post_empty(&format!("{}/restore", item_path(&id)))
                    .await
            };
            match answer {
                Ok(()) => {
                    if let Load::Ready(all) = &mut *items.write() {
                        all.retain(|b| b.item.id != id);
                    }
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let empty_host = host.clone();
    let empty = move |_| {
        let host = empty_host.clone();
        emptying.set(false);
        error.set(None);
        spawn(async move {
            match host.delete("/api/work-items/trash").await {
                Ok(()) => items.set(Load::Ready(Vec::new())),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let found = match items() {
        Load::Reading => return rsx! {},
        Load::Failed(text) => return rsx! { Failure { text: Some(text) } },
        Load::Ready(found) => found,
    };
    rsx! {
        div { class: "flex flex-col gap-3",
            if trash {
                p { class: NOTE, {tf("work.bin.trashNote", &[("days", &TRASH_DAYS.to_string())])} }
            } else {
                p { class: NOTE, {t("work.bin.archiveNote")} }
            }
            if trash && !found.is_empty() {
                if emptying() {
                    div { class: "flex flex-col gap-2 rounded-md border p-3",
                        p { class: "text-sm", {tf("work.bin.confirmEmpty", &[("count", &found.len().to_string())])} }
                        div { class: "flex gap-2",
                            button { class: DANGER, onclick: empty, {t("work.bin.empty")} }
                            button { class: OUTLINE, onclick: move |_| emptying.set(false), {t("work.panel.cancel")} }
                        }
                    }
                } else {
                    div {
                        button { class: OUTLINE, onclick: move |_| emptying.set(true),
                            Icon { icon: IconType::Trash2, class: "size-4" }
                            {t("work.bin.empty")}
                        }
                    }
                }
            }
            BinRows {
                items: found,
                trash,
                onrestore: {
                    let mut act = act.clone();
                    move |id: String| act((id, false))
                },
                onforget: {
                    let mut act = act.clone();
                    move |id: String| act((id, true))
                },
            }
            Failure { text: error() }
        }
    }
}

/// The binned items, each with Restore and, in Trash, Delete forever.
#[component]
pub fn BinRows(
    items: Vec<BinnedWorkItem>,
    trash: bool,
    onrestore: EventHandler<String>,
    onforget: EventHandler<String>,
) -> Element {
    let mut confirming = use_signal(|| None::<String>);
    if items.is_empty() {
        let none = if trash {
            "work.bin.trashEmpty"
        } else {
            "work.bin.archiveEmpty"
        };
        return rsx! { p { class: NOTE, {t(none)} } };
    }
    let when = if trash {
        "work.bin.deletedOn"
    } else {
        "work.bin.archivedOn"
    };
    rsx! {
        ul { class: "flex flex-col divide-y rounded-md border",
            for binned in items {
                li { key: "{binned.item.id}", class: "flex flex-wrap items-center gap-3 p-3",
                    div { class: "flex min-w-0 flex-1 flex-col",
                        span { class: "truncate text-sm font-medium",
                            "#{binned.item.number} {binned.item.title}"
                        }
                        span { class: "text-xs text-muted-foreground",
                            {tf(when, &[("date", &date(binned.at))])}
                        }
                    }
                    if confirming().as_deref() == Some(binned.item.id.as_str()) {
                        span { class: "text-sm", {t("work.bin.confirmForget")} }
                        button {
                            class: DANGER,
                            onclick: {
                                let id = binned.item.id.clone();
                                move |_| {
                                    confirming.set(None);
                                    onforget.call(id.clone());
                                }
                            },
                            {t("work.bin.forget")}
                        }
                        button { class: OUTLINE, onclick: move |_| confirming.set(None), {t("work.panel.cancel")} }
                    } else {
                        button {
                            class: OUTLINE,
                            onclick: {
                                let id = binned.item.id.clone();
                                move |_| onrestore.call(id.clone())
                            },
                            {t("work.bin.restore")}
                        }
                        if trash {
                            button {
                                class: OUTLINE,
                                onclick: {
                                    let id = binned.item.id.clone();
                                    move |_| confirming.set(Some(id.clone()))
                                },
                                {t("work.bin.forget")}
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::{WorkItem, WorkItemPriority, WorkItemState};

    fn binned(number: i64, title: &str) -> BinnedWorkItem {
        BinnedWorkItem {
            item: WorkItem {
                id: format!("w{number}"),
                number,
                title: title.into(),
                description: String::new(),
                state: WorkItemState::Done,
                priority: WorkItemPriority::None,
                labels: Vec::new(),
                start_date: None,
                due_date: None,
                estimate: None,
                item_type: "task".into(),
                project_id: None,
                state_id: None,
                pull_request: None,
                agent: None,
                created_at: 0,
                updated_at: 0,
                properties: Default::default(),
                customer_ids: Vec::new(),
            },
            at: 0,
        }
    }

    fn render(page: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(page);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[component]
    fn Trash() -> Element {
        crate::capabilities::use_platform_provider();
        crate::i18n::use_language_provider();
        rsx! { BinRows { items: vec![binned(4, "Old spike")], trash: true, onrestore: |_| {}, onforget: |_| {} } }
    }

    #[component]
    fn Archive() -> Element {
        crate::capabilities::use_platform_provider();
        crate::i18n::use_language_provider();
        rsx! { BinRows { items: vec![binned(4, "Old spike")], trash: false, onrestore: |_| {}, onforget: |_| {} } }
    }

    #[component]
    fn EmptyTrash() -> Element {
        crate::capabilities::use_platform_provider();
        crate::i18n::use_language_provider();
        rsx! { BinRows { items: Vec::new(), trash: true, onrestore: |_| {}, onforget: |_| {} } }
    }

    #[test]
    fn trash_offers_delete_forever_and_archives_only_restore() {
        let trash = render(Trash);
        assert!(trash.contains("#4 Old spike"), "{trash}");
        assert!(trash.contains("Restore"), "{trash}");
        assert!(trash.contains("Delete forever"), "{trash}");
        let archive = render(Archive);
        assert!(archive.contains("Restore"), "{archive}");
        assert!(!archive.contains("Delete forever"), "{archive}");
        assert!(render(EmptyTrash).contains("Trash is empty."));
    }
}
