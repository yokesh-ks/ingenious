//! The rail's Work section: every work item in a list, a box to create one,
//! and a panel to change an item's fields and read what changed (#483).

pub mod automations;
pub mod bin;
pub mod board;
pub mod customers;
pub mod dashboards;
pub mod milestones;
pub mod plans;
pub mod relations;
pub mod sessions;
pub mod sidebar;
pub mod timesheet;
pub mod types;
pub mod views;
pub mod wiki;
pub mod workflow;
pub mod worklogs;
pub mod workspace;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    CreateWorkItemRequest, UpdateWorkItemRequest, WorkItem, WorkItemActivity, WorkItemFilters,
    WorkItemPriority, WorkItemPullRequest, WorkItemQuery, WorkItemSession, WorkItemState,
    WorkLayout, WorkProperty, WorkView, WorkViewDisplay,
};

use crate::host::use_host;
use crate::i18n::{date_time, t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY};
use crate::shell::encode;

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const LABEL: &str = "flex flex-col gap-1 text-sm";
const CHIP: &str = "rounded-full border px-2 py-0.5 text-xs";

/// The words for a state.
pub fn state_label(state: WorkItemState) -> String {
    t(match state {
        WorkItemState::Backlog => "work.state.backlog",
        WorkItemState::Todo => "work.state.todo",
        WorkItemState::InProgress => "work.state.inProgress",
        WorkItemState::Done => "work.state.done",
        WorkItemState::Cancelled => "work.state.cancelled",
    })
}

/// The words for a priority.
pub fn priority_label(priority: WorkItemPriority) -> String {
    t(match priority {
        WorkItemPriority::Urgent => "work.priority.urgent",
        WorkItemPriority::High => "work.priority.high",
        WorkItemPriority::Medium => "work.priority.medium",
        WorkItemPriority::Low => "work.priority.low",
        WorkItemPriority::None => "work.priority.none",
    })
}

/// The words for a field the activity names.
fn field_label(field: &str) -> String {
    match field {
        "title" => t("work.field.title"),
        "description" => t("work.field.description"),
        "state" => t("work.field.state"),
        "priority" => t("work.field.priority"),
        "labels" => t("work.field.labels"),
        "start_date" => t("work.field.startDate"),
        "due_date" => t("work.field.dueDate"),
        "estimate" => t("work.field.estimate"),
        "item_type" => t("work.field.itemType"),
        "project_id" => t("work.field.project"),
        "workflow_state" => t("work.field.workflowState"),
        "pull_request" => t("work.field.pullRequest"),
        "agent" => t("work.field.agent"),
        "parent" => t("work.field.parent"),
        other => match other.strip_prefix("relation:") {
            Some(kind) => protocol::types::WorkRelationKind::parse(kind)
                .map(relations::relation_label)
                .unwrap_or_else(|| kind.to_owned()),
            None => other.strip_prefix("property:").unwrap_or(other).to_owned(),
        },
    }
}

/// A value the activity recorded, in words.
fn shown_value(field: &str, value: &Option<String>) -> String {
    let Some(value) = value.as_deref().filter(|v| !v.is_empty()) else {
        return t("work.activity.none");
    };
    match field {
        "state" => WorkItemState::parse(value).map_or_else(|| value.to_owned(), state_label),
        "priority" => {
            WorkItemPriority::parse(value).map_or_else(|| value.to_owned(), priority_label)
        }
        _ => value.to_owned(),
    }
}

/// One line of an item's activity.
pub fn activity_line(entry: &WorkItemActivity) -> String {
    match entry.field.as_str() {
        "created" => return t("work.activity.created"),
        "archived" => return t("work.activity.archived"),
        "trashed" => return t("work.activity.trashed"),
        "restored" => return t("work.activity.restored"),
        _ => {}
    }
    tf(
        "work.activity.changed",
        &[
            ("field", &field_label(&entry.field)),
            ("from", &shown_value(&entry.field, &entry.from)),
            ("to", &shown_value(&entry.field, &entry.to)),
        ],
    )
}

/// The labels typed as one line, split at commas.
pub fn split_labels(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A date box's value: an empty box clears the date.
pub(crate) fn date_value(text: String) -> Option<String> {
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// An estimate as typed: empty clears it, anything else must be a number.
/// `None` means the text is not a number.
pub fn estimate_value(text: &str) -> Option<Option<f64>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(None);
    }
    text.parse::<f64>().ok().map(Some)
}

fn item_path(id: &str) -> String {
    format!("/api/work-items/{}", encode(id))
}

/// A saved View: read it, then show the list as it was saved.
#[component]
pub fn WorkViewPage(id: String) -> Element {
    let found = views::use_view(Some(id.clone()));
    match found() {
        Load::Reading => rsx! { p { class: "px-4 py-6 {NOTE}", {t("work.views.reading")} } },
        Load::Failed(why) => rsx! { div { class: "px-4 py-6", Failure { text: Some(why) } } },
        Load::Ready(view) => rsx! { WorkPage { key: "{id}", view } },
    }
}

#[component]
pub fn WorkPage(#[props(default)] view: Option<WorkView>) -> Element {
    let host = use_host();
    let mut items = use_signal(|| Load::<Vec<WorkItem>>::Reading);
    let mut open_view = use_signal(|| view.clone());
    let mut filters = use_signal(|| view.as_ref().map(|v| v.filters.clone()).unwrap_or_default());
    let mut display = use_signal(|| view.as_ref().map(|v| v.display.clone()).unwrap_or_default());
    let mut selected = use_signal(|| None::<String>);
    let mut title = use_signal(String::new);
    let mut creating = use_signal(|| false);
    let mut create_error = use_signal(|| None::<String>);

    let read_host = host.clone();
    let _read = use_resource(move || {
        let host = read_host.clone();
        let query = WorkItemQuery {
            filters: filters(),
            order_by: display().order_by,
        };
        async move {
            items.set(
                match host
                    .post::<_, Vec<WorkItem>>("/api/work-items/query", &query)
                    .await
                {
                    Ok(found) => Load::Ready(found),
                    Err(e) => Load::Failed(host_error(&e)),
                },
            );
        }
    });

    // The board's cards show each item's sessions and its pull request's
    // checks (#489).
    let mut linked = use_signal(Vec::<WorkItemSession>::new);
    let mut pull_requests =
        use_signal(std::collections::HashMap::<String, WorkItemPullRequest>::new);
    let with_pull_request = use_memo(move || match &*items.read() {
        Load::Ready(all) => all
            .iter()
            .filter(|i| i.pull_request.is_some())
            .map(|i| i.id.clone())
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    });
    let board_host = host.clone();
    let _board = use_resource(move || {
        let host = board_host.clone();
        let board = display().layout == WorkLayout::Board;
        let mut ids = with_pull_request();
        async move {
            if !board {
                return;
            }
            let found = host
                .get::<Vec<WorkItemSession>>("/api/work-item-sessions")
                .await
                .unwrap_or_default();
            for session in &found {
                if !ids.contains(&session.work_item_id) {
                    ids.push(session.work_item_id.clone());
                }
            }
            linked.set(found);
            let mut found = std::collections::HashMap::new();
            for id in ids {
                let path = format!("{}/pull-request", item_path(&id));
                if let Ok(Some(pr)) = host.get::<Option<WorkItemPullRequest>>(&path).await {
                    found.insert(id, pr);
                }
            }
            pull_requests.set(found);
        }
    });

    let create_host = host.clone();
    let mut create = move || {
        let text = title().trim().to_owned();
        if text.is_empty() || creating() {
            return;
        }
        let host = create_host.clone();
        creating.set(true);
        create_error.set(None);
        spawn(async move {
            let body = CreateWorkItemRequest {
                title: text,
                ..Default::default()
            };
            match host.post::<_, WorkItem>("/api/work-items", &body).await {
                Ok(made) => {
                    let id = made.id.clone();
                    if let Load::Ready(all) = &mut *items.write() {
                        all.insert(0, made);
                    }
                    title.set(String::new());
                    selected.set(Some(id));
                }
                Err(e) => create_error.set(Some(host_error(&e))),
            }
            creating.set(false);
        });
    };
    let mut create_on_key = create.clone();

    let move_host = host.clone();
    let move_item = move |(id, state): (String, WorkItemState)| {
        let host = move_host.clone();
        create_error.set(None);
        spawn(async move {
            let patch = UpdateWorkItemRequest {
                state: Some(state),
                ..Default::default()
            };
            match host.patch::<_, WorkItem>(&item_path(&id), &patch).await {
                Ok(saved) => {
                    if let Load::Ready(all) = &mut *items.write()
                        && let Some(slot) = all.iter_mut().find(|i| i.id == saved.id)
                    {
                        *slot = saved;
                    }
                }
                Err(e) => create_error.set(Some(host_error(&e))),
            }
        });
    };

    let open = match (&*items.read(), selected()) {
        (Load::Ready(all), Some(id)) => all.iter().find(|i| i.id == id).cloned(),
        _ => None,
    };

    rsx! {
        div { class: "flex h-full min-h-0 w-full",
            main { class: "mx-auto flex w-full max-w-5xl min-w-0 flex-1 flex-col gap-4 overflow-y-auto px-4 py-6",
                h2 { class: "text-xl font-semibold",
                    {open_view().map(|v| v.name).unwrap_or_else(|| t("work.page.title"))}
                }
                views::WorkControls {
                    filters: filters(),
                    display: display(),
                    onfilters: move |next: WorkItemFilters| filters.set(next),
                    ondisplay: move |next: WorkViewDisplay| display.set(next),
                }
                views::SaveView {
                    open: open_view(),
                    filters: filters(),
                    display: display(),
                    onsaved: move |saved: WorkView| open_view.set(Some(saved)),
                }
                form {
                    class: "flex gap-2",
                    onsubmit: move |e| {
                        e.prevent_default();
                        create();
                    },
                    label { class: "flex-1",
                        span { class: "sr-only", {t("work.page.newPlaceholder")} }
                        input {
                            class: INPUT,
                            placeholder: t("work.page.newPlaceholder"),
                            value: "{title}",
                            oninput: move |e| title.set(e.value()),
                            onkeydown: move |e| {
                                if e.key() == Key::Enter {
                                    e.prevent_default();
                                    create_on_key();
                                }
                            },
                        }
                    }
                    button {
                        r#type: "submit",
                        class: PRIMARY,
                        disabled: creating() || title().trim().is_empty(),
                        Icon { icon: IconType::Plus, class: "size-4" }
                        {t("work.page.create")}
                    }
                }
                Failure { text: create_error() }
                if display().layout == WorkLayout::Board {
                    board::WorkBoard {
                        items: items(),
                        sessions: linked(),
                        pull_requests: pull_requests(),
                        selected: selected(),
                        onselect: move |id: String| selected.set(Some(id)),
                        onmove: move_item,
                    }
                } else {
                    WorkList {
                        items: items(),
                        display: display(),
                        selected: selected(),
                        onselect: move |id: String| selected.set(Some(id)),
                    }
                }
            }
            if let Some(item) = open {
                WorkItemPanel {
                    key: "{item.id}",
                    item,
                    onsaved: move |saved: WorkItem| {
                        if let Load::Ready(all) = &mut *items.write()
                            && let Some(slot) = all.iter_mut().find(|i| i.id == saved.id)
                        {
                            *slot = saved;
                        }
                    },
                    ondeleted: move |id: String| {
                        if let Load::Ready(all) = &mut *items.write() {
                            all.retain(|i| i.id != id);
                        }
                        selected.set(None);
                    },
                    onclose: move |_| selected.set(None),
                }
            }
        }
    }
}

/// The repository an item belongs to, or none.
#[component]
fn RepositoryPicker(current: Option<String>, onpick: EventHandler<Option<String>>) -> Element {
    let host = use_host();
    let projects = use_resource(move || {
        let host = host.clone();
        async move {
            host.get::<Vec<protocol::types::Project>>("/api/repositories")
                .await
        }
    });
    let found = match &*projects.read() {
        Some(Ok(all)) => all.clone(),
        _ => Vec::new(),
    };
    rsx! {
        select {
            class: INPUT,
            onchange: move |e| {
                let value = e.value();
                onpick.call((!value.is_empty()).then_some(value));
            },
            option { value: "", selected: current.is_none(), {t("work.panel.noRepository")} }
            for project in found {
                option {
                    key: "{project.id}",
                    value: "{project.id}",
                    selected: current.as_deref() == Some(project.id.as_str()),
                    {project.name.clone()}
                }
            }
        }
    }
}

/// The list of items as it loaded, with the open one marked.
#[component]
pub fn WorkList(
    items: Load<Vec<WorkItem>>,
    #[props(default)] display: WorkViewDisplay,
    selected: Option<String>,
    onselect: EventHandler<String>,
) -> Element {
    let columns = display.properties.clone();
    let span = (columns.len() + 2).to_string();
    match items {
        Load::Reading => rsx! { p { class: NOTE, {t("work.page.reading")} } },
        Load::Failed(why) => rsx! { Failure { text: Some(why) } },
        Load::Ready(all) if all.is_empty() => rsx! { p { class: NOTE, {t("work.page.empty")} } },
        Load::Ready(all) => rsx! {
            table { class: "w-full text-left text-sm",
                thead { class: SMALL,
                    tr {
                        th { class: "w-16 py-1 font-normal", {t("work.column.number")} }
                        th { class: "py-1 font-normal", {t("work.field.title")} }
                        for property in columns.iter().copied() {
                            th { key: "{property.as_str()}", class: "py-1 font-normal", {views::property_label(property)} }
                        }
                    }
                }
                for group in views::group_items(&all, display.group_by) {
                    tbody { key: "{group.key}", "data-group": "{group.key}",
                        if !group.heading.is_empty() {
                            tr {
                                th {
                                    colspan: "{span}",
                                    class: "pt-4 pb-1 text-xs font-semibold uppercase text-muted-foreground",
                                    {group.heading.clone()}
                                    span { class: "ml-2 font-normal", {group.items.len().to_string()} }
                                }
                            }
                        }
                        for item in group.items {
                            WorkRow {
                                key: "{group.key}-{item.id}",
                                open: selected.as_deref() == Some(item.id.as_str()),
                                columns: columns.clone(),
                                item,
                                onselect,
                            }
                        }
                    }
                }
            }
        },
    }
}

#[component]
fn WorkRow(
    item: WorkItem,
    open: bool,
    columns: Vec<WorkProperty>,
    onselect: EventHandler<String>,
) -> Element {
    let id = item.id.clone();
    rsx! {
        tr {
            class: "cursor-pointer border-t hover:bg-muted/50 aria-selected:bg-muted",
            "aria-selected": open,
            onclick: move |_| onselect.call(id.clone()),
            td { class: "py-2 {SMALL}", {tf("work.item.number", &[("number", &item.number.to_string())])} }
            td { class: "py-2 font-medium", "{item.title}" }
            for property in columns.iter().copied() {
                td { key: "{property.as_str()}", class: "py-2", {cell(&item, property)} }
            }
        }
    }
}

/// What one column shows for an item.
fn cell(item: &WorkItem, property: WorkProperty) -> Element {
    match property {
        WorkProperty::State => rsx! { {state_label(item.state)} },
        WorkProperty::Priority => rsx! { {priority_label(item.priority)} },
        WorkProperty::Labels => rsx! {
            div { class: "flex flex-wrap gap-1",
                for label in item.labels.iter() {
                    span { key: "{label}", class: CHIP, "{label}" }
                }
            }
        },
        WorkProperty::ItemType => rsx! { span { class: SMALL, "{item.item_type}" } },
        WorkProperty::StartDate => {
            rsx! { span { class: SMALL, {item.start_date.clone().unwrap_or_default()} } }
        }
        WorkProperty::DueDate => {
            rsx! { span { class: SMALL, {item.due_date.clone().unwrap_or_default()} } }
        }
        WorkProperty::Estimate => rsx! {
            span { class: SMALL, {item.estimate.map(|e| e.to_string()).unwrap_or_default()} }
        },
        WorkProperty::PullRequest => {
            rsx! { PullRequestLink { pull_request: item.pull_request.clone() } }
        }
        WorkProperty::Agent => {
            rsx! { span { class: SMALL, {item.agent.clone().unwrap_or_default()} } }
        }
    }
}

/// A linked pull request: a link when it is a web address, else its text.
#[component]
pub fn PullRequestLink(pull_request: Option<String>) -> Element {
    match pull_request {
        None => rsx! {},
        Some(link) if link.starts_with("https://") => rsx! {
            a {
                class: "text-xs text-primary underline-offset-2 hover:underline",
                href: "{link}",
                target: "_blank",
                rel: "noopener noreferrer",
                onclick: |e| e.stop_propagation(),
                {pull_request_name(&link)}
            }
        },
        Some(text) => rsx! { span { class: SMALL, "{text}" } },
    }
}

/// A short name for a pull request link: `#7` for a GitHub pull request,
/// else the link itself.
pub fn pull_request_name(link: &str) -> String {
    let path = link.trim_end_matches('/');
    match path.rsplit_once("/pull/") {
        Some((_, number)) if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) => {
            tf("work.item.number", &[("number", number)])
        }
        _ => link.to_owned(),
    }
}

/// The panel that changes one item. Each field saves when it is changed.
#[component]
pub fn WorkItemPanel(
    item: WorkItem,
    onsaved: EventHandler<WorkItem>,
    ondeleted: EventHandler<String>,
    onclose: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut error = use_signal(|| None::<String>);
    let mut confirming = use_signal(|| false);
    let mut activity = use_signal(|| Load::<Vec<WorkItemActivity>>::Reading);
    let id = item.id.clone();
    let stamp = item.updated_at;

    let read_host = host.clone();
    let read_id = id.clone();
    let _activity = use_resource(use_reactive!(|stamp| {
        let host = read_host.clone();
        let path = format!("{}/activity", item_path(&read_id));
        let _ = stamp;
        async move {
            activity.set(match host.get::<Vec<WorkItemActivity>>(&path).await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    }));

    let save_host = host.clone();
    let save_id = id.clone();
    let save = move |patch: UpdateWorkItemRequest| {
        let host = save_host.clone();
        let path = item_path(&save_id);
        error.set(None);
        spawn(async move {
            match host.patch::<_, WorkItem>(&path, &patch).await {
                Ok(saved) => onsaved.call(saved),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let remove_host = host.clone();
    let remove_id = id.clone();
    let remove = move |_| {
        let host = remove_host.clone();
        let id = remove_id.clone();
        confirming.set(false);
        spawn(async move {
            match host.delete(&item_path(&id)).await {
                Ok(()) => ondeleted.call(id),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    // Archiving takes the item off the list, as deleting does.
    let archive_host = host.clone();
    let archive_id = item.id.clone();
    let archive = move |_| {
        let host = archive_host.clone();
        let id = archive_id.clone();
        spawn(async move {
            match host
                .post_empty(&format!("{}/archive", item_path(&id)))
                .await
            {
                Ok(()) => ondeleted.call(id),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let (mut s9, mut s10, mut s11, mut s12) =
        (save.clone(), save.clone(), save.clone(), save.clone());
    let mut s13 = save.clone();
    let (mut s1, mut s2, mut s3, mut s4, mut s5, mut s6, mut s7, mut s8) = (
        save.clone(),
        save.clone(),
        save.clone(),
        save.clone(),
        save.clone(),
        save.clone(),
        save.clone(),
        save.clone(),
    );
    let labels = item.labels.join(", ");
    let estimate = item.estimate.map(|e| e.to_string()).unwrap_or_default();
    let number = item.number.to_string();

    rsx! {
        aside {
            class: "flex w-96 shrink-0 flex-col gap-3 overflow-y-auto border-l px-4 py-6",
            "aria-label": t("work.panel.label"),
            div { class: "flex items-center justify-between",
                span { class: SMALL, {tf("work.item.number", &[("number", &number)])} }
                button {
                    class: GHOST,
                    "aria-label": t("work.panel.close"),
                    onclick: move |_| onclose.call(()),
                    Icon { icon: IconType::X, class: "size-4" }
                }
            }
            label { class: LABEL,
                {t("work.field.title")}
                input {
                    class: INPUT,
                    value: "{item.title}",
                    onchange: move |e| s1(UpdateWorkItemRequest { title: Some(e.value()), ..Default::default() }),
                }
            }
            label { class: LABEL,
                {t("work.field.description")}
                textarea {
                    class: "min-h-24 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring",
                    value: "{item.description}",
                    onchange: move |e| s2(UpdateWorkItemRequest { description: Some(e.value()), ..Default::default() }),
                }
            }
            div { class: "grid grid-cols-2 gap-3",
                label { class: LABEL,
                    {t("work.field.project")}
                    RepositoryPicker {
                        current: item.project_id.clone(),
                        onpick: move |project: Option<String>| {
                            s9(UpdateWorkItemRequest { project_id: Some(project), ..Default::default() })
                        },
                    }
                }
                label { class: LABEL,
                    {t("work.field.state")}
                    if let Some(project) = item.project_id.clone() {
                        workflow::RepositoryStates {
                            key: "{project}",
                            project,
                            current: item.state_id.clone(),
                            onpick: move |id: String| {
                                s10(UpdateWorkItemRequest { state_id: Some(id), ..Default::default() })
                            },
                        }
                    } else {
                        select {
                            class: INPUT,
                            onchange: move |e| {
                                if let Some(state) = WorkItemState::parse(&e.value()) {
                                    s3(UpdateWorkItemRequest { state: Some(state), ..Default::default() });
                                }
                            },
                            for state in WorkItemState::ALL {
                                option {
                                    key: "{state.as_str()}",
                                    value: state.as_str(),
                                    selected: state == item.state,
                                    {state_label(state)}
                                }
                            }
                        }
                    }
                }
                label { class: LABEL,
                    {t("work.field.priority")}
                    select {
                        class: INPUT,
                        onchange: move |e| {
                            if let Some(priority) = WorkItemPriority::parse(&e.value()) {
                                s4(UpdateWorkItemRequest { priority: Some(priority), ..Default::default() });
                            }
                        },
                        for priority in WorkItemPriority::ALL {
                            option {
                                key: "{priority.as_str()}",
                                value: priority.as_str(),
                                selected: priority == item.priority,
                                {priority_label(priority)}
                            }
                        }
                    }
                }
                label { class: LABEL,
                    {t("work.field.startDate")}
                    input {
                        class: INPUT,
                        r#type: "date",
                        value: item.start_date.clone().unwrap_or_default(),
                        onchange: move |e| s5(UpdateWorkItemRequest { start_date: Some(date_value(e.value())), ..Default::default() }),
                    }
                }
                label { class: LABEL,
                    {t("work.field.dueDate")}
                    input {
                        class: INPUT,
                        r#type: "date",
                        value: item.due_date.clone().unwrap_or_default(),
                        onchange: move |e| s6(UpdateWorkItemRequest { due_date: Some(date_value(e.value())), ..Default::default() }),
                    }
                }
                label { class: LABEL,
                    {t("work.field.estimate")}
                    input {
                        class: INPUT,
                        inputmode: "decimal",
                        value: "{estimate}",
                        onchange: move |e| match estimate_value(&e.value()) {
                            Some(value) => s7(UpdateWorkItemRequest { estimate: Some(value), ..Default::default() }),
                            None => error.set(Some(t("work.panel.estimateInvalid"))),
                        },
                    }
                }
            }
            label { class: LABEL,
                {t("work.field.labels")}
                input {
                    class: INPUT,
                    value: "{labels}",
                    onchange: move |e| s8(UpdateWorkItemRequest { labels: Some(split_labels(&e.value())), ..Default::default() }),
                }
                span { class: SMALL, {t("work.panel.labelsHint")} }
            }
            types::ItemProperties {
                key: "{item.id}",
                item: item.clone(),
                onsave: move |patch: UpdateWorkItemRequest| s13(patch),
            }
            relations::ItemRelations {
                key: "{item.id}",
                item: item.clone(),
                onsaved: move |saved: WorkItem| onsaved.call(saved),
            }
            customers::ItemCustomers {
                key: "{item.id}",
                item: item.clone(),
                onsaved: move |saved: WorkItem| onsaved.call(saved),
            }
            worklogs::ItemWorklogs { key: "{item.id}", item_id: item.id.clone() }
            div { class: "grid grid-cols-2 gap-3",
                label { class: LABEL,
                    {t("work.field.pullRequest")}
                    input {
                        class: INPUT,
                        placeholder: t("work.panel.pullRequestHint"),
                        value: item.pull_request.clone().unwrap_or_default(),
                        onchange: move |e| s11(UpdateWorkItemRequest {
                            pull_request: Some(Some(e.value())),
                            ..Default::default()
                        }),
                    }
                }
                label { class: LABEL,
                    {t("work.field.agent")}
                    input {
                        class: INPUT,
                        value: item.agent.clone().unwrap_or_default(),
                        onchange: move |e| s12(UpdateWorkItemRequest {
                            agent: Some(Some(e.value())),
                            ..Default::default()
                        }),
                    }
                }
            }
            Failure { text: error() }
            if confirming() {
                div { class: "flex flex-col gap-2 rounded-md border p-3",
                    p { class: "text-sm", {tf("work.panel.confirmDelete", &[("number", &number)])} }
                    div { class: "flex gap-2",
                        button { class: DANGER, onclick: remove, {t("work.panel.delete")} }
                        button { class: OUTLINE, onclick: move |_| confirming.set(false), {t("work.panel.cancel")} }
                    }
                }
            } else {
                div { class: "flex gap-2",
                    button { class: OUTLINE, onclick: archive, {t("work.panel.archive")} }
                    button {
                        class: OUTLINE,
                        onclick: move |_| confirming.set(true),
                        Icon { icon: IconType::Trash2, class: "size-4" }
                        {t("work.panel.delete")}
                    }
                }
            }
            sessions::WorkItemSessions { item: item.clone() }
            h3 { class: "pt-2 text-sm font-medium", {t("work.panel.activity")} }
            ActivityList { activity: activity() }
        }
    }
}

/// What changed in an item, oldest first.
#[component]
pub fn ActivityList(activity: Load<Vec<WorkItemActivity>>) -> Element {
    match activity {
        Load::Reading => rsx! { p { class: SMALL, {t("work.panel.activityReading")} } },
        Load::Failed(why) => rsx! { Failure { text: Some(why) } },
        Load::Ready(all) => rsx! {
            ol { class: "flex flex-col gap-1.5",
                for entry in all {
                    li { key: "{entry.id}", class: "flex flex-col",
                        span { class: "text-sm", {activity_line(&entry)} }
                        span { class: SMALL, {date_time(entry.at)} }
                    }
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(number: i64, title: &str) -> WorkItem {
        WorkItem {
            id: format!("w{number}"),
            number,
            title: title.into(),
            description: String::new(),
            state: WorkItemState::InProgress,
            priority: WorkItemPriority::High,
            labels: vec!["api".into()],
            start_date: None,
            due_date: Some("2027-01-05".into()),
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

    fn render_list(items: Load<Vec<WorkItem>>) -> String {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            items: Load<Vec<WorkItem>>,
        }
        fn app(p: P) -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! { WorkList { items: p.items, selected: None, onselect: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(app, P { items });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_list_shows_each_item_with_its_state_priority_labels_and_due_date() {
        let html = render_list(Load::Ready(vec![item(7, "Ship the board")]));
        for text in [
            "#7",
            "Ship the board",
            "In progress",
            "High",
            "api",
            "2027-01-05",
        ] {
            assert!(html.contains(text), "{text} missing from {html}");
        }
        let empty = render_list(Load::Ready(vec![]));
        assert!(empty.contains("No work items yet"), "{empty}");
    }

    #[test]
    fn the_list_groups_items_and_shows_the_chosen_columns() {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            items: Vec<WorkItem>,
        }
        fn app(p: P) -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            let display = WorkViewDisplay {
                group_by: protocol::types::WorkGroupBy::State,
                properties: vec![WorkProperty::ItemType, WorkProperty::Estimate],
                ..Default::default()
            };
            rsx! { WorkList { items: Load::Ready(p.items), display, selected: None, onselect: |_| {} } }
        }
        let mut done = item(8, "Write the notes");
        done.state = WorkItemState::Done;
        done.estimate = Some(3.0);
        let mut dom = VirtualDom::new_with_props(
            app,
            P {
                items: vec![item(7, "Ship the board"), done],
            },
        );
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for text in [
            "data-group=\"in_progress\"",
            "data-group=\"done\"",
            "Type",
            "Estimate",
            ">3<",
        ] {
            assert!(html.contains(text), "{text} missing from {html}");
        }
        assert!(!html.contains("Due date"), "{html}");
        assert!(
            html.find("Ship the board") < html.find("Write the notes"),
            "{html}"
        );
    }

    #[test]
    fn activity_lines_name_the_field_and_both_values_in_words() {
        let entry = |field: &str, from: Option<&str>, to: Option<&str>| WorkItemActivity {
            id: 1,
            work_item_id: "w1".into(),
            field: field.into(),
            from: from.map(str::to_owned),
            to: to.map(str::to_owned),
            at: 0,
        };
        assert_eq!(activity_line(&entry("created", None, Some("x"))), "Created");
        assert_eq!(
            activity_line(&entry("state", Some("todo"), Some("in_progress"))),
            "State: To do → In progress"
        );
        assert_eq!(
            activity_line(&entry("due_date", None, Some("2027-01-05"))),
            "Due date: none → 2027-01-05"
        );
    }

    #[test]
    fn typed_labels_and_estimates_are_read_as_the_host_expects() {
        assert_eq!(split_labels(" api, ,ui "), vec!["api", "ui"]);
        assert_eq!(estimate_value(""), Some(None));
        assert_eq!(estimate_value("2.5"), Some(Some(2.5)));
        assert_eq!(estimate_value("two"), None);
    }
}
