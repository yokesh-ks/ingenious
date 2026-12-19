//! The Initiatives and Releases pages (#491). An initiative groups epics
//! toward a goal and shows how far their sub-items have got; a release
//! groups items into a version and writes release notes from the finished
//! ones.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    AddWorkGroupItemRequest, CreateWorkPlanRequest, InitiativeEpic, WorkInitiative, WorkItemLink,
    WorkItemState, WorkRelease,
};

use crate::host::use_host;
use crate::i18n::{count, t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY};
use crate::shell::encode;
use crate::views::copy_button::CopyButton;

use super::milestones::use_list;
use super::relations::{percent, typed_number};

// i18n: not translatable (host paths)
const INITIATIVES_PATH: &str = "/api/work-initiatives";
// i18n: not translatable (host paths)
const RELEASES_PATH: &str = "/api/work-releases";

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const LABEL: &str = "flex flex-col gap-1 text-sm";
const CARD: &str = "flex flex-col gap-3 rounded-md border p-4";

/// A plan's dates and description in one line.
fn detail(target_date: &Option<String>, description: &str) -> String {
    match target_date {
        Some(date) if description.is_empty() => tf("work.plans.target", &[("date", date)]),
        Some(date) => tf(
            "work.plans.targetAndDescription",
            &[("date", date), ("description", description)],
        ),
        None => description.to_string(),
    }
}

fn finished(state: WorkItemState) -> bool {
    matches!(state, WorkItemState::Done | WorkItemState::Cancelled)
}

/// The Initiatives page.
#[component]
pub fn InitiativesPage() -> Element {
    let mut version = use_signal(|| 0u32);
    let all = use_list::<WorkInitiative>(INITIATIVES_PATH, version);
    rsx! {
        div { class: "flex max-w-3xl flex-col gap-4",
            p { class: NOTE, {t("work.plans.initiativesIntro")} }
            match all() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.milestones.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(list) => rsx! {
                    if list.is_empty() {
                        p { class: NOTE, {t("work.plans.noInitiatives")} }
                    }
                    for initiative in list {
                        PlanCard {
                            key: "{initiative.id}",
                            path: format!("{INITIATIVES_PATH}/{}", encode(&initiative.id)),
                            name: initiative.name.clone(),
                            detail: detail(&initiative.target_date, &initiative.description),
                            add_label: t("work.plans.addEpic"),
                            onchanged: move |_| version += 1,
                            Progress { done: initiative.done, total: initiative.total as usize }
                            EpicList {
                                path: format!("{INITIATIVES_PATH}/{}", encode(&initiative.id)),
                                epics: initiative.epics.clone(),
                                onchanged: move |_| version += 1,
                            }
                        }
                    }
                },
            }
            NewPlan {
                path: INITIATIVES_PATH,
                title: t("work.plans.newInitiative"),
                submit: t("work.plans.addInitiative"),
                date_label: t("work.plans.targetDate"),
                onadded: move |_| version += 1,
            }
        }
    }
}

/// The Releases page.
#[component]
pub fn ReleasesPage() -> Element {
    let mut version = use_signal(|| 0u32);
    let all = use_list::<WorkRelease>(RELEASES_PATH, version);
    rsx! {
        div { class: "flex max-w-3xl flex-col gap-4",
            p { class: NOTE, {t("work.plans.releasesIntro")} }
            match all() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.milestones.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(list) => rsx! {
                    if list.is_empty() {
                        p { class: NOTE, {t("work.plans.noReleases")} }
                    }
                    for release in list {
                        PlanCard {
                            key: "{release.id}",
                            path: format!("{RELEASES_PATH}/{}", encode(&release.id)),
                            name: release.name.clone(),
                            detail: detail(&release.target_date, &release.description),
                            add_label: t("work.milestones.addItem"),
                            onchanged: move |_| version += 1,
                            Progress { done: release.done, total: release.items.len() }
                            ItemList {
                                path: format!("{RELEASES_PATH}/{}", encode(&release.id)),
                                items: release.items.clone(),
                                onchanged: move |_| version += 1,
                            }
                            Notes { text: release.notes.clone() }
                        }
                    }
                },
            }
            NewPlan {
                path: RELEASES_PATH,
                title: t("work.plans.newRelease"),
                submit: t("work.plans.addRelease"),
                date_label: t("work.plans.shipDate"),
                onadded: move |_| version += 1,
            }
        }
    }
}

/// One plan: its name, what is in it, a way to add by number and to
/// delete it.
#[component]
fn PlanCard(
    path: String,
    name: String,
    detail: String,
    add_label: String,
    onchanged: EventHandler<()>,
    children: Element,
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

    let delete = move |_| {
        let host = host.clone();
        let path = path.clone();
        error.set(None);
        spawn(async move {
            match host.delete(&path).await {
                Ok(()) => onchanged.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    rsx! {
        section { class: CARD, "data-plan": "{name}",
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
            {children}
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
                    "{add_label}"
                }
            }
            Failure { text: error() }
        }
    }
}

#[component]
fn Progress(done: u32, total: usize) -> Element {
    let share = percent(done, total);
    let done_text = count(u64::from(done));
    let total_text = count(total as u64);
    rsx! {
        div { class: "flex flex-col gap-1", "data-progress": "{share}",
            span { class: SMALL, {tf("work.relation.progress", &[("done", &done_text), ("total", &total_text)])} }
            div { class: "h-1.5 w-full rounded-full bg-muted",
                div { class: "h-1.5 rounded-full bg-primary", style: "width: {share}%" }
            }
        }
    }
}

/// Takes one item out of a plan.
#[component]
fn RemoveButton(path: String, item: WorkItemLink, onchanged: EventHandler<()>) -> Element {
    let host = use_host();
    let mut failed = use_signal(|| false);
    let remove = move |_| {
        let host = host.clone();
        let path = format!("{path}/items/{}", encode(&item.id));
        spawn(async move {
            match host.delete(&path).await {
                Ok(()) => onchanged.call(()),
                Err(_) => failed.set(true),
            }
        });
    };
    rsx! {
        button {
            class: if failed() { format!("{GHOST} text-destructive") } else { GHOST.to_string() },
            r#type: "button",
            "aria-label": tf("work.milestones.removeItem", &[("number", &item.number.to_string())]),
            onclick: remove,
            Icon { icon: IconType::X, class: "size-4" }
        }
    }
}

fn title_class(state: WorkItemState) -> &'static str {
    if finished(state) {
        "flex-1 truncate line-through text-muted-foreground"
    } else {
        "flex-1 truncate"
    }
}

#[component]
fn EpicList(path: String, epics: Vec<InitiativeEpic>, onchanged: EventHandler<()>) -> Element {
    if epics.is_empty() {
        return rsx! { p { class: NOTE, {t("work.plans.noEpics")} } };
    }
    rsx! {
        ul { class: "flex flex-col gap-2",
            for epic in epics {
                li { key: "{epic.item.id}", class: "flex flex-col gap-1", "data-epic": "{epic.item.number}",
                    div { class: "flex items-center gap-2 text-sm",
                        span { class: SMALL, "#{epic.item.number}" }
                        span { class: title_class(epic.item.state), "{epic.item.title}" }
                        span { class: SMALL,
                            {tf("work.relation.progress", &[("done", &count(u64::from(epic.done))), ("total", &count(u64::from(epic.total)))])}
                        }
                        RemoveButton { path: path.clone(), item: epic.item.clone(), onchanged }
                    }
                    div { class: "h-1 w-full rounded-full bg-muted",
                        div {
                            class: "h-1 rounded-full bg-primary/70",
                            style: "width: {percent(epic.done, epic.total as usize)}%",
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ItemList(path: String, items: Vec<WorkItemLink>, onchanged: EventHandler<()>) -> Element {
    if items.is_empty() {
        return rsx! { p { class: NOTE, {t("work.milestones.noItems")} } };
    }
    rsx! {
        ul { class: "flex flex-col gap-1",
            for item in items {
                li { key: "{item.id}", class: "flex items-center gap-2 text-sm",
                    span { class: SMALL, "#{item.number}" }
                    span { class: title_class(item.state), "{item.title}" }
                    RemoveButton { path: path.clone(), item: item.clone(), onchanged }
                }
            }
        }
    }
}

/// The release notes the host wrote, to read and copy.
#[component]
fn Notes(text: String) -> Element {
    rsx! {
        details { class: "flex flex-col gap-2", "data-notes": "",
            summary { class: "cursor-pointer text-sm font-medium", {t("work.plans.notes")} }
            div { class: "flex flex-col gap-2 pt-2",
                pre { class: "max-h-64 overflow-auto rounded-md bg-muted p-3 font-mono text-xs whitespace-pre-wrap", "{text}" }
                div { CopyButton { text: text.clone() } }
            }
        }
    }
}

#[component]
fn NewPlan(
    path: &'static str,
    title: String,
    submit: String,
    date_label: String,
    onadded: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut name = use_signal(String::new);
    let mut description = use_signal(String::new);
    let mut date = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let add = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let body = CreateWorkPlanRequest {
            name: name(),
            description: description(),
            target_date: Some(date()).filter(|d| !d.is_empty()),
        };
        error.set(None);
        spawn(async move {
            match host.post::<_, serde_json::Value>(path, &body).await {
                Ok(_) => {
                    name.set(String::new());
                    description.set(String::new());
                    date.set(String::new());
                    onadded.call(());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        form { class: CARD, "data-form": "new-plan", onsubmit: add,
            h3 { class: "text-sm font-medium", "{title}" }
            label { class: LABEL,
                {t("work.milestones.name")}
                input { class: INPUT, value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            label { class: LABEL,
                {t("work.milestones.description")}
                input { class: INPUT, value: "{description}", oninput: move |e| description.set(e.value()) }
            }
            label { class: LABEL,
                "{date_label}"
                input { class: INPUT, r#type: "date", value: "{date}", oninput: move |e| date.set(e.value()) }
            }
            div {
                button { class: PRIMARY, r#type: "submit", disabled: name().trim().is_empty(), "{submit}" }
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(number: i64, state: WorkItemState) -> WorkItemLink {
        WorkItemLink {
            id: format!("w{number}"),
            number,
            title: format!("Epic {number}"),
            state,
            item_type: "epic".into(),
        }
    }

    #[test]
    fn epics_show_their_own_progress() {
        #[component]
        fn List() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! {
                EpicList {
                    path: "/api/work-initiatives/i1".to_string(),
                    epics: vec![
                        InitiativeEpic { item: link(1, WorkItemState::Done), done: 1, total: 1 },
                        InitiativeEpic { item: link(2, WorkItemState::InProgress), done: 1, total: 4 },
                    ],
                    onchanged: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(List);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("data-epic=\"2\""), "{html}");
        assert!(html.contains("width: 25%"), "{html}");
        assert!(html.contains("line-through"), "{html}");
    }

    #[test]
    fn the_detail_line_joins_the_date_and_description() {
        assert_eq!(detail(&None, "Q3"), "Q3");
        assert!(detail(&Some("2027-03-01".into()), "").contains("2027-03-01"));
    }
}
