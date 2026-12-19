//! Kinds of work item and their custom properties (#485): define them on
//! the Item types page, fill them in on an item, and filter by them.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    CreateWorkItemTypeRequest, CreateWorkPropertyRequest, UpdateWorkItemRequest, WorkItem,
    WorkItemFilters, WorkItemProperty, WorkItemType, WorkPropertyFilter, WorkPropertyKind,
};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY, SELECT};
use crate::shell::encode;

use super::split_labels;

// i18n: not translatable (host paths)
pub const TYPES_PATH: &str = "/api/work-item-types";
const PROPERTIES_PATH: &str = "/api/work-item-properties";

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const LABEL: &str = "flex flex-col gap-1 text-sm";
const CARD: &str = "flex flex-col gap-3 rounded-md border p-4";

/// The words for a kind of property.
pub fn kind_label(kind: WorkPropertyKind) -> String {
    t(match kind {
        WorkPropertyKind::Text => "work.kind.text",
        WorkPropertyKind::Number => "work.kind.number",
        WorkPropertyKind::Date => "work.kind.date",
        WorkPropertyKind::Select => "work.kind.select",
        WorkPropertyKind::Checkbox => "work.kind.checkbox",
    })
}

/// The name of the type `key`, or the key itself when no type has it.
pub fn type_name(types: &[WorkItemType], key: &str) -> String {
    types
        .iter()
        .find(|t| t.key == key)
        .map_or_else(|| key.to_owned(), |t| t.name.clone())
}

/// Every property of every type, for the filters.
pub fn all_properties(types: &[WorkItemType]) -> Vec<WorkItemProperty> {
    types.iter().flat_map(|t| t.properties.clone()).collect()
}

/// A checkbox value read back, so an unset box shows unticked.
pub fn ticked(value: Option<&String>) -> bool {
    value.is_some_and(|v| v == "true")
}

/// The types and their properties, read again whenever `version` moves.
pub fn use_types(version: Signal<u32>) -> Signal<Load<Vec<WorkItemType>>> {
    let host = use_host();
    let mut found = use_signal(|| Load::Reading);
    let _read = use_resource(move || {
        let _ = version();
        let host = host.clone();
        async move {
            found.set(match host.get::<Vec<WorkItemType>>(TYPES_PATH).await {
                Ok(all) => Load::Ready(all),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });
    found
}

/// The Item types page: each type with its properties, and forms to add
/// a type or a property.
#[component]
pub fn TypesPage() -> Element {
    let host = use_host();
    let mut version = use_signal(|| 0u32);
    let types = use_types(version);
    let mut name = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let add = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let body = CreateWorkItemTypeRequest { name: name() };
        error.set(None);
        spawn(async move {
            match host.post::<_, WorkItemType>(TYPES_PATH, &body).await {
                Ok(_) => {
                    name.set(String::new());
                    version += 1;
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        div { class: "flex max-w-3xl flex-col gap-4",
            p { class: NOTE, {t("work.types.intro")} }
            match types() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.types.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(all) => rsx! {
                    for item_type in all {
                        TypeCard {
                            key: "{item_type.key}",
                            item_type: item_type.clone(),
                            onchanged: move |_| version += 1,
                        }
                    }
                },
            }
            form { class: CARD, "data-form": "new-type", onsubmit: add,
                h2 { class: "text-sm font-medium", {t("work.types.newType")} }
                div { class: "flex gap-2",
                    label { class: "flex-1",
                        span { class: "sr-only", {t("work.types.typeName")} }
                        input {
                            class: INPUT,
                            placeholder: t("work.types.typeName"),
                            value: "{name}",
                            oninput: move |e| name.set(e.value()),
                        }
                    }
                    button {
                        class: PRIMARY,
                        r#type: "submit",
                        disabled: name().trim().is_empty(),
                        {t("work.types.add")}
                    }
                }
                Failure { text: error() }
            }
        }
    }
}

/// One type, its properties and a form to add one.
#[component]
fn TypeCard(item_type: WorkItemType, onchanged: EventHandler<()>) -> Element {
    let host = use_host();
    let mut confirming = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let key = item_type.key.clone();
    let remove_host = host.clone();
    let remove = move |_| {
        let host = remove_host.clone();
        let path = format!("{TYPES_PATH}/{}", encode(&key));
        confirming.set(false);
        spawn(async move {
            match host.delete(&path).await {
                Ok(()) => onchanged.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        section { class: CARD, "data-type": "{item_type.key}",
            div { class: "flex items-center justify-between gap-2",
                h2 { class: "font-medium", "{item_type.name}" }
                if item_type.built_in {
                    span { class: "rounded-full border px-2 py-0.5 text-xs", {t("work.types.builtIn")} }
                } else if !confirming() {
                    button {
                        class: GHOST,
                        r#type: "button",
                        onclick: move |_| confirming.set(true),
                        Icon { icon: IconType::Trash2, class: "size-4" }
                        {t("work.types.delete")}
                    }
                }
            }
            if confirming() {
                div { class: "flex flex-col gap-2 rounded-md border p-3",
                    p { class: "text-sm", {tf("work.types.confirmDelete", &[("name", &item_type.name)])} }
                    div { class: "flex gap-2",
                        button { class: DANGER, r#type: "button", onclick: remove, {t("work.types.delete")} }
                        button { class: OUTLINE, r#type: "button", onclick: move |_| confirming.set(false), {t("common.cancel")} }
                    }
                }
            }
            if item_type.properties.is_empty() {
                p { class: NOTE, {t("work.types.noProperties")} }
            } else {
                ul { class: "flex flex-col divide-y rounded-md border",
                    for property in item_type.properties.clone() {
                        PropertyRow {
                            key: "{property.id}",
                            property,
                            onremoved: move |_| onchanged.call(()),
                        }
                    }
                }
            }
            NewProperty { type_key: item_type.key.clone(), onadded: move |_| onchanged.call(()) }
            Failure { text: error() }
        }
    }
}

#[component]
fn PropertyRow(property: WorkItemProperty, onremoved: EventHandler<()>) -> Element {
    let host = use_host();
    let mut error = use_signal(|| None::<String>);
    let id = property.id.clone();
    let remove = move |_| {
        let host = host.clone();
        let path = format!("{PROPERTIES_PATH}/{}", encode(&id));
        spawn(async move {
            match host.delete(&path).await {
                Ok(()) => onremoved.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let options = property.options.join(", ");
    rsx! {
        li { class: "flex items-center gap-3 px-3 py-2 text-sm", "data-property": "{property.id}",
            span { class: "font-medium", "{property.name}" }
            span { class: SMALL, {kind_label(property.kind)} }
            if !options.is_empty() {
                span { class: "truncate text-xs text-muted-foreground", "{options}" }
            }
            span { class: "flex-1" }
            button {
                class: GHOST,
                r#type: "button",
                "aria-label": tf("work.types.property.remove", &[("name", &property.name)]),
                onclick: remove,
                Icon { icon: IconType::X, class: "size-4" }
            }
            Failure { text: error() }
        }
    }
}

#[component]
fn NewProperty(type_key: String, onadded: EventHandler<()>) -> Element {
    let host = use_host();
    let mut name = use_signal(String::new);
    let mut kind = use_signal(|| WorkPropertyKind::Text);
    let mut options = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let add = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let path = format!("{TYPES_PATH}/{}/properties", encode(&type_key));
        let body = CreateWorkPropertyRequest {
            name: name(),
            kind: kind(),
            options: split_labels(&options()),
        };
        error.set(None);
        spawn(async move {
            match host.post::<_, WorkItemProperty>(&path, &body).await {
                Ok(_) => {
                    name.set(String::new());
                    options.set(String::new());
                    onadded.call(());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        form { class: "flex flex-col gap-2", "data-form": "new-property", onsubmit: add,
            div { class: "grid grid-cols-[1fr_auto_auto] gap-2",
                label {
                    span { class: "sr-only", {t("work.types.property.name")} }
                    input {
                        class: INPUT,
                        placeholder: t("work.types.property.name"),
                        value: "{name}",
                        oninput: move |e| name.set(e.value()),
                    }
                }
                label {
                    span { class: "sr-only", {t("work.types.property.kind")} }
                    select {
                        class: SELECT,
                        onchange: move |e| {
                            if let Some(picked) = WorkPropertyKind::parse(&e.value()) {
                                kind.set(picked);
                            }
                        },
                        for k in WorkPropertyKind::ALL {
                            option { key: "{k.as_str()}", value: k.as_str(), selected: k == kind(), {kind_label(k)} }
                        }
                    }
                }
                button {
                    class: OUTLINE,
                    r#type: "submit",
                    disabled: name().trim().is_empty(),
                    {t("work.types.property.add")}
                }
            }
            if kind() == WorkPropertyKind::Select {
                label { class: LABEL,
                    {t("work.types.property.options")}
                    input {
                        class: INPUT,
                        value: "{options}",
                        oninput: move |e| options.set(e.value()),
                    }
                    span { class: SMALL, {t("work.types.property.optionsHint")} }
                }
            }
            Failure { text: error() }
        }
    }
}

/// The patch that sets one property's value, or clears it with `None`.
pub fn set_property(id: &str, value: Option<String>) -> UpdateWorkItemRequest {
    UpdateWorkItemRequest {
        properties: Some([(id.to_owned(), value)].into_iter().collect()),
        ..Default::default()
    }
}

/// The item's type and the fields that type carries.
#[component]
pub fn ItemProperties(item: WorkItem, onsave: EventHandler<UpdateWorkItemRequest>) -> Element {
    let version = use_signal(|| 0u32);
    let types = use_types(version);
    let Load::Ready(all) = types() else {
        return rsx! {};
    };
    let current = all.iter().find(|t| t.key == item.item_type).cloned();
    let known = current.is_some();
    rsx! {
        label { class: LABEL,
            {t("work.field.itemType")}
            select {
                class: SELECT,
                "data-field": "item-type",
                onchange: move |e| onsave.call(UpdateWorkItemRequest {
                    item_type: Some(e.value()),
                    ..Default::default()
                }),
                if !known {
                    option { value: "{item.item_type}", selected: true, "{item.item_type}" }
                }
                for kind_of in all.iter() {
                    option {
                        key: "{kind_of.key}",
                        value: "{kind_of.key}",
                        selected: kind_of.key == item.item_type,
                        "{kind_of.name}"
                    }
                }
            }
        }
        if let Some(kind_of) = current.filter(|t| !t.properties.is_empty()) {
            div { class: "grid grid-cols-2 gap-3", "data-block": "properties",
                for property in kind_of.properties {
                    PropertyField {
                        key: "{property.id}",
                        value: item.properties.get(&property.id).cloned(),
                        property,
                        onsave,
                    }
                }
            }
        }
    }
}

/// One custom property's box, in the form its kind takes.
#[component]
pub fn PropertyField(
    property: WorkItemProperty,
    value: Option<String>,
    onsave: EventHandler<UpdateWorkItemRequest>,
) -> Element {
    let id = property.id.clone();
    let shown = value.clone().unwrap_or_default();
    let save = move |text: String| {
        let text = text.trim().to_owned();
        onsave.call(set_property(&id, (!text.is_empty()).then_some(text)));
    };
    let save_box = save.clone();
    rsx! {
        label { class: LABEL, "data-property": "{property.id}",
            "{property.name}"
            match property.kind {
                WorkPropertyKind::Checkbox => rsx! {
                    input {
                        r#type: "checkbox",
                        class: "size-4",
                        checked: ticked(value.as_ref()),
                        onchange: move |e| save_box(e.checked().to_string()),
                    }
                },
                WorkPropertyKind::Select => rsx! {
                    select {
                        class: SELECT,
                        onchange: move |e| save(e.value()),
                        option { value: "", selected: shown.is_empty(), {t("work.types.noValue")} }
                        for choice in property.options.clone() {
                            option { key: "{choice}", value: "{choice}", selected: choice == shown, "{choice}" }
                        }
                    }
                },
                kind => rsx! {
                    input {
                        class: INPUT,
                        r#type: match kind {
                            WorkPropertyKind::Date => "date",
                            _ => "text",
                        },
                        inputmode: if kind == WorkPropertyKind::Number { "decimal" } else { "text" },
                        value: "{shown}",
                        onchange: move |e| save(e.value()),
                    }
                },
            }
        }
    }
}

/// Filters by custom property: the ones set, each removable, and a way to
/// add one.
#[component]
pub fn PropertyFilters(
    filters: WorkItemFilters,
    onfilters: EventHandler<WorkItemFilters>,
) -> Element {
    let version = use_signal(|| 0u32);
    let types = use_types(version);
    let mut picked = use_signal(String::new);
    let mut value = use_signal(String::new);
    let Load::Ready(all) = types() else {
        return rsx! {};
    };
    let properties = all_properties(&all);
    if properties.is_empty() {
        return rsx! {};
    }
    let name_of = {
        let properties = properties.clone();
        move |id: &str| {
            properties
                .iter()
                .find(|p| p.id == id)
                .map_or_else(|| id.to_owned(), |p| p.name.clone())
        }
    };
    let chosen = if picked().is_empty() {
        properties[0].id.clone()
    } else {
        picked()
    };
    let current = filters.clone();
    let add = move |_| {
        let mut next = current.clone();
        next.properties.retain(|f| f.property_id != chosen);
        next.properties.push(WorkPropertyFilter {
            property_id: chosen.clone(),
            value: value().trim().to_owned(),
        });
        value.set(String::new());
        onfilters.call(next);
    };
    rsx! {
        div { class: "flex flex-wrap items-center gap-2", "data-filter": "properties",
            span { class: SMALL, {t("work.views.properties")} }
            for filter in filters.properties.clone() {
                button {
                    key: "{filter.property_id}",
                    r#type: "button",
                    class: "rounded-full border bg-accent px-2 py-0.5 text-xs",
                    "aria-label": tf("work.views.removeFilter", &[("name", &name_of(&filter.property_id))]),
                    onclick: {
                        let filters = filters.clone();
                        let id = filter.property_id.clone();
                        move |_| {
                            let mut next = filters.clone();
                            next.properties.retain(|f| f.property_id != id);
                            onfilters.call(next);
                        }
                    },
                    {
                        let shown = if filter.value.is_empty() { t("work.views.anyValue") } else { filter.value.clone() };
                        format!("{}: {}", name_of(&filter.property_id), shown)
                    }
                    Icon { icon: IconType::X, class: "ml-1 inline size-3" }
                }
            }
            label {
                span { class: "sr-only", {t("work.views.property")} }
                select {
                    class: SELECT,
                    onchange: move |e| picked.set(e.value()),
                    for property in properties.clone() {
                        option {
                            key: "{property.id}",
                            value: "{property.id}",
                            selected: property.id == picked(),
                            {format!("{} · {}", type_name(&all, &property.item_type), property.name)}
                        }
                    }
                }
            }
            label {
                span { class: "sr-only", {t("work.views.propertyValue")} }
                input {
                    class: INPUT,
                    placeholder: t("work.views.propertyValue"),
                    value: "{value}",
                    oninput: move |e| value.set(e.value()),
                }
            }
            button { class: OUTLINE, r#type: "button", onclick: add, {t("work.views.addFilter")} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn property(id: &str, item_type: &str, kind: WorkPropertyKind) -> WorkItemProperty {
        WorkItemProperty {
            id: id.into(),
            item_type: item_type.into(),
            name: format!("Field {id}"),
            kind,
            options: vec!["S".into(), "L".into()],
            position: 0,
        }
    }

    fn types() -> Vec<WorkItemType> {
        vec![
            WorkItemType {
                key: "bug".into(),
                name: "Bug".into(),
                built_in: true,
                properties: vec![property("p1", "bug", WorkPropertyKind::Select)],
            },
            WorkItemType {
                key: "story".into(),
                name: "Story".into(),
                built_in: false,
                properties: vec![property("p2", "story", WorkPropertyKind::Checkbox)],
            },
        ]
    }

    #[test]
    fn names_properties_and_values_read_plainly() {
        let all = types();
        assert_eq!(type_name(&all, "story"), "Story");
        assert_eq!(type_name(&all, "epic"), "epic");
        let ids: Vec<String> = all_properties(&all).into_iter().map(|p| p.id).collect();
        assert_eq!(ids, ["p1", "p2"]);
        assert!(ticked(Some(&"true".to_owned())));
        assert!(!ticked(Some(&"false".to_owned())) && !ticked(None));
        let patch = set_property("p1", None);
        assert_eq!(patch.properties.unwrap()["p1"], None);
        for kind in WorkPropertyKind::ALL {
            assert!(!kind_label(kind).is_empty());
        }
    }

    #[test]
    fn a_field_takes_the_form_of_its_kind() {
        #[component]
        fn Fields() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! {
                PropertyField {
                    property: property("p1", "bug", WorkPropertyKind::Select),
                    value: Some("L".to_owned()),
                    onsave: |_| {},
                }
                PropertyField {
                    property: property("p2", "story", WorkPropertyKind::Checkbox),
                    value: Some("true".to_owned()),
                    onsave: |_| {},
                }
                PropertyField {
                    property: property("p3", "story", WorkPropertyKind::Date),
                    value: None,
                    onsave: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Fields);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("<select"), "{html}");
        assert!(html.contains("value=\"L\" selected"), "{html}");
        assert!(
            html.contains("type=\"checkbox\"") && html.contains("checked"),
            "{html}"
        );
        assert!(html.contains("type=\"date\""), "{html}");
    }
}
