//! Reviewer → Config, per-repository overrides (#537). Each field shows
//! the value it inherits from the defaults until it is overridden, and
//! clearing an override goes back to that value.

use dioxus::prelude::*;
use protocol::types::{
    ModelCatalog, ReviewDefaults, ReviewGate, ReviewOverride, ReviewStyle, ReviewerConfig,
    SessionModel,
};

use super::config::{GATES, STYLES, commas, is_name_for};
use crate::i18n::{count, t, tf, tn};
use crate::settings::models::{ModelFields, effort_label};
use crate::settings::{GHOST, INPUT, OUTLINE, SELECT};

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";

/// A model as the override rows show it.
pub fn model_text(model: Option<&SessionModel>) -> String {
    match model {
        Some(m) => tf(
            "reviewer.override.modelValue",
            &[("model", &m.model), ("effort", &effort_label(m.effort))],
        ),
        None => t("reviewer.override.defaultModel"),
    }
}

fn on_off(on: bool) -> String {
    t(if on {
        "reviewer.override.on"
    } else {
        "reviewer.override.off"
    })
}

fn list_text(list: &[String]) -> String {
    if list.is_empty() {
        t("reviewer.override.none")
    } else {
        list.join(", ")
    }
}

fn gate_text(gate: ReviewGate) -> String {
    GATES
        .iter()
        .find(|(g, ..)| *g == gate)
        .map(|(_, _, key)| t(key))
        .unwrap_or_default()
}

fn style_text(style: ReviewStyle) -> String {
    STYLES
        .iter()
        .find(|(s, ..)| *s == style)
        .map(|(_, _, key)| t(key))
        .unwrap_or_default()
}

/// How many fields `change` overrides.
pub fn overridden(change: &ReviewOverride) -> usize {
    [
        change.model.is_some(),
        change.gate.is_some(),
        change.style.is_some(),
        change.use_review_md.is_some(),
        change.guideline_repos.is_some(),
        change.skip_bot_prs.is_some(),
        change.resolve_fixed_threads.is_some(),
        change.focus_areas.is_some(),
        change.skipped_branches.is_some(),
    ]
    .iter()
    .filter(|set| **set)
    .count()
}

#[component]
pub fn OverridesEditor(
    draft: Signal<ReviewerConfig>,
    inherited: ReviewDefaults,
    catalog: ModelCatalog,
) -> Element {
    let mut draft = draft;
    let mut adding = use_signal(String::new);
    let mut problem = use_signal(|| None::<String>);
    let count = draft().overrides.len();
    let add = move |_| {
        let repo = adding().trim().to_string();
        if !is_name_for(draft().provider, &repo) {
            problem.set(Some(tf("reviewer.config.badRepo", &[("name", &repo)])));
            return;
        }
        if draft()
            .overrides
            .iter()
            .any(|o| o.repo.eq_ignore_ascii_case(&repo))
        {
            problem.set(Some(tf("reviewer.override.already", &[("name", &repo)])));
            return;
        }
        draft.write().overrides.push(ReviewOverride {
            repo,
            ..Default::default()
        });
        adding.set(String::new());
        problem.set(None);
    };
    rsx! {
        fieldset { class: "flex flex-col gap-3",
            legend { class: "mb-1 font-medium", {t("reviewer.override.title")} }
            p { class: NOTE, {t("reviewer.override.about")} }
            for index in 0..count {
                OverrideCard {
                    key: "{index}",
                    draft,
                    index,
                    inherited: inherited.clone(),
                    catalog: catalog.clone(),
                }
            }
            div { class: "flex flex-wrap items-center gap-2",
                input {
                    class: "{INPUT} max-w-xs",
                    "aria-label": t("reviewer.override.repo"),
                    placeholder: t("reviewer.override.repo"),
                    list: "reviewer-repo-names",
                    value: "{adding}",
                    oninput: move |e| adding.set(e.value()),
                }
                datalist { id: "reviewer-repo-names",
                    for name in draft().repos {
                        option { value: "{name}" }
                    }
                }
                button { r#type: "button", class: OUTLINE, onclick: add, {t("reviewer.override.add")} }
            }
            if let Some(why) = problem() {
                p { role: "alert", class: "text-sm text-destructive", {why} }
            }
        }
    }
}

/// One field of an override: what it inherits, and the control that
/// changes it once overridden.
#[component]
fn FieldRow(
    label: String,
    inherited: String,
    set: bool,
    on_override: EventHandler<()>,
    on_clear: EventHandler<()>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "flex flex-col gap-1 border-t pt-2 first:border-t-0 first:pt-0",
            div { class: "flex items-center justify-between gap-2",
                span { class: "text-sm font-medium", {label} }
                if set {
                    button { r#type: "button", class: GHOST, onclick: move |_| on_clear.call(()),
                        {t("reviewer.override.clear")}
                    }
                } else {
                    button { r#type: "button", class: GHOST, onclick: move |_| on_override.call(()),
                        {t("reviewer.override.change")}
                    }
                }
            }
            p { class: SMALL, {tf("reviewer.override.inherits", &[("value", &inherited)])} }
            if set {
                {children}
            }
        }
    }
}

#[component]
fn OverrideCard(
    draft: Signal<ReviewerConfig>,
    index: usize,
    inherited: ReviewDefaults,
    catalog: ModelCatalog,
) -> Element {
    let mut draft = draft;
    let Some(change) = draft().overrides.get(index).cloned() else {
        return rsx! {};
    };
    let mut edit = move |f: &dyn Fn(&mut ReviewOverride)| {
        if let Some(o) = draft.write().overrides.get_mut(index) {
            f(o);
        }
    };
    let start_model = inherited.model.clone().or(catalog.default.clone());
    let gate_value = GATES
        .iter()
        .find(|(g, ..)| Some(*g) == change.gate)
        .map_or("high", |(_, v, _)| *v);
    let style_value = STYLES
        .iter()
        .find(|(s, ..)| Some(*s) == change.style)
        .map_or("balanced", |(_, v, _)| *v);
    let changed = overridden(&change);
    let summary = tn(
        "reviewer.override.count",
        changed as i64,
        &[("count", &count(changed as u64))],
    );
    rsx! {
        section { "aria-label": "{change.repo}", class: "flex flex-col gap-2 rounded-md border p-3",
            div { class: "flex items-center justify-between gap-2",
                div {
                    p { class: "font-mono text-sm", {change.repo.clone()} }
                    p { class: SMALL, {summary} }
                }
                button {
                    r#type: "button",
                    class: GHOST,
                    onclick: move |_| {
                        let mut config = draft.write();
                        if index < config.overrides.len() {
                            config.overrides.remove(index);
                        }
                    },
                    {t("reviewer.override.remove")}
                }
            }
            if start_model.is_some() || change.model.is_some() {
                FieldRow {
                    label: t("reviewer.config.model"),
                    inherited: model_text(inherited.model.as_ref()),
                    set: change.model.is_some(),
                    on_override: {
                        let start = start_model.clone();
                        move |_| edit(&|o| o.model = start.clone())
                    },
                    on_clear: move |_| edit(&|o| o.model = None),
                    if let Some(model) = change.model.clone() {
                        ModelFields {
                            catalog: catalog.clone(),
                            value: model,
                            onchange: move |m: SessionModel| edit(&|o| o.model = Some(m.clone())),
                        }
                    }
                }
            }
            FieldRow {
                label: t("reviewer.config.gate"),
                inherited: gate_text(inherited.gate),
                set: change.gate.is_some(),
                on_override: {
                    let gate = inherited.gate;
                    move |_| edit(&|o| o.gate = Some(gate))
                },
                on_clear: move |_| edit(&|o| o.gate = None),
                select {
                    class: "{SELECT} w-56",
                    value: gate_value,
                    onchange: move |e| {
                        if let Some((g, ..)) = GATES.iter().find(|(_, v, _)| *v == e.value()) {
                            edit(&|o| o.gate = Some(*g));
                        }
                    },
                    for (_ , value , key) in GATES {
                        option { value, selected: value == gate_value, {t(key)} }
                    }
                }
            }
            FieldRow {
                label: t("reviewer.config.style"),
                inherited: style_text(inherited.style),
                set: change.style.is_some(),
                on_override: {
                    let style = inherited.style;
                    move |_| edit(&|o| o.style = Some(style))
                },
                on_clear: move |_| edit(&|o| o.style = None),
                select {
                    class: "{SELECT} w-56",
                    value: style_value,
                    onchange: move |e| {
                        if let Some((s, ..)) = STYLES.iter().find(|(_, v, _)| *v == e.value()) {
                            edit(&|o| o.style = Some(*s));
                        }
                    },
                    for (_ , value , key) in STYLES {
                        option { value, selected: value == style_value, {t(key)} }
                    }
                }
            }
            BoolRow {
                label: t("reviewer.config.reviewMd"),
                inherited: inherited.use_review_md,
                value: change.use_review_md,
                onchange: move |v: Option<bool>| edit(&|o| o.use_review_md = v),
            }
            BoolRow {
                label: t("reviewer.config.skipBots"),
                inherited: inherited.skip_bot_prs,
                value: change.skip_bot_prs,
                onchange: move |v: Option<bool>| edit(&|o| o.skip_bot_prs = v),
            }
            BoolRow {
                label: t("reviewer.config.resolveFixed"),
                inherited: inherited.resolve_fixed_threads,
                value: change.resolve_fixed_threads,
                onchange: move |v: Option<bool>| edit(&|o| o.resolve_fixed_threads = v),
            }
            ListRow {
                label: t("reviewer.config.guidelines"),
                inherited: inherited.guideline_repos.clone(),
                value: change.guideline_repos.clone(),
                onchange: move |v: Option<Vec<String>>| edit(&|o| o.guideline_repos = v.clone()),
            }
            ListRow {
                label: t("reviewer.config.focus"),
                inherited: inherited.focus_areas.clone(),
                value: change.focus_areas.clone(),
                onchange: move |v: Option<Vec<String>>| edit(&|o| o.focus_areas = v.clone()),
            }
            ListRow {
                label: t("reviewer.config.skipped"),
                inherited: inherited.skipped_branches.clone(),
                value: change.skipped_branches.clone(),
                onchange: move |v: Option<Vec<String>>| edit(&|o| o.skipped_branches = v.clone()),
            }
        }
    }
}

#[component]
fn BoolRow(
    label: String,
    inherited: bool,
    value: Option<bool>,
    onchange: EventHandler<Option<bool>>,
) -> Element {
    rsx! {
        FieldRow {
            label: label.clone(),
            inherited: on_off(inherited),
            set: value.is_some(),
            on_override: move |_| onchange.call(Some(inherited)),
            on_clear: move |_| onchange.call(None),
            label { class: "flex items-center gap-2 text-sm",
                input {
                    r#type: "checkbox",
                    checked: value.unwrap_or(inherited),
                    onchange: move |e| onchange.call(Some(e.checked())),
                }
                {on_off(value.unwrap_or(inherited))}
            }
        }
    }
}

#[component]
fn ListRow(
    label: String,
    inherited: Vec<String>,
    value: Option<Vec<String>>,
    onchange: EventHandler<Option<Vec<String>>>,
) -> Element {
    let shown = value.clone().unwrap_or_default().join(", ");
    rsx! {
        FieldRow {
            label: label.clone(),
            inherited: list_text(&inherited),
            set: value.is_some(),
            on_override: {
                let inherited = inherited.clone();
                move |_| onchange.call(Some(inherited.clone()))
            },
            on_clear: move |_| onchange.call(None),
            input {
                class: INPUT,
                "aria-label": label,
                value: "{shown}",
                onchange: move |e| onchange.call(Some(commas(&e.value()))),
            }
            p { class: SMALL, {t("reviewer.override.listHint")} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::ReasoningEffort;

    #[test]
    fn an_override_counts_the_fields_it_sets() {
        let mut change = ReviewOverride {
            repo: "acme/web".into(),
            ..Default::default()
        };
        assert_eq!(overridden(&change), 0);
        change.gate = Some(ReviewGate::Low);
        change.focus_areas = Some(Vec::new());
        assert_eq!(overridden(&change), 2);
    }

    #[test]
    fn inherited_values_read_as_words() {
        assert_eq!(model_text(None), t("reviewer.override.defaultModel"));
        let model = SessionModel {
            provider: "anthropic".into(),
            model: "claude".into(),
            effort: ReasoningEffort::Low,
        };
        assert!(model_text(Some(&model)).contains("claude"));
        assert_eq!(list_text(&[]), t("reviewer.override.none"));
        assert_eq!(list_text(&["a".into(), "b".into()]), "a, b");
        assert_eq!(gate_text(ReviewGate::Off), t("reviewer.gate.off"));
    }
}
