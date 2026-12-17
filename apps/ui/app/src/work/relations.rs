//! An item's parent, sub-items and relations (#486), in its panel.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    AddWorkRelationRequest, SetWorkItemParentRequest, WorkItem, WorkItemLink, WorkItemRelations,
    WorkItemState, WorkRelationKind,
};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{Failure, GHOST, INPUT, Load, OUTLINE, SELECT};
use crate::shell::encode;

const SMALL: &str = "text-xs text-muted-foreground";
const NOTE: &str = "text-sm text-muted-foreground";

/// The words for how another item stands to this one.
pub fn relation_label(kind: WorkRelationKind) -> String {
    t(match kind {
        WorkRelationKind::Blocks => "work.relation.blocks",
        WorkRelationKind::BlockedBy => "work.relation.blockedBy",
        WorkRelationKind::RelatesTo => "work.relation.relatesTo",
        WorkRelationKind::Duplicates => "work.relation.duplicates",
        WorkRelationKind::DuplicatedBy => "work.relation.duplicatedBy",
    })
}

/// An item number as typed, with or without `#`.
pub fn typed_number(text: &str) -> Option<i64> {
    text.trim()
        .trim_start_matches('#')
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
}

/// The share of sub-items done, as a whole percent.
pub fn percent(done: u32, total: usize) -> u32 {
    (done as usize * 100).checked_div(total).unwrap_or(0) as u32
}

fn relations_path(id: &str) -> String {
    format!("/api/work-items/{}/relations", encode(id))
}

/// The item's parent, sub-items with their progress, and relations, with
/// ways to change each. After a change the item is read again and handed
/// to `onsaved`, so its activity shows the change.
#[component]
pub fn ItemRelations(item: WorkItem, onsaved: EventHandler<WorkItem>) -> Element {
    let host = use_host();
    let mut found = use_signal(|| Load::<WorkItemRelations>::Reading);
    let mut error = use_signal(|| None::<String>);
    let mut parent_box = use_signal(String::new);
    let mut other_box = use_signal(String::new);
    let mut kind = use_signal(|| WorkRelationKind::RelatesTo);
    let id = item.id.clone();
    let stamp = item.updated_at;

    let read_host = host.clone();
    let read_id = id.clone();
    let _read = use_resource(use_reactive!(|stamp| {
        let host = read_host.clone();
        let path = relations_path(&read_id);
        let _ = stamp;
        async move {
            found.set(match host.get::<WorkItemRelations>(&path).await {
                Ok(all) => Load::Ready(all),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    }));

    // Reads the item again after a change, so the panel and its activity
    // follow.
    let refresh_host = host.clone();
    let refresh_id = id.clone();
    let refresh = move || {
        let host = refresh_host.clone();
        let path = format!("/api/work-items/{}", encode(&refresh_id));
        async move {
            if let Ok(saved) = host.get::<WorkItem>(&path).await {
                onsaved.call(saved);
            }
        }
    };

    let parent_host = host.clone();
    let parent_id = id.clone();
    let parent_refresh = refresh.clone();
    let set_parent = move |number: Option<i64>| {
        let host = parent_host.clone();
        let path = format!("/api/work-items/{}/parent", encode(&parent_id));
        let refresh = parent_refresh.clone();
        error.set(None);
        spawn(async move {
            let body = SetWorkItemParentRequest { number };
            match host.put::<_, WorkItemRelations>(&path, &body).await {
                Ok(all) => {
                    found.set(Load::Ready(all));
                    parent_box.set(String::new());
                    refresh().await;
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let mut set_parent_box = set_parent.clone();
    let mut clear_parent = set_parent.clone();

    let add_host = host.clone();
    let add_id = id.clone();
    let add_refresh = refresh.clone();
    let add = move |_| {
        let Some(number) = typed_number(&other_box()) else {
            error.set(Some(t("work.relation.numberInvalid")));
            return;
        };
        let host = add_host.clone();
        let path = relations_path(&add_id);
        let refresh = add_refresh.clone();
        let body = AddWorkRelationRequest {
            kind: kind(),
            number,
        };
        error.set(None);
        spawn(async move {
            match host.post::<_, WorkItemRelations>(&path, &body).await {
                Ok(all) => {
                    found.set(Load::Ready(all));
                    other_box.set(String::new());
                    refresh().await;
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let remove_host = host.clone();
    let remove_id = id.clone();
    let remove_refresh = refresh.clone();
    let remove = move |(kind, other): (WorkRelationKind, String)| {
        let host = remove_host.clone();
        let path = format!(
            "{}/{}/{}",
            relations_path(&remove_id),
            kind.as_str(),
            encode(&other)
        );
        let refresh = remove_refresh.clone();
        error.set(None);
        spawn(async move {
            match host.delete(&path).await {
                Ok(()) => refresh().await,
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let Load::Ready(all) = found() else {
        return match found() {
            Load::Failed(text) => rsx! { Failure { text: Some(text) } },
            _ => rsx! {},
        };
    };
    let total = all.children.len();
    let done = all.children_done.to_string();
    let count = total.to_string();
    let share = percent(all.children_done, total);
    rsx! {
        section { class: "flex flex-col gap-3", "data-block": "relations",
            h3 { class: "pt-2 text-sm font-medium", {t("work.relation.parent")} }
            if let Some(parent) = all.parent.clone() {
                div { class: "flex items-center gap-2 text-sm", "data-parent": "{parent.number}",
                    ItemName { item: parent.clone() }
                    button {
                        class: GHOST,
                        r#type: "button",
                        "aria-label": t("work.relation.removeParent"),
                        onclick: move |_| clear_parent(None),
                        Icon { icon: IconType::X, class: "size-4" }
                    }
                }
            } else {
                div { class: "flex gap-2",
                    label { class: "flex-1",
                        span { class: "sr-only", {t("work.relation.parentNumber")} }
                        input {
                            class: INPUT,
                            placeholder: t("work.relation.parentNumber"),
                            value: "{parent_box}",
                            oninput: move |e| parent_box.set(e.value()),
                        }
                    }
                    button {
                        class: OUTLINE,
                        r#type: "button",
                        disabled: typed_number(&parent_box()).is_none(),
                        onclick: move |_| set_parent_box(typed_number(&parent_box())),
                        {t("work.relation.setParent")}
                    }
                }
            }
            h3 { class: "pt-2 text-sm font-medium", {t("work.relation.subItems")} }
            if all.children.is_empty() {
                p { class: NOTE, {t("work.relation.noSubItems")} }
            } else {
                div { class: "flex flex-col gap-1", "data-progress": "{share}",
                    span { class: SMALL, {tf("work.relation.progress", &[("done", &done), ("total", &count)])} }
                    div { class: "h-1.5 w-full rounded-full bg-muted",
                        div { class: "h-1.5 rounded-full bg-primary", style: "width: {share}%" }
                    }
                }
                ul { class: "flex flex-col gap-1",
                    for child in all.children.clone() {
                        li { key: "{child.id}", class: "text-sm", ItemName { item: child } }
                    }
                }
            }
            h3 { class: "pt-2 text-sm font-medium", {t("work.relation.relations")} }
            if all.relations.is_empty() {
                p { class: NOTE, {t("work.relation.noRelations")} }
            } else {
                ul { class: "flex flex-col gap-1",
                    for relation in all.relations.clone() {
                        li {
                            key: "{relation.kind.as_str()}-{relation.item.id}",
                            class: "flex items-center gap-2 text-sm",
                            "data-relation": relation.kind.as_str(),
                            span { class: SMALL, {relation_label(relation.kind)} }
                            ItemName { item: relation.item.clone() }
                            button {
                                class: GHOST,
                                r#type: "button",
                                "aria-label": tf("work.relation.remove", &[("number", &relation.item.number.to_string())]),
                                onclick: {
                                    let mut remove = remove.clone();
                                    let target = (relation.kind, relation.item.id.clone());
                                    move |_| remove(target.clone())
                                },
                                Icon { icon: IconType::X, class: "size-4" }
                            }
                        }
                    }
                }
            }
            div { class: "grid grid-cols-[auto_1fr_auto] gap-2",
                label {
                    span { class: "sr-only", {t("work.relation.kind")} }
                    select {
                        class: SELECT,
                        onchange: move |e| {
                            if let Some(picked) = WorkRelationKind::parse(&e.value()) {
                                kind.set(picked);
                            }
                        },
                        for k in WorkRelationKind::ALL {
                            option { key: "{k.as_str()}", value: k.as_str(), selected: k == kind(), {relation_label(k)} }
                        }
                    }
                }
                label {
                    span { class: "sr-only", {t("work.relation.otherNumber")} }
                    input {
                        class: INPUT,
                        placeholder: t("work.relation.otherNumber"),
                        value: "{other_box}",
                        oninput: move |e| other_box.set(e.value()),
                    }
                }
                button { class: OUTLINE, r#type: "button", onclick: add, {t("work.relation.add")} }
            }
            Failure { text: error() }
        }
    }
}

/// Another item's number and title, struck through once it is done.
#[component]
fn ItemName(item: WorkItemLink) -> Element {
    let finished = matches!(item.state, WorkItemState::Done | WorkItemState::Cancelled);
    rsx! {
        span { class: "flex min-w-0 items-center gap-1",
            span { class: SMALL, "#{item.number}" }
            span { class: if finished { "truncate line-through text-muted-foreground" } else { "truncate" }, "{item.title}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_progress_read_plainly() {
        assert_eq!(typed_number("#12"), Some(12));
        assert_eq!(typed_number(" 7 "), Some(7));
        assert_eq!(typed_number("x"), None);
        assert_eq!(typed_number("0"), None);
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(0, 0), 0);
        for kind in WorkRelationKind::ALL {
            assert!(!relation_label(kind).is_empty());
        }
    }

    #[test]
    fn a_finished_item_is_struck_through() {
        #[component]
        fn Names() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            let link = |number: i64, state| WorkItemLink {
                id: format!("w{number}"),
                number,
                title: format!("Item {number}"),
                state,
                item_type: "task".into(),
            };
            rsx! {
                ItemName { item: link(1, WorkItemState::Done) }
                ItemName { item: link(2, WorkItemState::Todo) }
            }
        }
        let mut dom = VirtualDom::new(Names);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("line-through"), "{html}");
        assert!(html.contains("#2") && html.contains("Item 2"), "{html}");
    }
}
