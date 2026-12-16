//! The details a user enters for a custom provider's model: its context
//! limit, prices and capabilities. A blank field clears that figure.

use dioxus::prelude::*;
use protocol::types::{Capability, Figure, FigureSource, FigureSourceKind, ModelDetails};

use super::models::describe_source;
use super::{INPUT, SELECT};
use crate::i18n::t;

/// The number fields: the key, its label and whether it is a price.
const NUMBERS: [(&str, &str, bool); 6] = [
    (
        "context_window",
        "settings.modelDetail.contextLimitTokens",
        false,
    ),
    (
        "max_output",
        "settings.modelDetail.maximumOutputTokens",
        false,
    ),
    (
        "input_price",
        "settings.modelDetail.inputPricePerMillionTokens",
        true,
    ),
    (
        "output_price",
        "settings.modelDetail.outputPricePerMillionTokens",
        true,
    ),
    (
        "cache_read_price",
        "settings.modelDetail.cacheReadPricePerMillion",
        true,
    ),
    (
        "cache_write_price",
        "settings.modelDetail.cacheWritePricePerMillion",
        true,
    ),
];

/// The yes or no fields: the key and its label.
const FLAGS: [(&str, &str); 3] = [
    ("tools", "settings.modelDetail.tools"),
    ("images", "settings.modelDetail.images"),
    ("reasoning", "settings.modelDetail.reasoningEffort"),
];

fn figure_mut<'a>(details: &'a mut ModelDetails, key: &str) -> &'a mut Option<Figure> {
    match key {
        "context_window" => &mut details.context_window,
        "max_output" => &mut details.max_output,
        "input_price" => &mut details.input_price,
        "output_price" => &mut details.output_price,
        "cache_read_price" => &mut details.cache_read_price,
        _ => &mut details.cache_write_price,
    }
}

fn flag_mut<'a>(details: &'a mut ModelDetails, key: &str) -> &'a mut Option<Capability> {
    match key {
        "tools" => &mut details.tools,
        "images" => &mut details.images,
        _ => &mut details.reasoning,
    }
}

/// A value the user typed; the host names it theirs and dates it on save.
fn entered() -> FigureSource {
    FigureSource {
        kind: FigureSourceKind::User,
        name: "You".into(),
        date: None,
    }
}

/// A stored figure as the form shows it: dollars for a price, else tokens.
pub fn to_text(figure: Option<&Figure>, price: bool) -> String {
    match figure {
        None => String::new(),
        Some(f) if price => {
            let dollars = f.value as f64 / 1_000_000.0;
            format!("{dollars}")
        }
        Some(f) => f.value.to_string(),
    }
}

/// What the user typed as a stored value: `Some(None)` for a blank, and
/// `None` for text that is not a valid figure.
pub fn parse(text: &str, price: bool) -> Option<Option<u64>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(None);
    }
    let number: f64 = text.parse().ok()?;
    if !number.is_finite() || number < 0.0 {
        return None;
    }
    if price {
        return Some(Some((number * 1_000_000.0).round() as u64));
    }
    (number.fract() == 0.0 && number > 0.0).then_some(Some(number as u64))
}

fn is_empty(details: &ModelDetails) -> bool {
    *details == ModelDetails::default()
}

#[component]
pub fn ModelDetailsEditor(
    #[props(into)] label: String,
    details: Option<ModelDetails>,
    onchange: EventHandler<Option<ModelDetails>>,
) -> Element {
    let current = details.unwrap_or_default();
    let start = current.clone();
    let mut texts = use_signal(move || {
        let mut start = start;
        NUMBERS
            .iter()
            .map(|(key, _, price)| to_text(figure_mut(&mut start, key).as_ref(), *price))
            .collect::<Vec<_>>()
    });
    let fields = NUMBERS.iter().enumerate().map(|(i, (key, name, price))| {
        let text = texts.read()[i].clone();
        let invalid = parse(&text, *price).is_none();
        let mut shown = current.clone();
        let note = figure_mut(&mut shown, key).as_ref().map(|f| f.source.clone());
        let current = current.clone();
        rsx! {
            label { key: "{key}", class: "flex flex-col gap-1 text-xs",
                {t(name)}
                input {
                    class: INPUT,
                    inputmode: "decimal",
                    placeholder: t("settings.modelDetailsEditor.unknown"),
                    value: "{text}",
                    aria_invalid: invalid,
                    oninput: move |e| {
                        let text = e.value();
                        texts.write()[i] = text.clone();
                        if let Some(value) = parse(&text, *price) {
                            let mut next = current.clone();
                            *figure_mut(&mut next, key) = value.map(|value| Figure { value, source: entered() });
                            onchange.call((!is_empty(&next)).then_some(next));
                        }
                    },
                }
                SourceNote { source: note }
            }
        }
    });
    let flags = FLAGS.iter().map(|(key, name)| {
        let mut shown = current.clone();
        let flag = flag_mut(&mut shown, key).clone();
        let value = match &flag {
            None => "",
            Some(c) if c.value => "yes",
            Some(_) => "no",
        };
        let current = current.clone();
        rsx! {
            label { key: "{key}", class: "flex flex-col gap-1 text-xs",
                {t(name)}
                select {
                    class: SELECT,
                    value,
                    onchange: move |e| {
                        let mut next = current.clone();
                        *flag_mut(&mut next, key) = match e.value().as_str() {
                            "" => None,
                            choice => Some(Capability { value: choice == "yes", source: entered() }),
                        };
                        onchange.call((!is_empty(&next)).then_some(next));
                    },
                    option { value: "", selected: value.is_empty(), {t("settings.modelDetailsEditor.unknown")} }
                    option { value: "yes", selected: value == "yes", {t("common.yes")} }
                    option { value: "no", selected: value == "no", {t("common.no")} }
                }
                SourceNote { source: flag.map(|f| f.source) }
            }
        }
    });
    rsx! {
        fieldset { aria_label: "{label}", class: "grid gap-2 @lg:grid-cols-2",
            {fields}
            {flags}
        }
    }
}

#[component]
fn SourceNote(source: Option<FigureSource>) -> Element {
    match source {
        Some(source) if !(source.kind == FigureSourceKind::User && source.date.is_none()) => rsx! {
            span { class: "text-muted-foreground", {describe_source(&source)} }
        },
        _ => rsx! {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_are_typed_in_dollars_and_stored_in_millionths() {
        assert_eq!(parse("0.075", true), Some(Some(75_000)));
        assert_eq!(parse(" ", true), Some(None));
        assert_eq!(parse("-1", true), None);
        assert_eq!(parse("1.5", false), None);
        assert_eq!(parse("200000", false), Some(Some(200_000)));
        let f = Figure {
            value: 3_000_000,
            source: entered(),
        };
        assert_eq!(to_text(Some(&f), true), "3");
        assert_eq!(to_text(Some(&f), false), "3000000");
    }
}
