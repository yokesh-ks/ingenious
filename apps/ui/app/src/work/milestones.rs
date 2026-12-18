//! The Milestones page (#490): cycles, which are dated stretches of work,
//! and modules, which group items across cycles. Each lists its items with
//! their progress, and items can be added by number and taken out again.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    AddWorkGroupItemRequest, CreateWorkCycleRequest, CreateWorkModuleRequest, WorkCycle,
    WorkItemLink, WorkItemState, WorkModule,
};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY};
use crate::shell::encode;

use super::relations::{percent, typed_number};

// i18n: not translatable (host paths)
const CYCLES_PATH: &str = "/api/work-cycles";
const MODULES_PATH: &str = "/api/work-modules";

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const LABEL: &str = "flex flex-col gap-1 text-sm";
const CARD: &str = "flex flex-col gap-3 rounded-md border p-4";

/// Reads a list from the host again whenever `version` moves.
pub(super) fn use_list<T: serde::de::DeserializeOwned + Clone + 'static>(
    path: &'static str,
    version: Signal<u32>,
) -> Signal<Load<Vec<T>>> {
    let host = use_host();
    let mut found = use_signal(|| Load::Reading);
    let _read = use_resource(move || {
        let _ = version();
        let host = host.clone();
        async move {
            found.set(match host.get::<Vec<T>>(path).await {
                Ok(all) => Load::Ready(all),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });
    found
}

/// The Milestones page: cycles first, then modules.
#[component]
pub fn MilestonesPage() -> Element {
    let mut version = use_signal(|| 0u32);
    let cycles = use_list::<WorkCycle>(CYCLES_PATH, version);
    let modules = use_list::<WorkModule>(MODULES_PATH, version);
    rsx! {
        div { class: "flex max-w-3xl flex-col gap-4",
            p { class: NOTE, {t("work.milestones.intro")} }
            h2 { class: "text-base font-medium", {t("work.milestones.cycles")} }
            match cycles() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.milestones.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(all) => rsx! {
                    if all.is_empty() {
                        p { class: NOTE, {t("work.milestones.noCycles")} }
                    }
                    for cycle in all {
                        GroupCard {
                            key: "{cycle.id}",
                            path: format!("{CYCLES_PATH}/{}", encode(&cycle.id)),
                            name: cycle.name.clone(),
                            detail: tf("work.milestones.dates", &[("start", &cycle.start_date), ("end", &cycle.end_date)]),
                            items: cycle.items.clone(),
                            done: cycle.done,
                            onchanged: move |_| version += 1,
                        }
                    }
                },
            }
            NewCycle { onadded: move |_| version += 1 }
            h2 { class: "pt-4 text-base font-medium", {t("work.milestones.modules")} }
            match modules() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.milestones.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(all) => rsx! {
                    if all.is_empty() {
                        p { class: NOTE, {t("work.milestones.noModules")} }
                    }
                    for module in all {
                        GroupCard {
                            key: "{module.id}",
                            path: format!("{MODULES_PATH}/{}", encode(&module.id)),
                            name: module.name.clone(),
                            detail: module.description.clone(),
                            items: module.items.clone(),
                            done: module.done,
                            onchanged: move |_| version += 1,
                        }
                    }
                },
            }
            NewModule { onadded: move |_| version += 1 }
        }
    }
}

/// One cycle or module: its items with progress, and ways to change them.
#[component]
fn GroupCard(
    path: String,
    name: String,
    detail: String,
    items: Vec<WorkItemLink>,
    done: u32,
    onchanged: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut number = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);

    let add_host = host.clone();
    let add_path = format!("{path}/items");
    let add = move |e: FormEvent| {
        e.prevent_default();
        let Some(n) = typed_number(&number()) else {
            error.set(Some(t("work.relation.numberInvalid")));
            return;
        };
        let host = add_host.clone();
        let path = add_path.clone();
        error.set(None);
        spawn(async move {
            let body = AddWorkGroupItemRequest { number: n };
            match host.post::<_, serde_json::Value>(&path, &body).await {
                Ok(_) => {
                    number.set(String::new());
                    onchanged.call(());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let remove_host = host.clone();
    let remove_path = path.clone();
    let mut remove = move |item: String| {
        let host = remove_host.clone();
        let path = format!("{remove_path}/items/{}", encode(&item));
        error.set(None);
        spawn(async move {
            match host.delete(&path).await {
                Ok(()) => onchanged.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let delete_host = host.clone();
    let delete_path = path.clone();
    let delete = move |_| {
        let host = delete_host.clone();
        let path = delete_path.clone();
        error.set(None);
        spawn(async move {
            match host.delete(&path).await {
                Ok(()) => onchanged.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    rsx! {
        section { class: CARD, "data-group": "{name}",
            div { class: "flex items-start justify-between gap-2",
                div { class: "flex flex-col",
                    h3 { class: "text-sm font-medium", "{name}" }
                    if !detail.is_empty() {
                        span { class: SMALL, "{detail}" }
                    }
                }
                button {
                    class: DANGER,
                    r#type: "button",
                    "aria-label": tf("work.milestones.delete", &[("name", &name)]),
                    onclick: delete,
                    Icon { icon: IconType::Trash2, class: "size-4" }
                }
            }
            GroupItems {
                items: items.clone(),
                done,
                onremove: move |item: String| remove(item),
            }
            form { class: "flex gap-2", onsubmit: add,
                label { class: "flex-1",
                    span { class: "sr-only", {t("work.relation.otherNumber")} }
                    input {
                        class: INPUT,
                        placeholder: t("work.relation.otherNumber"),
                        value: "{number}",
                        oninput: move |e| number.set(e.value()),
                    }
                }
                button {
                    class: OUTLINE,
                    r#type: "submit",
                    disabled: typed_number(&number()).is_none(),
                    {t("work.milestones.addItem")}
                }
            }
            Failure { text: error() }
        }
    }
}

/// A group's progress and its items, each with a way to take it out.
#[component]
fn GroupItems(items: Vec<WorkItemLink>, done: u32, onremove: EventHandler<String>) -> Element {
    let total = items.len();
    let share = percent(done, total);
    let done_text = done.to_string();
    let total_text = total.to_string();
    rsx! {
        div { class: "flex flex-col gap-1", "data-progress": "{share}",
            span { class: SMALL, {tf("work.relation.progress", &[("done", &done_text), ("total", &total_text)])} }
            div { class: "h-1.5 w-full rounded-full bg-muted",
                div { class: "h-1.5 rounded-full bg-primary", style: "width: {share}%" }
            }
        }
        if items.is_empty() {
            p { class: NOTE, {t("work.milestones.noItems")} }
        } else {
            ul { class: "flex flex-col gap-1",
                for item in items.clone() {
                    li { key: "{item.id}", class: "flex items-center gap-2 text-sm",
                        span { class: SMALL, "#{item.number}" }
                        span {
                            class: if matches!(item.state, WorkItemState::Done | WorkItemState::Cancelled) { "flex-1 truncate line-through text-muted-foreground" } else { "flex-1 truncate" },
                            "{item.title}"
                        }
                        button {
                            class: GHOST,
                            r#type: "button",
                            "aria-label": tf("work.milestones.removeItem", &[("number", &item.number.to_string())]),
                            onclick: {
                                let id = item.id.clone();
                                move |_| onremove.call(id.clone())
                            },
                            Icon { icon: IconType::X, class: "size-4" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn NewCycle(onadded: EventHandler<()>) -> Element {
    let host = use_host();
    let mut name = use_signal(String::new);
    let mut start = use_signal(String::new);
    let mut end = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let add = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let body = CreateWorkCycleRequest {
            name: name(),
            start_date: start(),
            end_date: end(),
        };
        error.set(None);
        spawn(async move {
            match host.post::<_, WorkCycle>(CYCLES_PATH, &body).await {
                Ok(_) => {
                    name.set(String::new());
                    start.set(String::new());
                    end.set(String::new());
                    onadded.call(());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let ready = !name().trim().is_empty() && !start().is_empty() && !end().is_empty();
    rsx! {
        form { class: CARD, "data-form": "new-cycle", onsubmit: add,
            h3 { class: "text-sm font-medium", {t("work.milestones.newCycle")} }
            label { class: LABEL,
                {t("work.milestones.name")}
                input { class: INPUT, value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            div { class: "grid grid-cols-2 gap-3",
                label { class: LABEL,
                    {t("work.milestones.start")}
                    input { class: INPUT, r#type: "date", value: "{start}", oninput: move |e| start.set(e.value()) }
                }
                label { class: LABEL,
                    {t("work.milestones.end")}
                    input { class: INPUT, r#type: "date", value: "{end}", oninput: move |e| end.set(e.value()) }
                }
            }
            div {
                button { class: PRIMARY, r#type: "submit", disabled: !ready, {t("work.milestones.addCycle")} }
            }
            Failure { text: error() }
        }
    }
}

#[component]
fn NewModule(onadded: EventHandler<()>) -> Element {
    let host = use_host();
    let mut name = use_signal(String::new);
    let mut description = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let add = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let body = CreateWorkModuleRequest {
            name: name(),
            description: description(),
        };
        error.set(None);
        spawn(async move {
            match host.post::<_, WorkModule>(MODULES_PATH, &body).await {
                Ok(_) => {
                    name.set(String::new());
                    description.set(String::new());
                    onadded.call(());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        form { class: CARD, "data-form": "new-module", onsubmit: add,
            h3 { class: "text-sm font-medium", {t("work.milestones.newModule")} }
            label { class: LABEL,
                {t("work.milestones.name")}
                input { class: INPUT, value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            label { class: LABEL,
                {t("work.milestones.description")}
                input { class: INPUT, value: "{description}", oninput: move |e| description.set(e.value()) }
            }
            div {
                button { class: PRIMARY, r#type: "submit", disabled: name().trim().is_empty(), {t("work.milestones.addModule")} }
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_shows_its_items_and_progress() {
        #[component]
        fn Card() -> Element {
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
                GroupItems {
                    items: vec![link(1, WorkItemState::Done), link(2, WorkItemState::Todo)],
                    done: 1,
                    onremove: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Card);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("line-through"), "{html}");
        assert!(html.contains("data-progress=\"50\""), "{html}");
        assert!(html.contains("Item 2"), "{html}");
    }
}
