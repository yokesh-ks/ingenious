//! Each repository's workflow (#484): its states in order, each in one of
//! five groups. States can be added, renamed, regrouped and moved, and a
//! work item in a repository picks one of them.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    CreateWorkStateRequest, Project, ReorderWorkStatesRequest, UpdateWorkStateRequest, WorkState,
    WorkStateGroup,
};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY};
use crate::shell::encode;

const NOTE: &str = "text-sm text-muted-foreground";

/// The words for a group.
pub fn group_label(group: WorkStateGroup) -> String {
    t(match group {
        WorkStateGroup::Backlog => "work.group.backlog",
        WorkStateGroup::Unstarted => "work.group.unstarted",
        WorkStateGroup::Started => "work.group.started",
        WorkStateGroup::Completed => "work.group.completed",
        WorkStateGroup::Cancelled => "work.group.cancelled",
    })
}

/// Where the repository's workflow lives on the host.
pub fn states_path(project: &str) -> String {
    format!("/api/repositories/{}/work-states", encode(project))
}

/// The order after moving the state at `index` one place up or down, or
/// nothing when it is already at that end.
pub fn moved(ids: &[String], index: usize, up: bool) -> Option<Vec<String>> {
    let other = if up { index.checked_sub(1)? } else { index + 1 };
    if index >= ids.len() || other >= ids.len() {
        return None;
    }
    let mut order = ids.to_vec();
    order.swap(index, other);
    Some(order)
}

/// The Repositories page: pick a repository and change its workflow.
#[component]
pub fn RepositoriesPage() -> Element {
    let host = use_host();
    let projects = use_resource(move || {
        let host = host.clone();
        async move { host.get::<Vec<Project>>("/api/repositories").await }
    });
    let mut chosen = use_signal(|| None::<String>);
    let list = match &*projects.read() {
        Some(Ok(list)) => Load::Ready(list.clone()),
        Some(Err(e)) => Load::Failed(host_error(e)),
        None => Load::Reading,
    };
    let picked = match (&list, chosen()) {
        (_, Some(id)) => Some(id),
        (Load::Ready(all), None) => all.first().map(|p| p.id.clone()),
        _ => None,
    };
    rsx! {
        div { class: "flex flex-col gap-2",
            match list.clone() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.workflow.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(all) if all.is_empty() => rsx! {
                    p { class: NOTE, {t("session.projectsNav.noProjectsYet")} }
                },
                Load::Ready(all) => rsx! {
                    div { class: "flex flex-wrap gap-2", role: "tablist",
                        for project in all {
                            button {
                                key: "{project.id}",
                                r#type: "button",
                                role: "tab",
                                "aria-selected": if picked.as_deref() == Some(project.id.as_str()) { "true" } else { "false" },
                                class: if picked.as_deref() == Some(project.id.as_str()) { PRIMARY } else { OUTLINE },
                                onclick: {
                                    let id = project.id.clone();
                                    move |_| chosen.set(Some(id.clone()))
                                },
                                {project.name.clone()}
                            }
                        }
                    }
                },
            }
            if let Some(project) = picked {
                WorkflowEditor { key: "{project}", project: project.clone() }
                if let Load::Ready(all) = list {
                    crate::work::workspace::WorkspaceEditor { key: "ws-{project}", project, all }
                }
            }
        }
    }
}

/// One repository's workflow, read from the host and changed there.
#[component]
pub fn WorkflowEditor(project: String) -> Element {
    let host = use_host();
    let mut states = use_signal(|| Load::<Vec<WorkState>>::Reading);
    let mut error = use_signal(|| None::<String>);
    let path = states_path(&project);

    let read_host = host.clone();
    let read_path = path.clone();
    let _read = use_resource(move || {
        let host = read_host.clone();
        let path = read_path.clone();
        async move {
            states.set(match host.get::<Vec<WorkState>>(&path).await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });

    let change_host = host.clone();
    let change = move |(id, patch): (String, UpdateWorkStateRequest)| {
        let host = change_host.clone();
        error.set(None);
        spawn(async move {
            let path = format!("/api/work-states/{}", encode(&id));
            match host.patch::<_, WorkState>(&path, &patch).await {
                Ok(saved) => {
                    if let Load::Ready(all) = &mut *states.write()
                        && let Some(slot) = all.iter_mut().find(|s| s.id == saved.id)
                    {
                        *slot = saved;
                    }
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let order_host = host.clone();
    let order_path = format!("{path}/order");
    let reorder = move |ids: Vec<String>| {
        let host = order_host.clone();
        let path = order_path.clone();
        error.set(None);
        spawn(async move {
            let body = ReorderWorkStatesRequest { ids };
            match host.put::<_, Vec<WorkState>>(&path, &body).await {
                Ok(found) => states.set(Load::Ready(found)),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let add_host = host.clone();
    let add = move |body: CreateWorkStateRequest| {
        let host = add_host.clone();
        let path = path.clone();
        error.set(None);
        spawn(async move {
            match host.post::<_, WorkState>(&path, &body).await {
                Ok(made) => {
                    if let Load::Ready(all) = &mut *states.write() {
                        all.push(made);
                    }
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    rsx! {
        section { class: "flex flex-col gap-3 pt-2", "aria-label": t("work.workflow.label"),
            h2 { class: "text-lg font-semibold", {t("work.workflow.label")} }
            Failure { text: error() }
            match states() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.workflow.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(all) => rsx! {
                    WorkflowRows {
                        states: all,
                        onchange: change,
                        onreorder: reorder,
                    }
                    AddState { onadd: add }
                },
            }
        }
    }
}

/// The states in order, each with its name, its group and arrows to move it.
#[component]
pub fn WorkflowRows(
    states: Vec<WorkState>,
    onchange: EventHandler<(String, UpdateWorkStateRequest)>,
    onreorder: EventHandler<Vec<String>>,
) -> Element {
    let ids: Vec<String> = states.iter().map(|s| s.id.clone()).collect();
    let count = states.len();
    rsx! {
        ol { class: "flex flex-col gap-2",
            for (index, state) in states.into_iter().enumerate() {
                li {
                    key: "{state.id}",
                    class: "flex items-center gap-2",
                    "data-state": "{state.id}",
                    "data-group": state.group.as_str(),
                    input {
                        class: INPUT,
                        "aria-label": tf("work.workflow.nameOf", &[("name", &state.name)]),
                        value: "{state.name}",
                        onchange: {
                            let id = state.id.clone();
                            move |e: FormEvent| onchange.call((id.clone(), UpdateWorkStateRequest {
                                name: Some(e.value()),
                                group: None,
                            }))
                        },
                    }
                    select {
                        class: "{INPUT} max-w-40",
                        "aria-label": tf("work.workflow.groupOf", &[("name", &state.name)]),
                        onchange: {
                            let id = state.id.clone();
                            move |e: FormEvent| {
                                if let Some(group) = WorkStateGroup::parse(&e.value()) {
                                    onchange.call((id.clone(), UpdateWorkStateRequest {
                                        name: None,
                                        group: Some(group),
                                    }));
                                }
                            }
                        },
                        for group in WorkStateGroup::ALL {
                            option {
                                key: "{group.as_str()}",
                                value: group.as_str(),
                                selected: group == state.group,
                                {group_label(group)}
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        class: GHOST,
                        disabled: index == 0,
                        "aria-label": tf("work.workflow.moveUp", &[("name", &state.name)]),
                        onclick: {
                            let ids = ids.clone();
                            move |_| {
                                if let Some(order) = moved(&ids, index, true) {
                                    onreorder.call(order);
                                }
                            }
                        },
                        Icon { icon: IconType::ArrowUp, class: "size-4" }
                    }
                    button {
                        r#type: "button",
                        class: GHOST,
                        disabled: index + 1 == count,
                        "aria-label": tf("work.workflow.moveDown", &[("name", &state.name)]),
                        onclick: {
                            let ids = ids.clone();
                            move |_| {
                                if let Some(order) = moved(&ids, index, false) {
                                    onreorder.call(order);
                                }
                            }
                        },
                        Icon { icon: IconType::ArrowDown, class: "size-4" }
                    }
                }
            }
        }
    }
}

/// The form that adds a state at the end of the workflow.
#[component]
fn AddState(onadd: EventHandler<CreateWorkStateRequest>) -> Element {
    let mut name = use_signal(String::new);
    let mut group = use_signal(|| WorkStateGroup::Started);
    rsx! {
        form {
            class: "flex items-center gap-2",
            onsubmit: move |e| {
                e.prevent_default();
                let text = name().trim().to_owned();
                if !text.is_empty() {
                    onadd.call(CreateWorkStateRequest { name: text, group: group() });
                    name.set(String::new());
                }
            },
            input {
                class: INPUT,
                placeholder: t("work.workflow.newState"),
                "aria-label": t("work.workflow.newState"),
                value: "{name}",
                oninput: move |e| name.set(e.value()),
            }
            select {
                class: "{INPUT} max-w-40",
                "aria-label": t("work.workflow.newGroup"),
                onchange: move |e| {
                    if let Some(picked) = WorkStateGroup::parse(&e.value()) {
                        group.set(picked);
                    }
                },
                for choice in WorkStateGroup::ALL {
                    option {
                        key: "{choice.as_str()}",
                        value: choice.as_str(),
                        selected: choice == group(),
                        {group_label(choice)}
                    }
                }
            }
            button {
                r#type: "submit",
                class: PRIMARY,
                disabled: name().trim().is_empty(),
                Icon { icon: IconType::Plus, class: "size-4" }
                {t("work.workflow.add")}
            }
        }
    }
}

/// The state picker in an item's panel: the repository's workflow when the
/// item has one, else the plain states.
#[component]
pub fn RepositoryStates(
    project: String,
    current: Option<String>,
    onpick: EventHandler<String>,
) -> Element {
    let host = use_host();
    let path = states_path(&project);
    let states = use_resource(move || {
        let host = host.clone();
        let path = path.clone();
        async move { host.get::<Vec<WorkState>>(&path).await }
    });
    let found = match &*states.read() {
        Some(Ok(all)) => all.clone(),
        _ => Vec::new(),
    };
    rsx! {
        select {
            class: INPUT,
            onchange: move |e| onpick.call(e.value()),
            for state in found {
                option {
                    key: "{state.id}",
                    value: "{state.id}",
                    selected: current.as_deref() == Some(state.id.as_str()),
                    {state.name.clone()}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(id: &str, name: &str, group: WorkStateGroup, position: i64) -> WorkState {
        WorkState {
            id: id.into(),
            project_id: "p1".into(),
            name: name.into(),
            group,
            position,
            created_at: 0,
        }
    }

    #[test]
    fn a_state_moves_one_place_and_stops_at_the_ends() {
        let ids: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert_eq!(moved(&ids, 1, true).unwrap(), ["b", "a", "c"]);
        assert_eq!(moved(&ids, 1, false).unwrap(), ["a", "c", "b"]);
        assert_eq!(moved(&ids, 0, true), None);
        assert_eq!(moved(&ids, 2, false), None);
        assert_eq!(moved(&ids, 5, true), None);
    }

    #[test]
    fn each_state_shows_its_name_group_and_arrows_in_order() {
        fn view() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! {
                WorkflowRows {
                    states: vec![
                        state("s1", "Backlog", WorkStateGroup::Backlog, 0),
                        state("s2", "In Review", WorkStateGroup::Started, 1),
                    ],
                    onchange: |_| {},
                    onreorder: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(view);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let first = html.find("data-state=\"s1\"").expect("first");
        let second = html.find("data-state=\"s2\"").expect("second");
        assert!(first < second, "{html}");
        assert!(html.contains("data-group=\"started\""), "{html}");
        assert!(html.contains("value=\"In Review\""), "{html}");
        assert!(html.contains("Move In Review up"), "{html}");
        assert_eq!(group_label(WorkStateGroup::Unstarted), "Unstarted");
    }
}
