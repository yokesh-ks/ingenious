//! Model Selector (Issue #445): one compact menu of every configured
//! model, grouped by provider, and the reasoning effort when the model
//! has one. Modelled on ai-elements' ModelSelector.

use dioxus::prelude::*;
use protocol::types::{ModelCatalog, ReasoningEffort, SessionModel};

use crate::i18n::t;
use crate::settings::models::{effort_label, fit_effort};

const SELECT: &str = "h-7 max-w-48 truncate rounded-md bg-transparent px-1.5 text-xs text-muted-foreground hover:bg-accent hover:text-foreground disabled:opacity-50";

/// The `provider/model` value an option carries.
fn key(provider: &str, model: &str) -> String {
    format!("{provider}\u{1f}{model}")
}

/// The choice an option's value names, keeping an effort the new model
/// accepts.
pub fn choose(catalog: &ModelCatalog, value: &str, current: &SessionModel) -> Option<SessionModel> {
    let (provider, model) = value.split_once('\u{1f}')?;
    let found = catalog
        .providers
        .iter()
        .find(|p| p.id == provider)?
        .models
        .iter()
        .find(|m| m.id == model)?;
    Some(SessionModel {
        provider: provider.to_owned(),
        model: model.to_owned(),
        effort: fit_effort(found, current.effort),
    })
}

/// The menus. `disabled` while a turn runs, since the model can only
/// change between turns.
#[component]
pub fn ModelSelector(
    catalog: ModelCatalog,
    value: SessionModel,
    onchange: EventHandler<SessionModel>,
    #[props(default)] disabled: bool,
) -> Element {
    let efforts = catalog
        .providers
        .iter()
        .find(|p| p.id == value.provider)
        .and_then(|p| p.models.iter().find(|m| m.id == value.model))
        .map(|m| m.efforts.clone())
        .unwrap_or_default();
    let for_model = (catalog.clone(), value.clone());
    let for_effort = value.clone();
    let selected = key(&value.provider, &value.model);
    rsx! {
        span { "data-slot": "model-selector", class: "inline-flex items-center",
            select {
                class: SELECT,
                aria_label: t("common.model"),
                disabled,
                onchange: move |e| {
                    if let Some(next) = choose(&for_model.0, &e.value(), &for_model.1) {
                        onchange.call(next);
                    }
                },
                for p in catalog.providers.iter() {
                    optgroup { key: "{p.id}", label: "{p.name}",
                        for m in p.models.iter() {
                            option {
                                key: "{m.id}",
                                value: key(&p.id, &m.id),
                                selected: key(&p.id, &m.id) == selected,
                                "{m.name}"
                            }
                        }
                    }
                }
            }
            if !efforts.is_empty() {
                select {
                    class: SELECT,
                    aria_label: t("sandbox.modelFields.reasoningEffort"),
                    disabled,
                    onchange: move |e| {
                        let chosen = e.value();
                        if let Some(effort) = ReasoningEffort::ALL.into_iter().find(|f| f.as_str() == chosen) {
                            onchange.call(SessionModel { effort, ..for_effort.clone() });
                        }
                    },
                    for effort in efforts.iter().copied() {
                        option {
                            key: "{effort.as_str()}",
                            value: "{effort.as_str()}",
                            selected: effort == value.effort,
                            {effort_label(effort)}
                        }
                    }
                }
            }
        }
    }
}

/// Two providers' worth of models, for the gallery and tests.
pub fn sample_catalog() -> ModelCatalog {
    use protocol::types::{ModelOption, ProviderOption};
    let model = |id: &str, name: &str, efforts: Vec<ReasoningEffort>| ModelOption {
        id: id.into(),
        name: name.into(),
        efforts,
        details: Default::default(),
    };
    ModelCatalog {
        providers: vec![
            ProviderOption {
                id: "anthropic".into(),
                name: "Anthropic".into(),
                models: vec![
                    model("big", "Big model", ReasoningEffort::ALL.to_vec()),
                    model("small", "Small model", Vec::new()),
                ],
            },
            ProviderOption {
                id: "local".into(),
                name: "Local".into(),
                models: vec![model("llama", "Llama", Vec::new())],
            },
        ],
        default: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn current() -> SessionModel {
        SessionModel {
            provider: "anthropic".into(),
            model: "big".into(),
            effort: ReasoningEffort::High,
        }
    }

    #[test]
    fn picking_a_model_keeps_an_effort_it_accepts() {
        let catalog = sample_catalog();
        let next = choose(&catalog, &key("anthropic", "small"), &current()).unwrap();
        assert_eq!(
            (next.provider.as_str(), next.model.as_str()),
            ("anthropic", "small")
        );
        let same = choose(&catalog, &key("anthropic", "big"), &current()).unwrap();
        assert_eq!(same.effort, ReasoningEffort::High);
        assert!(choose(&catalog, &key("nope", "big"), &current()).is_none());
    }

    #[test]
    fn models_are_grouped_by_provider_with_the_effort_menu_for_the_pick() {
        let mut dom = VirtualDom::new(|| {
            rsx! { ModelSelector { catalog: sample_catalog(), value: current(), onchange: |_| {} } }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(r#"<optgroup label="Anthropic""#), "{html}");
        assert!(html.contains(r#"<optgroup label="Local""#), "{html}");
        assert!(
            html.contains(&t("sandbox.modelFields.reasoningEffort")),
            "{html}"
        );
    }

    #[test]
    fn a_model_without_efforts_shows_no_effort_menu() {
        let mut dom = VirtualDom::new(|| {
            let small = SessionModel {
                model: "small".into(),
                ..current()
            };
            rsx! { ModelSelector { catalog: sample_catalog(), value: small, onchange: |_| {} } }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            !html.contains(&t("sandbox.modelFields.reasoningEffort")),
            "{html}"
        );
    }
}
