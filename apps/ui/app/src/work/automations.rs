//! The Automations page (#494): rules that change a work item, or archive
//! its sessions, when it is made or changes; the runs they made; and
//! templates that start new items with fields filled in.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    AutomationAction, AutomationCondition, AutomationField, AutomationTrigger,
    SaveWorkAutomationRequest, SaveWorkTemplateRequest, UseWorkTemplateRequest, WorkAutomation,
    WorkAutomationRun, WorkItem, WorkItemPriority, WorkItemState, WorkTemplate,
};

use crate::host::use_host;
use crate::i18n::{relative, t, tf, tn};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY};
use crate::shell::encode;

use super::{priority_label, split_labels, state_label};

// i18n: not translatable (host paths)
const RULES_PATH: &str = "/api/work-automations";
const RUNS_PATH: &str = "/api/work-automations/runs?limit=50";
const TEMPLATES_PATH: &str = "/api/work-templates";

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const LABEL: &str = "flex flex-col gap-1 text-sm";
const CARD: &str = "flex flex-col gap-3 rounded-md border p-4";

pub const TRIGGERS: [AutomationTrigger; 3] = [
    AutomationTrigger::ItemCreated,
    AutomationTrigger::ItemUpdated,
    AutomationTrigger::StateChanged,
];

pub const FIELDS: [AutomationField; 5] = [
    AutomationField::State,
    AutomationField::Priority,
    AutomationField::ItemType,
    AutomationField::Label,
    AutomationField::Project,
];

/// The kinds of action, by the name the host knows them by.
// i18n: not translatable (wire names)
pub const ACTION_KINDS: [&str; 4] = ["set_state", "set_priority", "add_label", "archive_sessions"];

/// A trigger's wire name.
pub fn trigger_key(trigger: AutomationTrigger) -> &'static str {
    // i18n: not translatable (wire names)
    match trigger {
        AutomationTrigger::ItemCreated => "item_created",
        AutomationTrigger::ItemUpdated => "item_updated",
        AutomationTrigger::StateChanged => "state_changed",
    }
}

/// The trigger with this wire name.
pub fn trigger_from(key: &str) -> Option<AutomationTrigger> {
    TRIGGERS.into_iter().find(|t| trigger_key(*t) == key)
}

/// The words for a trigger.
pub fn trigger_label(trigger: AutomationTrigger) -> String {
    t(match trigger {
        AutomationTrigger::ItemCreated => "work.automations.trigger.itemCreated",
        AutomationTrigger::ItemUpdated => "work.automations.trigger.itemUpdated",
        AutomationTrigger::StateChanged => "work.automations.trigger.stateChanged",
    })
}

/// A field's wire name.
pub fn field_key(field: AutomationField) -> &'static str {
    // i18n: not translatable (wire names)
    match field {
        AutomationField::State => "state",
        AutomationField::Priority => "priority",
        AutomationField::ItemType => "item_type",
        AutomationField::Label => "label",
        AutomationField::Project => "project",
    }
}

/// The field with this wire name.
pub fn field_from(key: &str) -> Option<AutomationField> {
    FIELDS.into_iter().find(|f| field_key(*f) == key)
}

/// The words for a field.
pub fn field_label(field: AutomationField) -> String {
    t(match field {
        AutomationField::State => "work.automations.field.state",
        AutomationField::Priority => "work.automations.field.priority",
        AutomationField::ItemType => "work.automations.field.itemType",
        AutomationField::Label => "work.automations.field.label",
        AutomationField::Project => "work.automations.field.project",
    })
}

/// The words for a kind of action.
pub fn action_kind_label(kind: &str) -> String {
    t(match kind {
        "set_state" => "work.automations.action.setState",
        "set_priority" => "work.automations.action.setPriority",
        "add_label" => "work.automations.action.addLabel",
        _ => "work.automations.action.archiveSessions",
    })
}

/// An action's kind and the value it carries, as the form holds them.
pub fn action_parts(action: &AutomationAction) -> (String, String) {
    match action {
        AutomationAction::SetState { state } => ("set_state".into(), state.as_str().into()),
        AutomationAction::SetPriority { priority } => {
            ("set_priority".into(), priority.as_str().into())
        }
        AutomationAction::AddLabel { label } => ("add_label".into(), label.clone()),
        AutomationAction::ArchiveSessions => ("archive_sessions".into(), String::new()),
    }
}

/// The action the form's kind and value make, if the value fits the kind.
pub fn action_from(kind: &str, value: &str) -> Option<AutomationAction> {
    let value = value.trim();
    match kind {
        "set_state" => {
            WorkItemState::parse(value).map(|state| AutomationAction::SetState { state })
        }
        "set_priority" => WorkItemPriority::parse(value)
            .map(|priority| AutomationAction::SetPriority { priority }),
        "add_label" => (!value.is_empty()).then(|| AutomationAction::AddLabel {
            label: value.to_owned(),
        }),
        "archive_sessions" => Some(AutomationAction::ArchiveSessions),
        _ => None,
    }
}

/// One action in words.
pub fn action_text(action: &AutomationAction) -> String {
    match action {
        AutomationAction::SetState { state } => tf(
            "work.automations.says.setState",
            &[("state", &state_label(*state))],
        ),
        AutomationAction::SetPriority { priority } => tf(
            "work.automations.says.setPriority",
            &[("priority", &priority_label(*priority))],
        ),
        AutomationAction::AddLabel { label } => {
            tf("work.automations.says.addLabel", &[("label", label)])
        }
        AutomationAction::ArchiveSessions => t("work.automations.says.archiveSessions"),
    }
}

/// A condition's value in words.
fn condition_value(condition: &AutomationCondition) -> String {
    match condition.field {
        AutomationField::State => WorkItemState::parse(&condition.value)
            .map(state_label)
            .unwrap_or_else(|| condition.value.clone()),
        AutomationField::Priority => WorkItemPriority::parse(&condition.value)
            .map(priority_label)
            .unwrap_or_else(|| condition.value.clone()),
        _ => condition.value.clone(),
    }
}

/// A rule in one line: when, if and then.
pub fn rule_summary(rule: &WorkAutomation) -> String {
    let actions = rule
        .actions
        .iter()
        .map(action_text)
        .collect::<Vec<_>>()
        .join(", ");
    if rule.conditions.is_empty() {
        return tf(
            "work.automations.summary",
            &[("when", &trigger_label(rule.trigger)), ("then", &actions)],
        );
    }
    let conditions = rule
        .conditions
        .iter()
        .map(|c| {
            tf(
                "work.automations.says.condition",
                &[
                    ("field", &field_label(c.field)),
                    ("value", &condition_value(c)),
                ],
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    tf(
        "work.automations.summaryIf",
        &[
            ("when", &trigger_label(rule.trigger)),
            ("if", &conditions),
            ("then", &actions),
        ],
    )
}

/// Reads a list from the host again whenever `version` moves.
fn use_list<T: serde::de::DeserializeOwned + Clone + 'static>(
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

/// The Automations page: rules, their recent runs, then templates.
#[component]
pub fn AutomationsPage() -> Element {
    let mut version = use_signal(|| 0u32);
    let rules = use_list::<WorkAutomation>(RULES_PATH, version);
    let runs = use_list::<WorkAutomationRun>(RUNS_PATH, version);
    let templates = use_list::<WorkTemplate>(TEMPLATES_PATH, version);
    let mut editing = use_signal(|| None::<WorkAutomation>);
    let mut editing_template = use_signal(|| None::<WorkTemplate>);
    rsx! {
        div { class: "flex max-w-3xl flex-col gap-4",
            p { class: NOTE, {t("work.automations.intro")} }
            h2 { class: "text-base font-medium", {t("work.automations.rules")} }
            match rules() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.automations.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(all) => rsx! {
                    if all.is_empty() {
                        p { class: NOTE, {t("work.automations.noRules")} }
                    }
                    for rule in all {
                        RuleCard {
                            key: "{rule.id}",
                            rule: rule.clone(),
                            onedit: move |rule| editing.set(Some(rule)),
                            onchanged: move |_| version += 1,
                        }
                    }
                },
            }
            RuleForm {
                key: "{editing().map(|r| r.id).unwrap_or_default()}",
                initial: editing(),
                onsaved: move |_| {
                    editing.set(None);
                    version += 1;
                },
                oncancel: move |_| editing.set(None),
            }
            h2 { class: "pt-4 text-base font-medium", {t("work.automations.runs")} }
            match runs() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.automations.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(all) => rsx! { RunList { runs: all } },
            }
            h2 { class: "pt-4 text-base font-medium", {t("work.automations.templates")} }
            match templates() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.automations.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(all) => rsx! {
                    if all.is_empty() {
                        p { class: NOTE, {t("work.automations.noTemplates")} }
                    }
                    for template in all {
                        TemplateCard {
                            key: "{template.id}",
                            template: template.clone(),
                            onedit: move |template| editing_template.set(Some(template)),
                            onchanged: move |_| version += 1,
                        }
                    }
                },
            }
            TemplateForm {
                key: "{editing_template().map(|t| t.id).unwrap_or_default()}",
                initial: editing_template(),
                onsaved: move |_| {
                    editing_template.set(None);
                    version += 1;
                },
                oncancel: move |_| editing_template.set(None),
            }
        }
    }
}

/// The body that saves `rule` as it is, with `enabled` set.
fn switched(rule: &WorkAutomation, enabled: bool) -> SaveWorkAutomationRequest {
    SaveWorkAutomationRequest {
        name: rule.name.clone(),
        enabled,
        trigger: rule.trigger,
        conditions: rule.conditions.clone(),
        actions: rule.actions.clone(),
    }
}

/// One rule: its name, what it does, a switch, and ways to change it.
#[component]
fn RuleCard(
    rule: WorkAutomation,
    onedit: EventHandler<WorkAutomation>,
    onchanged: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut error = use_signal(|| None::<String>);
    let path = format!("{RULES_PATH}/{}", encode(&rule.id));

    let switch_host = host.clone();
    let switch_path = path.clone();
    let switch_rule = rule.clone();
    let switch = move |e: FormEvent| {
        let host = switch_host.clone();
        let path = switch_path.clone();
        let body = switched(&switch_rule, e.checked());
        error.set(None);
        spawn(async move {
            match host.put::<_, WorkAutomation>(&path, &body).await {
                Ok(_) => onchanged.call(()),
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

    let summary = rule_summary(&rule);
    let edit_rule = rule.clone();
    rsx! {
        section { class: CARD, "data-rule": "{rule.id}",
            div { class: "flex items-start justify-between gap-2",
                div { class: "flex flex-col gap-0.5",
                    h3 { class: "text-sm font-medium", "{rule.name}" }
                    span { class: SMALL, "{summary}" }
                }
                div { class: "flex items-center gap-1",
                    label { class: "flex items-center gap-1.5 text-sm",
                        input {
                            r#type: "checkbox",
                            checked: rule.enabled,
                            "data-switch": "{rule.id}",
                            onchange: switch,
                        }
                        {t("work.automations.on")}
                    }
                    button {
                        class: GHOST,
                        r#type: "button",
                        "aria-label": tf("work.automations.edit", &[("name", &rule.name)]),
                        onclick: move |_| onedit.call(edit_rule.clone()),
                        Icon { icon: IconType::Pencil, class: "size-4" }
                    }
                    button {
                        class: DANGER,
                        r#type: "button",
                        "aria-label": tf("work.automations.delete", &[("name", &rule.name)]),
                        onclick: delete,
                        Icon { icon: IconType::Trash2, class: "size-4" }
                    }
                }
            }
            Failure { text: error() }
        }
    }
}

/// One action row as the form holds it.
#[derive(Clone, PartialEq)]
struct ActionRow {
    kind: String,
    value: String,
}

/// The rule the form's rows make, or why it can't be saved yet.
fn rule_from(
    name: &str,
    enabled: bool,
    trigger: AutomationTrigger,
    conditions: &[AutomationCondition],
    actions: &[ActionRow],
) -> Option<SaveWorkAutomationRequest> {
    if name.trim().is_empty() || actions.is_empty() {
        return None;
    }
    let actions = actions
        .iter()
        .map(|row| action_from(&row.kind, &row.value))
        .collect::<Option<Vec<_>>>()?;
    let conditions = conditions
        .iter()
        .filter(|c| !c.value.trim().is_empty())
        .cloned()
        .collect();
    Some(SaveWorkAutomationRequest {
        name: name.trim().to_owned(),
        enabled,
        trigger,
        conditions,
        actions,
    })
}

/// The form that makes a rule, or changes `initial`.
#[component]
fn RuleForm(
    initial: Option<WorkAutomation>,
    onsaved: EventHandler<()>,
    oncancel: EventHandler<()>,
) -> Element {
    let host = use_host();
    let start = initial.clone();
    let mut name = use_signal(|| start.as_ref().map(|r| r.name.clone()).unwrap_or_default());
    let mut trigger = use_signal(|| {
        start
            .as_ref()
            .map(|r| r.trigger)
            .unwrap_or(AutomationTrigger::StateChanged)
    });
    let mut conditions = use_signal(|| {
        start
            .as_ref()
            .map(|r| r.conditions.clone())
            .unwrap_or_default()
    });
    let mut actions = use_signal(|| {
        start
            .as_ref()
            .map(|r| {
                r.actions
                    .iter()
                    .map(|a| {
                        let (kind, value) = action_parts(a);
                        ActionRow { kind, value }
                    })
                    .collect()
            })
            .unwrap_or_else(|| {
                vec![ActionRow {
                    kind: ACTION_KINDS[3].into(),
                    value: String::new(),
                }]
            })
    });
    let mut error = use_signal(|| None::<String>);
    let enabled = initial.as_ref().is_none_or(|r| r.enabled);
    let id = initial.as_ref().map(|r| r.id.clone());
    let body = rule_from(&name(), enabled, trigger(), &conditions(), &actions());
    let ready = body.is_some();

    let save = move |e: FormEvent| {
        e.prevent_default();
        let Some(body) = body.clone() else {
            return;
        };
        let host = host.clone();
        let id = id.clone();
        error.set(None);
        spawn(async move {
            let saved = match &id {
                Some(id) => {
                    host.put::<_, WorkAutomation>(&format!("{RULES_PATH}/{}", encode(id)), &body)
                        .await
                }
                None => host.post::<_, WorkAutomation>(RULES_PATH, &body).await,
            };
            match saved {
                Ok(_) => {
                    if id.is_none() {
                        name.set(String::new());
                        conditions.set(Vec::new());
                    }
                    onsaved.call(());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let heading = if initial.is_some() {
        t("work.automations.editRule")
    } else {
        t("work.automations.newRule")
    };
    rsx! {
        form { class: CARD, "data-form": "rule", onsubmit: save,
            h3 { class: "text-sm font-medium", "{heading}" }
            label { class: LABEL,
                {t("work.automations.name")}
                input { class: INPUT, value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            label { class: LABEL,
                {t("work.automations.when")}
                select {
                    class: INPUT,
                    "data-field": "trigger",
                    onchange: move |e: FormEvent| {
                        if let Some(found) = trigger_from(&e.value()) {
                            trigger.set(found);
                        }
                    },
                    for option in TRIGGERS {
                        option {
                            value: trigger_key(option),
                            selected: option == trigger(),
                            {trigger_label(option)}
                        }
                    }
                }
            }
            div { class: "flex flex-col gap-2",
                span { class: "text-sm", {t("work.automations.onlyIf")} }
                for (at, condition) in conditions().into_iter().enumerate() {
                    div { key: "{at}", class: "flex items-center gap-2", "data-condition": "{at}",
                        select {
                            class: INPUT,
                            onchange: move |e: FormEvent| {
                                if let Some(field) = field_from(&e.value()) {
                                    conditions.with_mut(|all| all[at].field = field);
                                }
                            },
                            for field in FIELDS {
                                option {
                                    value: field_key(field),
                                    selected: field == condition.field,
                                    {field_label(field)}
                                }
                            }
                        }
                        ValueBox {
                            field: Some(condition.field),
                            value: condition.value.clone(),
                            onchange: move |value: String| conditions.with_mut(|all| all[at].value = value),
                        }
                        button {
                            class: GHOST,
                            r#type: "button",
                            "aria-label": t("work.automations.removeCondition"),
                            onclick: move |_| {
                                conditions.with_mut(|all| {
                                    all.remove(at);
                                });
                            },
                            Icon { icon: IconType::X, class: "size-4" }
                        }
                    }
                }
                div {
                    button {
                        class: OUTLINE,
                        r#type: "button",
                        "data-action": "add-condition",
                        onclick: move |_| conditions.with_mut(|all| all.push(AutomationCondition {
                            field: AutomationField::State,
                            value: String::new(),
                        })),
                        {t("work.automations.addCondition")}
                    }
                }
            }
            div { class: "flex flex-col gap-2",
                span { class: "text-sm", {t("work.automations.then")} }
                for (at, row) in actions().into_iter().enumerate() {
                    div { key: "{at}", class: "flex items-center gap-2", "data-action-row": "{at}",
                        select {
                            class: INPUT,
                            onchange: move |e: FormEvent| {
                                actions.with_mut(|all| {
                                    all[at] = ActionRow { kind: e.value(), value: String::new() };
                                });
                            },
                            for kind in ACTION_KINDS {
                                option {
                                    value: kind,
                                    selected: kind == row.kind,
                                    {action_kind_label(kind)}
                                }
                            }
                        }
                        if row.kind != ACTION_KINDS[3] {
                            ValueBox {
                                field: match row.kind.as_str() {
                                    "set_state" => Some(AutomationField::State),
                                    "set_priority" => Some(AutomationField::Priority),
                                    _ => None,
                                },
                                value: row.value.clone(),
                                onchange: move |value: String| actions.with_mut(|all| all[at].value = value),
                            }
                        }
                        button {
                            class: GHOST,
                            r#type: "button",
                            "aria-label": t("work.automations.removeAction"),
                            disabled: actions().len() < 2,
                            onclick: move |_| {
                                actions.with_mut(|all| {
                                    all.remove(at);
                                });
                            },
                            Icon { icon: IconType::X, class: "size-4" }
                        }
                    }
                }
                div {
                    button {
                        class: OUTLINE,
                        r#type: "button",
                        "data-action": "add-action",
                        onclick: move |_| actions.with_mut(|all| all.push(ActionRow {
                            kind: ACTION_KINDS[0].into(),
                            value: WorkItemState::Done.as_str().into(),
                        })),
                        {t("work.automations.addAction")}
                    }
                }
            }
            div { class: "flex gap-2",
                button { class: PRIMARY, r#type: "submit", disabled: !ready, {t("work.automations.saveRule")} }
                if initial.is_some() {
                    button { class: GHOST, r#type: "button", onclick: move |_| oncancel.call(()), {t("work.automations.cancel")} }
                }
            }
            Failure { text: error() }
        }
    }
}

/// A box for a condition's or action's value: a list of states or
/// priorities where the field has one, and plain text otherwise.
#[component]
fn ValueBox(
    field: Option<AutomationField>,
    value: String,
    onchange: EventHandler<String>,
) -> Element {
    match field {
        Some(AutomationField::State) => rsx! {
            select {
                class: INPUT,
                onchange: move |e: FormEvent| onchange.call(e.value()),
                option { value: "", selected: value.is_empty(), {t("work.automations.pick")} }
                for state in WorkItemState::ALL {
                    option { value: state.as_str(), selected: value == state.as_str(), {state_label(state)} }
                }
            }
        },
        Some(AutomationField::Priority) => rsx! {
            select {
                class: INPUT,
                onchange: move |e: FormEvent| onchange.call(e.value()),
                option { value: "", selected: value.is_empty(), {t("work.automations.pick")} }
                for priority in WorkItemPriority::ALL {
                    option { value: priority.as_str(), selected: value == priority.as_str(), {priority_label(priority)} }
                }
            }
        },
        _ => rsx! {
            input {
                class: INPUT,
                placeholder: t("work.automations.value"),
                value: "{value}",
                oninput: move |e| onchange.call(e.value()),
            }
        },
    }
}

/// The recent runs, newest first.
#[component]
fn RunList(runs: Vec<WorkAutomationRun>) -> Element {
    if runs.is_empty() {
        return rsx! { p { class: NOTE, {t("work.automations.noRuns")} } };
    }
    rsx! {
        ul { class: "flex flex-col gap-1",
            for run in runs {
                li { key: "{run.id}", class: "flex items-center gap-2 text-sm", "data-run": "{run.id}",
                    span { class: "flex-1 truncate", "{run.automation_name}" }
                    if let Some(error) = run.error.clone() {
                        span { class: "text-xs text-destructive", "{error}" }
                    } else if run.archived_sessions > 0 {
                        span { class: SMALL,
                            {tn("work.automations.archived", i64::from(run.archived_sessions), &[])}
                        }
                    }
                    span { class: SMALL, {relative(run.at)} }
                }
            }
        }
    }
}

/// One template: what it fills in, a way to start an item from it, and
/// ways to change it.
#[component]
fn TemplateCard(
    template: WorkTemplate,
    onedit: EventHandler<WorkTemplate>,
    onchanged: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut title = use_signal(String::new);
    let mut made = use_signal(|| None::<i64>);
    let mut error = use_signal(|| None::<String>);
    let path = format!("{TEMPLATES_PATH}/{}", encode(&template.id));

    let use_host_ = host.clone();
    let use_path = format!("{path}/items");
    let start = move |e: FormEvent| {
        e.prevent_default();
        let host = use_host_.clone();
        let path = use_path.clone();
        let typed = title().trim().to_owned();
        let body = UseWorkTemplateRequest {
            title: (!typed.is_empty()).then_some(typed),
            project_id: None,
        };
        error.set(None);
        spawn(async move {
            match host.post::<_, WorkItem>(&path, &body).await {
                Ok(item) => {
                    title.set(String::new());
                    made.set(Some(item.number));
                    onchanged.call(());
                }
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

    let mut details = vec![
        priority_label(template.priority),
        template.item_type.clone(),
    ];
    details.extend(template.labels.iter().cloned());
    let details = details.join(" · ");
    let placeholder = if template.title.is_empty() {
        t("work.automations.itemTitle")
    } else {
        template.title.clone()
    };
    let edit_template = template.clone();
    rsx! {
        section { class: CARD, "data-template": "{template.id}",
            div { class: "flex items-start justify-between gap-2",
                div { class: "flex flex-col gap-0.5",
                    h3 { class: "text-sm font-medium", "{template.name}" }
                    span { class: SMALL, "{details}" }
                }
                div { class: "flex items-center gap-1",
                    button {
                        class: GHOST,
                        r#type: "button",
                        "aria-label": tf("work.automations.edit", &[("name", &template.name)]),
                        onclick: move |_| onedit.call(edit_template.clone()),
                        Icon { icon: IconType::Pencil, class: "size-4" }
                    }
                    button {
                        class: DANGER,
                        r#type: "button",
                        "aria-label": tf("work.automations.delete", &[("name", &template.name)]),
                        onclick: delete,
                        Icon { icon: IconType::Trash2, class: "size-4" }
                    }
                }
            }
            form { class: "flex gap-2", onsubmit: start,
                label { class: "flex-1",
                    span { class: "sr-only", {t("work.automations.itemTitle")} }
                    input {
                        class: INPUT,
                        placeholder: "{placeholder}",
                        value: "{title}",
                        oninput: move |e| title.set(e.value()),
                    }
                }
                button {
                    class: OUTLINE,
                    r#type: "submit",
                    disabled: template.title.is_empty() && title().trim().is_empty(),
                    {t("work.automations.newItem")}
                }
            }
            if let Some(number) = made() {
                p { class: SMALL, "data-made": "{number}",
                    {tf("work.automations.made", &[("number", &number.to_string())])}
                }
            }
            Failure { text: error() }
        }
    }
}

/// The form that makes a template, or changes `initial`.
#[component]
fn TemplateForm(
    initial: Option<WorkTemplate>,
    onsaved: EventHandler<()>,
    oncancel: EventHandler<()>,
) -> Element {
    let host = use_host();
    let start = initial.clone();
    let mut name = use_signal(|| start.as_ref().map(|t| t.name.clone()).unwrap_or_default());
    let mut title = use_signal(|| start.as_ref().map(|t| t.title.clone()).unwrap_or_default());
    let mut description = use_signal(|| {
        start
            .as_ref()
            .map(|t| t.description.clone())
            .unwrap_or_default()
    });
    let mut priority = use_signal(|| {
        start
            .as_ref()
            .map(|t| t.priority)
            .unwrap_or(WorkItemPriority::None)
    });
    let mut labels = use_signal(|| {
        start
            .as_ref()
            .map(|t| t.labels.join(", "))
            .unwrap_or_default()
    });
    let mut item_type = use_signal(|| {
        start
            .as_ref()
            .map(|t| t.item_type.clone())
            .unwrap_or_else(|| "task".into())
    });
    let mut error = use_signal(|| None::<String>);
    let id = initial.as_ref().map(|t| t.id.clone());

    let save = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let id = id.clone();
        let kind = item_type().trim().to_owned();
        let body = SaveWorkTemplateRequest {
            name: name().trim().to_owned(),
            title: title().trim().to_owned(),
            description: description(),
            priority: priority(),
            labels: split_labels(&labels()),
            item_type: if kind.is_empty() { "task".into() } else { kind },
        };
        error.set(None);
        spawn(async move {
            let saved = match &id {
                Some(id) => {
                    host.put::<_, WorkTemplate>(&format!("{TEMPLATES_PATH}/{}", encode(id)), &body)
                        .await
                }
                None => host.post::<_, WorkTemplate>(TEMPLATES_PATH, &body).await,
            };
            match saved {
                Ok(_) => {
                    if id.is_none() {
                        name.set(String::new());
                        title.set(String::new());
                        description.set(String::new());
                        labels.set(String::new());
                    }
                    onsaved.call(());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let heading = if initial.is_some() {
        t("work.automations.editTemplate")
    } else {
        t("work.automations.newTemplate")
    };
    rsx! {
        form { class: CARD, "data-form": "template", onsubmit: save,
            h3 { class: "text-sm font-medium", "{heading}" }
            label { class: LABEL,
                {t("work.automations.name")}
                input { class: INPUT, value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            label { class: LABEL,
                {t("work.automations.itemTitle")}
                input { class: INPUT, value: "{title}", oninput: move |e| title.set(e.value()) }
            }
            label { class: LABEL,
                {t("work.automations.description")}
                textarea { class: "min-h-20 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm", value: "{description}", oninput: move |e| description.set(e.value()) }
            }
            div { class: "grid grid-cols-3 gap-3",
                label { class: LABEL,
                    {t("work.automations.field.priority")}
                    select {
                        class: INPUT,
                        onchange: move |e: FormEvent| {
                            if let Some(found) = WorkItemPriority::parse(&e.value()) {
                                priority.set(found);
                            }
                        },
                        for option in WorkItemPriority::ALL {
                            option { value: option.as_str(), selected: option == priority(), {priority_label(option)} }
                        }
                    }
                }
                label { class: LABEL,
                    {t("work.automations.field.itemType")}
                    input { class: INPUT, value: "{item_type}", oninput: move |e| item_type.set(e.value()) }
                }
                label { class: LABEL,
                    {t("work.automations.labels")}
                    input { class: INPUT, value: "{labels}", oninput: move |e| labels.set(e.value()) }
                }
            }
            div { class: "flex gap-2",
                button { class: PRIMARY, r#type: "submit", disabled: name().trim().is_empty(), {t("work.automations.saveTemplate")} }
                if initial.is_some() {
                    button { class: GHOST, r#type: "button", onclick: move |_| oncancel.call(()), {t("work.automations.cancel")} }
                }
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(conditions: Vec<AutomationCondition>) -> WorkAutomation {
        WorkAutomation {
            id: "a1".into(),
            name: "Tidy up".into(),
            enabled: true,
            trigger: AutomationTrigger::StateChanged,
            conditions,
            actions: vec![
                AutomationAction::ArchiveSessions,
                AutomationAction::AddLabel {
                    label: "shipped".into(),
                },
            ],
            created_at: 0,
        }
    }

    #[test]
    fn every_action_kind_round_trips_through_the_form() {
        let actions = [
            AutomationAction::SetState {
                state: WorkItemState::Done,
            },
            AutomationAction::SetPriority {
                priority: WorkItemPriority::High,
            },
            AutomationAction::AddLabel { label: "x".into() },
            AutomationAction::ArchiveSessions,
        ];
        for action in actions {
            let (kind, value) = action_parts(&action);
            assert!(ACTION_KINDS.contains(&kind.as_str()));
            assert_eq!(action_from(&kind, &value), Some(action));
        }
        assert_eq!(action_from("set_state", "nope"), None);
        assert_eq!(action_from("add_label", "  "), None);
        for trigger in TRIGGERS {
            assert_eq!(trigger_from(trigger_key(trigger)), Some(trigger));
        }
        for field in FIELDS {
            assert_eq!(field_from(field_key(field)), Some(field));
        }
    }

    #[test]
    fn a_rule_needs_a_name_and_whole_actions_and_drops_empty_conditions() {
        let row = |kind: &str, value: &str| ActionRow {
            kind: kind.into(),
            value: value.into(),
        };
        let blank = AutomationCondition {
            field: AutomationField::Label,
            value: " ".into(),
        };
        let trigger = AutomationTrigger::ItemCreated;
        assert!(rule_from("", true, trigger, &[], &[row("archive_sessions", "")]).is_none());
        assert!(rule_from("R", true, trigger, &[], &[]).is_none());
        assert!(rule_from("R", true, trigger, &[], &[row("set_state", "")]).is_none());
        let made = rule_from(
            " R ",
            false,
            trigger,
            &[blank],
            &[row("set_priority", "low")],
        )
        .expect("a whole rule");
        assert_eq!(made.name, "R");
        assert!(!made.enabled);
        assert!(made.conditions.is_empty());
        assert_eq!(
            made.actions,
            vec![AutomationAction::SetPriority {
                priority: WorkItemPriority::Low
            }]
        );
    }

    #[test]
    fn a_rule_card_says_when_if_and_then() {
        #[component]
        fn Card() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_hook(|| provide_context(crate::host::offline_host()));
            rsx! {
                RuleCard {
                    rule: rule(vec![AutomationCondition {
                        field: AutomationField::State,
                        value: "done".into(),
                    }]),
                    onedit: |_| {},
                    onchanged: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Card);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("data-rule=\"a1\""), "{html}");
        assert!(html.contains("Tidy up"), "{html}");
        assert!(html.contains("State is Done"), "{html}");
        assert!(html.contains("archive its sessions"), "{html}");
        assert!(html.contains("add the label shipped"), "{html}");
    }

    #[test]
    fn a_run_shows_its_error_or_what_it_archived() {
        #[component]
        fn Runs() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            let run = |id: i64, archived: u32, error: Option<&str>| WorkAutomationRun {
                id,
                automation_id: "a1".into(),
                automation_name: format!("Rule {id}"),
                work_item_id: "w1".into(),
                at: 0,
                archived_sessions: archived,
                error: error.map(str::to_owned),
            };
            rsx! { RunList { runs: vec![run(1, 2, None), run(2, 0, Some("no such state"))] } }
        }
        let mut dom = VirtualDom::new(Runs);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Archived 2 sessions"), "{html}");
        assert!(html.contains("no such state"), "{html}");
    }

    #[test]
    fn a_template_card_starts_an_item() {
        #[component]
        fn Card() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_hook(|| provide_context(crate::host::offline_host()));
            rsx! {
                TemplateCard {
                    template: WorkTemplate {
                        id: "t1".into(),
                        name: "Bug report".into(),
                        title: "Bug: ".into(),
                        description: String::new(),
                        priority: WorkItemPriority::High,
                        labels: vec!["bug".into()],
                        item_type: "bug".into(),
                        created_at: 0,
                    },
                    onedit: |_| {},
                    onchanged: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Card);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("data-template=\"t1\""), "{html}");
        assert!(html.contains("placeholder=\"Bug: \""), "{html}");
        assert!(html.contains("New item"), "{html}");
    }
}
