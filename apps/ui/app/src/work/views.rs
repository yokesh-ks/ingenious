//! Filters, grouping, order and columns for the work items list, and
//! saved Views (#487).

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    CreateWorkViewRequest, Customer, Project, UpdateWorkViewRequest, WorkGroupBy, WorkItem,
    WorkItemFilters, WorkItemPriority, WorkItemState, WorkLayout, WorkOrderBy, WorkProperty,
    WorkView, WorkViewDisplay,
};

use super::{date_value, priority_label, split_labels, state_label};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::session::lists;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY};
use crate::shell::encode;

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const CHIP: &str = "rounded-full border px-2 py-0.5 text-xs";
const CHIP_ON: &str =
    "rounded-full border border-primary bg-primary px-2 py-0.5 text-xs text-primary-foreground";
const LABEL: &str = "flex flex-col gap-1 text-xs text-muted-foreground";

/// Where saved Views live on the host.
pub const VIEWS: &str = "/api/work-views";

/// Where one View lives on the host.
pub fn view_path(id: &str) -> String {
    format!("{VIEWS}/{}", encode(id))
}

/// The words for a column.
pub fn property_label(property: WorkProperty) -> String {
    t(match property {
        WorkProperty::State => "work.field.state",
        WorkProperty::Priority => "work.field.priority",
        WorkProperty::Labels => "work.field.labels",
        WorkProperty::ItemType => "work.field.itemType",
        WorkProperty::StartDate => "work.field.startDate",
        WorkProperty::DueDate => "work.field.dueDate",
        WorkProperty::Estimate => "work.field.estimate",
        WorkProperty::PullRequest => "work.field.pullRequest",
        WorkProperty::Agent => "work.field.agent",
    })
}

/// The pull request filter's choices: the option's value and its words.
const PULL_REQUEST_CHOICES: [(&str, &str); 3] = [
    ("any", "work.views.anyPullRequest"),
    ("with", "work.views.withPullRequest"),
    ("without", "work.views.withoutPullRequest"),
];

/// What a pull request choice keeps: items with one, without one, or all.
pub fn pull_request_choice(value: &str) -> Option<bool> {
    if value == PULL_REQUEST_CHOICES[1].0 {
        Some(true)
    } else if value == PULL_REQUEST_CHOICES[2].0 {
        Some(false)
    } else {
        None
    }
}

/// The words for a layout.
pub fn layout_label(layout: WorkLayout) -> String {
    t(match layout {
        WorkLayout::List => "work.views.list",
        WorkLayout::Board => "work.views.board",
    })
}

/// The words for a grouping.
pub fn group_by_label(group: WorkGroupBy) -> String {
    t(match group {
        WorkGroupBy::None => "work.views.groupNone",
        WorkGroupBy::State => "work.field.state",
        WorkGroupBy::Priority => "work.field.priority",
        WorkGroupBy::Label => "work.views.groupLabel",
    })
}

/// The words for an order.
pub fn order_label(order: WorkOrderBy) -> String {
    t(match order {
        WorkOrderBy::Updated => "work.views.orderUpdated",
        WorkOrderBy::Created => "work.views.orderCreated",
        WorkOrderBy::Priority => "work.views.orderPriority",
        WorkOrderBy::DueDate => "work.views.orderDueDate",
        WorkOrderBy::Number => "work.views.orderNumber",
    })
}

/// One group of the list: its heading and its items, in list order.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub key: String,
    pub heading: String,
    pub items: Vec<WorkItem>,
}

/// The items in groups, in the order the grouping has; groups with no
/// items are left out. Without a grouping there is one group with no
/// heading. An item with several labels shows under each of them.
pub fn group_items(items: &[WorkItem], by: WorkGroupBy) -> Vec<Group> {
    let keep = |groups: Vec<Group>| groups.into_iter().filter(|g| !g.items.is_empty()).collect();
    match by {
        WorkGroupBy::None => vec![Group {
            key: String::new(),
            heading: String::new(),
            items: items.to_vec(),
        }],
        WorkGroupBy::State => keep(
            WorkItemState::ALL
                .into_iter()
                .map(|state| Group {
                    key: state.as_str().to_owned(),
                    heading: state_label(state),
                    items: items.iter().filter(|i| i.state == state).cloned().collect(),
                })
                .collect(),
        ),
        WorkGroupBy::Priority => keep(
            WorkItemPriority::ALL
                .into_iter()
                .map(|priority| Group {
                    key: priority.as_str().to_owned(),
                    heading: priority_label(priority),
                    items: items
                        .iter()
                        .filter(|i| i.priority == priority)
                        .cloned()
                        .collect(),
                })
                .collect(),
        ),
        WorkGroupBy::Label => {
            let mut names: Vec<String> = Vec::new();
            for item in items {
                for label in &item.labels {
                    if !names.iter().any(|n| n.eq_ignore_ascii_case(label)) {
                        names.push(label.clone());
                    }
                }
            }
            names.sort_by_key(|n| n.to_lowercase());
            let mut groups: Vec<Group> = names
                .into_iter()
                .map(|name| Group {
                    key: format!("label:{}", name.to_lowercase()),
                    items: items
                        .iter()
                        .filter(|i| i.labels.iter().any(|l| l.eq_ignore_ascii_case(&name)))
                        .cloned()
                        .collect(),
                    heading: name,
                })
                .collect();
            groups.push(Group {
                key: "label:".into(),
                heading: t("work.views.noLabel"),
                items: items
                    .iter()
                    .filter(|i| i.labels.is_empty())
                    .cloned()
                    .collect(),
            });
            keep(groups)
        }
    }
}

/// Adds `value` to `list`, or takes it out when it is there.
pub fn toggled<T: PartialEq + Clone>(list: &[T], value: T) -> Vec<T> {
    if list.contains(&value) {
        list.iter().filter(|v| **v != value).cloned().collect()
    } else {
        let mut out = list.to_vec();
        out.push(value);
        out
    }
}

/// The filter and display controls above the list.
#[component]
pub fn WorkControls(
    filters: WorkItemFilters,
    display: WorkViewDisplay,
    onfilters: EventHandler<WorkItemFilters>,
    ondisplay: EventHandler<WorkViewDisplay>,
) -> Element {
    let host = use_host();
    let projects = use_resource(move || {
        let host = host.clone();
        async move { host.get::<Vec<Project>>("/api/repositories").await }
    });
    let repositories = match &*projects.read() {
        Some(Ok(all)) => all.clone(),
        _ => Vec::new(),
    };
    let customer_host = use_host();
    let customer_list = use_resource(move || {
        let host = customer_host.clone();
        async move { host.get::<Vec<Customer>>("/api/customers").await }
    });
    let customers = match &*customer_list.read() {
        Some(Ok(all)) => all.clone(),
        _ => Vec::new(),
    };
    let active = !filters.is_empty();
    let f = filters.clone();
    let date = move |set: fn(&mut WorkItemFilters, Option<String>)| {
        let f = f.clone();
        move |e: FormEvent| {
            let mut next = f.clone();
            set(&mut next, date_value(e.value()));
            onfilters.call(next);
        }
    };
    let words = filters.search.clone().unwrap_or_default();
    rsx! {
        div { class: "flex flex-col gap-3 rounded-md border p-3", "aria-label": t("work.views.controls"),
            div { class: "flex flex-wrap items-center gap-2",
                div { class: "inline-flex rounded-md border p-0.5", role: "group", "aria-label": t("work.views.layout"),
                    for layout in WorkLayout::ALL {
                        button {
                            key: "{layout.as_str()}",
                            r#type: "button",
                            class: if display.layout == layout { CHIP_ON } else { "rounded-full px-2 py-0.5 text-xs" },
                            "aria-pressed": if display.layout == layout { "true" } else { "false" },
                            "data-layout": layout.as_str(),
                            onclick: {
                                let display = display.clone();
                                move |_| ondisplay.call(WorkViewDisplay { layout, ..display.clone() })
                            },
                            {layout_label(layout)}
                        }
                    }
                }
                label { class: "min-w-48 flex-1",
                    span { class: "sr-only", {t("work.views.search")} }
                    input {
                        r#type: "search",
                        class: INPUT,
                        placeholder: t("work.views.search"),
                        value: "{words}",
                        onchange: {
                            let filters = filters.clone();
                            move |e: FormEvent| {
                                let text = e.value().trim().to_owned();
                                onfilters.call(WorkItemFilters {
                                    search: (!text.is_empty()).then_some(text),
                                    ..filters.clone()
                                })
                            }
                        },
                    }
                }
            }
            div { class: "flex flex-wrap items-center gap-1", "data-filter": "state",
                span { class: SMALL, {t("work.field.state")} }
                for state in WorkItemState::ALL {
                    button {
                        key: "{state.as_str()}",
                        r#type: "button",
                        class: if filters.states.contains(&state) { CHIP_ON } else { CHIP },
                        "aria-pressed": if filters.states.contains(&state) { "true" } else { "false" },
                        onclick: {
                            let filters = filters.clone();
                            move |_| onfilters.call(WorkItemFilters {
                                states: toggled(&filters.states, state),
                                ..filters.clone()
                            })
                        },
                        {state_label(state)}
                    }
                }
            }
            div { class: "flex flex-wrap items-center gap-1", "data-filter": "priority",
                span { class: SMALL, {t("work.field.priority")} }
                for priority in WorkItemPriority::ALL {
                    button {
                        key: "{priority.as_str()}",
                        r#type: "button",
                        class: if filters.priorities.contains(&priority) { CHIP_ON } else { CHIP },
                        "aria-pressed": if filters.priorities.contains(&priority) { "true" } else { "false" },
                        onclick: {
                            let filters = filters.clone();
                            move |_| onfilters.call(WorkItemFilters {
                                priorities: toggled(&filters.priorities, priority),
                                ..filters.clone()
                            })
                        },
                        {priority_label(priority)}
                    }
                }
            }
            div { class: "grid grid-cols-2 gap-2 md:grid-cols-3",
                label { class: LABEL,
                    {t("work.field.labels")}
                    input {
                        class: INPUT,
                        value: filters.labels.join(", "),
                        onchange: {
                            let filters = filters.clone();
                            move |e: FormEvent| onfilters.call(WorkItemFilters {
                                labels: split_labels(&e.value()),
                                ..filters.clone()
                            })
                        },
                    }
                }
                label { class: LABEL,
                    {t("work.field.itemType")}
                    input {
                        class: INPUT,
                        value: filters.item_types.join(", "),
                        onchange: {
                            let filters = filters.clone();
                            move |e: FormEvent| onfilters.call(WorkItemFilters {
                                item_types: split_labels(&e.value()),
                                ..filters.clone()
                            })
                        },
                    }
                }
                label { class: LABEL,
                    {t("work.field.project")}
                    select {
                        class: INPUT,
                        onchange: {
                            let filters = filters.clone();
                            move |e: FormEvent| {
                                let value = e.value();
                                onfilters.call(WorkItemFilters {
                                    project_ids: if value.is_empty() { Vec::new() } else { vec![value] },
                                    ..filters.clone()
                                })
                            }
                        },
                        option { value: "", selected: filters.project_ids.is_empty(), {t("work.views.anyRepository")} }
                        for project in repositories {
                            option {
                                key: "{project.id}",
                                value: "{project.id}",
                                selected: filters.project_ids.contains(&project.id),
                                {project.name.clone()}
                            }
                        }
                    }
                }
                if !customers.is_empty() || !filters.customer_ids.is_empty() {
                    label { class: LABEL,
                        {t("work.customers.customer")}
                        select {
                            class: INPUT,
                            "data-filter": "customer",
                            onchange: {
                                let filters = filters.clone();
                                move |e: FormEvent| {
                                    let value = e.value();
                                    onfilters.call(WorkItemFilters {
                                        customer_ids: if value.is_empty() { Vec::new() } else { vec![value] },
                                        ..filters.clone()
                                    })
                                }
                            },
                            option { value: "", selected: filters.customer_ids.is_empty(), {t("work.customers.anyCustomer")} }
                            for customer in customers {
                                option {
                                    key: "{customer.id}",
                                    value: "{customer.id}",
                                    selected: filters.customer_ids.contains(&customer.id),
                                    {customer.name.clone()}
                                }
                            }
                        }
                    }
                }
                label { class: LABEL,
                    {t("work.field.pullRequest")}
                    select {
                        class: INPUT,
                        "data-filter": "pull_request",
                        onchange: {
                            let filters = filters.clone();
                            move |e: FormEvent| onfilters.call(WorkItemFilters {
                                with_pull_request: pull_request_choice(&e.value()),
                                ..filters.clone()
                            })
                        },
                        for (value, words) in PULL_REQUEST_CHOICES {
                            option {
                                key: "{value}",
                                value,
                                selected: pull_request_choice(value) == filters.with_pull_request,
                                {t(words)}
                            }
                        }
                    }
                }
                label { class: LABEL,
                    {t("work.field.agent")}
                    input {
                        class: INPUT,
                        "data-filter": "agent",
                        value: filters.agents.join(", "),
                        onchange: {
                            let filters = filters.clone();
                            move |e: FormEvent| onfilters.call(WorkItemFilters {
                                agents: split_labels(&e.value()),
                                ..filters.clone()
                            })
                        },
                    }
                }
                label { class: LABEL,
                    {t("work.views.startFrom")}
                    input { r#type: "date", class: INPUT, value: filters.start_from.clone().unwrap_or_default(),
                        onchange: date(|f, v| f.start_from = v) }
                }
                label { class: LABEL,
                    {t("work.views.startTo")}
                    input { r#type: "date", class: INPUT, value: filters.start_to.clone().unwrap_or_default(),
                        onchange: date(|f, v| f.start_to = v) }
                }
                label { class: LABEL,
                    {t("work.views.dueFrom")}
                    input { r#type: "date", class: INPUT, value: filters.due_from.clone().unwrap_or_default(),
                        onchange: date(|f, v| f.due_from = v) }
                }
                label { class: LABEL,
                    {t("work.views.dueTo")}
                    input { r#type: "date", class: INPUT, value: filters.due_to.clone().unwrap_or_default(),
                        onchange: date(|f, v| f.due_to = v) }
                }
                label { class: LABEL,
                    {t("work.views.groupBy")}
                    select {
                        class: INPUT,
                        onchange: {
                            let display = display.clone();
                            move |e: FormEvent| {
                                if let Some(group_by) = WorkGroupBy::parse(&e.value()) {
                                    ondisplay.call(WorkViewDisplay { group_by, ..display.clone() });
                                }
                            }
                        },
                        for group in WorkGroupBy::ALL {
                            option { key: "{group.as_str()}", value: group.as_str(), selected: group == display.group_by,
                                {group_by_label(group)}
                            }
                        }
                    }
                }
                label { class: LABEL,
                    {t("work.views.orderBy")}
                    select {
                        class: INPUT,
                        onchange: {
                            let display = display.clone();
                            move |e: FormEvent| {
                                if let Some(order_by) = WorkOrderBy::parse(&e.value()) {
                                    ondisplay.call(WorkViewDisplay { order_by, ..display.clone() });
                                }
                            }
                        },
                        for order in WorkOrderBy::ALL {
                            option { key: "{order.as_str()}", value: order.as_str(), selected: order == display.order_by,
                                {order_label(order)}
                            }
                        }
                    }
                }
            }
            super::types::PropertyFilters { filters: filters.clone(), onfilters }
            div { class: "flex flex-wrap items-center gap-1", "data-display": "properties",
                span { class: SMALL, {t("work.views.columns")} }
                for property in WorkProperty::ALL {
                    button {
                        key: "{property.as_str()}",
                        r#type: "button",
                        class: if display.properties.contains(&property) { CHIP_ON } else { CHIP },
                        "aria-pressed": if display.properties.contains(&property) { "true" } else { "false" },
                        onclick: {
                            let display = display.clone();
                            move |_| {
                                // Keep the columns in their usual order.
                                let chosen = toggled(&display.properties, property);
                                let properties = WorkProperty::ALL
                                    .into_iter()
                                    .filter(|p| chosen.contains(p))
                                    .collect();
                                ondisplay.call(WorkViewDisplay { properties, ..display.clone() })
                            }
                        },
                        {property_label(property)}
                    }
                }
                if active {
                    button {
                        r#type: "button",
                        class: GHOST,
                        onclick: move |_| onfilters.call(WorkItemFilters::default()),
                        Icon { icon: IconType::X, class: "size-3.5" }
                        {t("work.views.clearFilters")}
                    }
                }
            }
        }
    }
}

/// Saves the filters and display as a new View, or into the open one.
#[component]
pub fn SaveView(
    open: Option<WorkView>,
    filters: WorkItemFilters,
    display: WorkViewDisplay,
    onsaved: EventHandler<WorkView>,
) -> Element {
    let host = use_host();
    let version = lists::use_lists();
    let mut name = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let save_new = {
        let host = host.clone();
        let filters = filters.clone();
        let display = display.clone();
        move |_| {
            let text = name().trim().to_owned();
            if text.is_empty() {
                return;
            }
            let host = host.clone();
            let body = CreateWorkViewRequest {
                name: text,
                filters: filters.clone(),
                display: display.clone(),
            };
            error.set(None);
            spawn(async move {
                match host.post::<_, WorkView>(VIEWS, &body).await {
                    Ok(made) => {
                        name.set(String::new());
                        version.bump();
                        onsaved.call(made);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    };
    let update = open.clone().map(|view| {
        let host = host.clone();
        let filters = filters.clone();
        let display = display.clone();
        move |_| {
            let host = host.clone();
            let path = view_path(&view.id);
            let body = UpdateWorkViewRequest {
                name: None,
                filters: Some(filters.clone()),
                display: Some(display.clone()),
            };
            error.set(None);
            spawn(async move {
                match host.patch::<_, WorkView>(&path, &body).await {
                    Ok(saved) => {
                        version.bump();
                        onsaved.call(saved);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    });
    rsx! {
        div { class: "flex flex-wrap items-center gap-2",
            if let (Some(view), Some(update)) = (open.clone(), update) {
                button {
                    r#type: "button",
                    class: PRIMARY,
                    onclick: update,
                    {tf("work.views.saveInto", &[("name", &view.name)])}
                }
            }
            input {
                class: "{INPUT} max-w-60",
                placeholder: t("work.views.newViewName"),
                "aria-label": t("work.views.newViewName"),
                value: "{name}",
                oninput: move |e| name.set(e.value()),
            }
            button {
                r#type: "button",
                class: OUTLINE,
                disabled: name().trim().is_empty(),
                onclick: save_new,
                {t("work.views.saveAsView")}
            }
            Failure { text: error() }
        }
    }
}

/// The saved Views, as the host lists them.
pub fn use_views() -> Resource<Option<Vec<WorkView>>> {
    let host = use_host();
    let version = lists::use_lists();
    use_resource(move || {
        let _ = version.read();
        let host = host.clone();
        async move { host.get::<Vec<WorkView>>(VIEWS).await.ok() }
    })
}

/// The Views page: each saved View, to open or remove.
#[component]
pub fn ViewsPage() -> Element {
    let host = use_host();
    let version = lists::use_lists();
    let views = use_views();
    let mut error = use_signal(|| None::<String>);
    let list = views.read().clone();
    rsx! {
        div { class: "flex flex-col gap-2",
            Failure { text: error() }
            match list {
                None => rsx! { p { class: NOTE, {t("work.views.reading")} } },
                Some(None) => rsx! { Failure { text: Some(t("work.views.readFailed")) } },
                Some(Some(all)) if all.is_empty() => rsx! { p { class: NOTE, {t("work.views.none")} } },
                Some(Some(all)) => rsx! {
                    ul { class: "flex flex-col gap-1",
                        for view in all {
                            li { key: "{view.id}", class: "flex items-center gap-2",
                                Link {
                                    to: Route::WorkView { id: view.id.clone() },
                                    class: "flex-1 truncate rounded-md px-2 py-1.5 hover:bg-muted",
                                    {view.name.clone()}
                                }
                                button {
                                    r#type: "button",
                                    class: DANGER,
                                    "aria-label": tf("work.views.remove", &[("name", &view.name)]),
                                    onclick: {
                                        let host = host.clone();
                                        let id = view.id.clone();
                                        move |_| {
                                            let host = host.clone();
                                            let id = id.clone();
                                            spawn(async move {
                                                match host.delete(&view_path(&id)).await {
                                                    Ok(()) => version.bump(),
                                                    Err(e) => error.set(Some(host_error(&e))),
                                                }
                                            });
                                        }
                                    },
                                    Icon { icon: IconType::Trash2, class: "size-4" }
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}

/// Reads the View `id` once.
pub fn use_view(id: Option<String>) -> Signal<Load<Option<WorkView>>> {
    let host = use_host();
    let mut found = use_signal(|| match id {
        Some(_) => Load::Reading,
        None => Load::Ready(None),
    });
    let _read = use_resource(use_reactive!(|id| {
        let host = host.clone();
        async move {
            if let Some(id) = id {
                found.set(match host.get::<WorkView>(&view_path(&id)).await {
                    Ok(view) => Load::Ready(Some(view)),
                    Err(e) => Load::Failed(host_error(&e)),
                });
            }
        }
    }));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(number: i64, state: WorkItemState, labels: &[&str]) -> WorkItem {
        WorkItem {
            id: format!("w{number}"),
            number,
            title: format!("item {number}"),
            description: String::new(),
            state,
            priority: WorkItemPriority::None,
            labels: labels.iter().map(|l| l.to_string()).collect(),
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
        }
    }

    fn numbers(group: &Group) -> Vec<i64> {
        group.items.iter().map(|i| i.number).collect()
    }

    #[test]
    fn items_group_by_state_priority_or_label_in_order() {
        let items = vec![
            item(1, WorkItemState::Done, &["ui"]),
            item(2, WorkItemState::Todo, &["api", "UI"]),
            item(3, WorkItemState::Todo, &[]),
        ];
        let none = group_items(&items, WorkGroupBy::None);
        assert_eq!(none.len(), 1);
        assert_eq!(numbers(&none[0]), vec![1, 2, 3]);

        let by_state = group_items(&items, WorkGroupBy::State);
        assert_eq!(
            by_state.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(),
            vec!["todo", "done"]
        );
        assert_eq!(numbers(&by_state[0]), vec![2, 3]);

        let by_priority = group_items(&items, WorkGroupBy::Priority);
        assert_eq!(by_priority.len(), 1);
        assert_eq!(by_priority[0].key, "none");

        let by_label = group_items(&items, WorkGroupBy::Label);
        assert_eq!(
            by_label
                .iter()
                .map(|g| g.heading.as_str())
                .collect::<Vec<_>>(),
            vec!["api", "ui", "No label"]
        );
        assert_eq!(numbers(&by_label[1]), vec![1, 2]);
        assert_eq!(numbers(&by_label[2]), vec![3]);
    }

    #[test]
    fn a_toggle_adds_and_removes() {
        assert_eq!(toggled(&[1, 2], 3), vec![1, 2, 3]);
        assert_eq!(toggled(&[1, 2], 1), vec![2]);
    }
}
