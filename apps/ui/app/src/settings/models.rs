//! Provider, model and effort pickers with the chosen model's figures,
//! shared by Session defaults and the composer's model menu.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    Capability, Figure, FigureSource, FigureSourceKind, ModelCatalog, ModelDetails, ModelOption,
    ReasoningEffort, SessionModel,
};

use super::SELECT;
use crate::i18n::{count, money, number, t, tf};

/// A reasoning effort as the user reads it.
pub fn effort_label(effort: ReasoningEffort) -> String {
    t(match effort {
        ReasoningEffort::Low => "lib.models.effortLow",
        ReasoningEffort::Medium => "lib.models.effortMedium",
        ReasoningEffort::High => "lib.models.effortHigh",
        ReasoningEffort::Xhigh => "lib.models.effortExtraHigh",
        ReasoningEffort::Max => "lib.models.effortMax",
    })
}

/// The effort to use when moving to `model`: the current one if offered,
/// else high, else the model's first. A model with no effort keeps it.
pub fn fit_effort(model: &ModelOption, effort: ReasoningEffort) -> ReasoningEffort {
    if model.efforts.is_empty() || model.efforts.contains(&effort) {
        effort
    } else if model.efforts.contains(&ReasoningEffort::High) {
        ReasoningEffort::High
    } else {
        model.efforts[0]
    }
}

/// A token count such as a context limit.
pub fn token_count(figure: Option<&Figure>) -> String {
    match figure {
        Some(figure) => tf("lib.models.tokens", &[("count", &count(figure.value))]),
        None => t("lib.models.unknown"),
    }
}

/// A price per million tokens, stored in millionths of a dollar.
pub fn price(figure: Option<&Figure>) -> String {
    match figure {
        None => t("lib.models.unknown"),
        Some(figure) if figure.value == 0 => t("lib.models.free"),
        Some(figure) => {
            let dollars = figure.value as f64 / 1_000_000.0;
            if figure.value % 10_000 == 0 {
                money(dollars, "USD")
            } else {
                tf("lib.models.dollars", &[("amount", &number(dollars, 6))])
            }
        }
    }
}

/// Whether a model supports something.
pub fn capability(value: Option<&Capability>) -> String {
    match value {
        None => t("lib.models.unknown"),
        Some(c) if c.value => t("common.yes"),
        Some(_) => t("common.no"),
    }
}

/// A figure's source: its name and, when known, its date.
pub fn describe_source(source: &FigureSource) -> String {
    let name = match source.kind {
        FigureSourceKind::User => t("lib.models.enteredByYou"),
        _ => source.name.clone(),
    };
    match &source.date {
        Some(date) => tf("lib.models.sourceDate", &[("name", &name), ("date", date)]),
        None => name,
    }
}

/// The distinct sources of some figures, in order.
pub fn sources_of(sources: &[Option<&FigureSource>]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for source in sources.iter().flatten() {
        let said = describe_source(source);
        if !seen.contains(&said) {
            seen.push(said);
        }
    }
    seen
}

/// Provider, model and effort pickers. Changing the provider picks its
/// first model, and each model offers only its own efforts.
#[component]
pub fn ModelFields(
    catalog: ModelCatalog,
    value: SessionModel,
    onchange: EventHandler<SessionModel>,
) -> Element {
    let provider = catalog
        .providers
        .iter()
        .find(|p| p.id == value.provider)
        .cloned();
    let model = provider
        .as_ref()
        .and_then(|p| p.models.iter().find(|m| m.id == value.model))
        .cloned();
    let providers = catalog.providers.clone();
    let for_provider = value.clone();
    let for_model = value.clone();
    let for_effort = value.clone();
    let models = provider.clone().map(|p| p.models).unwrap_or_default();
    let efforts = model
        .as_ref()
        .map(|m| m.efforts.clone())
        .unwrap_or_default();

    rsx! {
        label { class: "flex flex-col gap-1 text-sm",
            {t("sandbox.modelFields.provider")}
            select {
                class: SELECT,
                value: "{value.provider}",
                onchange: move |e| {
                    let id = e.value();
                    let first = providers.iter().find(|p| p.id == id).and_then(|p| p.models.first());
                    onchange.call(SessionModel {
                        provider: id.clone(),
                        model: first.map(|m| m.id.clone()).unwrap_or_default(),
                        effort: first.map(|m| fit_effort(m, for_provider.effort)).unwrap_or(for_provider.effort),
                    });
                },
                for p in catalog.providers.iter() {
                    option { key: "{p.id}", value: "{p.id}", selected: p.id == value.provider, "{p.name}" }
                }
            }
        }
        label { class: "flex flex-col gap-1 text-sm",
            {t("common.model")}
            select {
                class: SELECT,
                value: "{value.model}",
                onchange: move |e| {
                    let id = e.value();
                    let next = models.iter().find(|m| m.id == id);
                    onchange.call(SessionModel {
                        model: id.clone(),
                        effort: next.map(|m| fit_effort(m, for_model.effort)).unwrap_or(for_model.effort),
                        ..for_model.clone()
                    });
                },
                for m in provider.iter().flat_map(|p| p.models.iter()) {
                    option { key: "{m.id}", value: "{m.id}", selected: m.id == value.model, "{m.name}" }
                }
            }
        }
        if let Some(model) = model.clone() {
            ModelDetailsPanel { details: model.details }
        }
        if !efforts.is_empty() {
            label { class: "flex flex-col gap-1 text-sm",
                {t("sandbox.modelFields.reasoningEffort")}
                select {
                    class: SELECT,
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

/// A model's context limit and prices with their sources, and a folded
/// Advanced part for the rest.
#[component]
pub fn ModelDetailsPanel(details: ModelDetails) -> Element {
    let mut open = use_signal(|| false);
    let d = &details;
    let key = sources_of(&[
        d.context_window.as_ref().map(|f| &f.source),
        d.input_price.as_ref().map(|f| &f.source),
        d.output_price.as_ref().map(|f| &f.source),
    ]);
    let advanced = sources_of(&[
        d.max_output.as_ref().map(|f| &f.source),
        d.cache_read_price.as_ref().map(|f| &f.source),
        d.cache_write_price.as_ref().map(|f| &f.source),
        d.tools.as_ref().map(|c| &c.source),
        d.images.as_ref().map(|c| &c.source),
        d.reasoning.as_ref().map(|c| &c.source),
    ]);
    rsx! {
        section { aria_label: t("sandbox.modelDetailsPanel.modelDetails"), class: "flex flex-col gap-1 text-xs",
            dl { class: "grid grid-cols-3 gap-2",
                Item { label: t("sandbox.modelDetailsPanel.context"), value: token_count(d.context_window.as_ref()) }
                Item { label: t("sandbox.modelDetailsPanel.input"), value: price(d.input_price.as_ref()) }
                Item { label: t("sandbox.modelDetailsPanel.output"), value: price(d.output_price.as_ref()) }
            }
            Sources { sources: key }
            button {
                r#type: "button",
                class: "flex w-fit items-center gap-1 rounded-sm text-muted-foreground hover:text-foreground",
                aria_expanded: "{open()}",
                onclick: move |_| open.set(!open()),
                Icon { icon: IconType::ChevronRight, class: if open() { "size-3 rotate-90" } else { "size-3" } }
                {t("sandbox.modelDetailsPanel.advanced")}
            }
            if open() {
                dl { class: "grid grid-cols-3 gap-2",
                    Item { label: t("sandbox.modelDetailsPanel.maxOutput"), value: token_count(d.max_output.as_ref()) }
                    Item { label: t("sandbox.modelDetailsPanel.cacheRead"), value: price(d.cache_read_price.as_ref()) }
                    Item { label: t("sandbox.modelDetailsPanel.cacheWrite"), value: price(d.cache_write_price.as_ref()) }
                    Item { label: t("sandbox.modelDetailsPanel.tools"), value: capability(d.tools.as_ref()) }
                    Item { label: t("sandbox.modelDetailsPanel.images"), value: capability(d.images.as_ref()) }
                    Item { label: t("sandbox.modelDetailsPanel.reasoningEffort"), value: capability(d.reasoning.as_ref()) }
                }
                Sources { sources: advanced }
            }
        }
    }
}

#[component]
fn Sources(sources: Vec<String>) -> Element {
    let said = if sources.is_empty() {
        t("sandbox.modelDetailsPanel.noSourceHasTheseFigures")
    } else {
        tf(
            "sandbox.modelDetailsPanel.source",
            &[("sources", &sources.join("; "))],
        )
    };
    let text = format!(
        "{} {said}",
        t("sandbox.modelDetailsPanel.pricesPerMillionTokens")
    );
    rsx! {
        p { class: "text-muted-foreground", "{text}" }
    }
}

#[component]
fn Item(label: String, value: String) -> Element {
    rsx! {
        div { class: "flex flex-col",
            dt { class: "text-muted-foreground", "{label}" }
            dd { class: "font-medium tabular-nums", "{value}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(kind: FigureSourceKind, name: &str, date: Option<&str>) -> FigureSource {
        FigureSource {
            kind,
            name: name.into(),
            date: date.map(str::to_owned),
        }
    }

    fn model(efforts: Vec<ReasoningEffort>) -> ModelOption {
        ModelOption {
            id: "m".into(),
            name: "M".into(),
            efforts,
            details: ModelDetails::default(),
        }
    }

    #[test]
    fn moving_model_keeps_an_offered_effort_or_falls_back() {
        use ReasoningEffort::*;
        assert_eq!(fit_effort(&model(vec![Low, High]), Low), Low);
        assert_eq!(fit_effort(&model(vec![Low, High]), Max), High);
        assert_eq!(fit_effort(&model(vec![Medium, Max]), Low), Medium);
        assert_eq!(fit_effort(&model(vec![]), Xhigh), Xhigh);
    }

    #[test]
    fn figures_read_as_tokens_prices_and_answers() {
        let src = source(FigureSourceKind::Catalog, "models.dev", None);
        let fig = |value| Figure {
            value,
            source: src.clone(),
        };
        assert_eq!(token_count(Some(&fig(200_000))), "200,000 tokens");
        assert_eq!(token_count(None), "Unknown");
        assert_eq!(price(Some(&fig(3_000_000))), "$3.00");
        assert_eq!(price(Some(&fig(75_000))), "$0.075");
        assert_eq!(price(Some(&fig(0))), "Free");
        let yes = Capability {
            value: true,
            source: src.clone(),
        };
        assert_eq!(capability(Some(&yes)), "Yes");
    }

    #[test]
    fn sources_are_named_once_in_order() {
        let a = source(FigureSourceKind::Catalog, "models.dev", Some("2026-12-01"));
        let you = source(FigureSourceKind::User, "", None);
        let said = sources_of(&[Some(&a), None, Some(&you), Some(&a)]);
        assert_eq!(said, vec!["models.dev, 2026-12-01", "Entered by you"]);
    }
}
