//! The model catalog that ships with Ingenious (PRD §6.1 Model details, ADR
//! 0018): context limits, prices and capabilities for the providers Ingenious
//! ships, taken from an openly licensed catalog and committed to the
//! repository. Ingenious never downloads it; `scripts/refresh-model-catalog.mjs`
//! rebuilds the file.

use std::collections::HashMap;
use std::sync::OnceLock;

use api_types::{Capability, Figure, FigureSource, FigureSourceKind, ModelDetails};
use serde::Deserialize;

/// The figures of one model as the catalog file stores them.
#[derive(Debug, Default, Deserialize)]
struct Entry {
    context_window: Option<u64>,
    max_output: Option<u64>,
    input_price: Option<u64>,
    output_price: Option<u64>,
    cache_read_price: Option<u64>,
    cache_write_price: Option<u64>,
    tools: Option<bool>,
    images: Option<bool>,
    reasoning: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct File {
    source: String,
    date: String,
    /// Provider id → model id → figures.
    models: HashMap<String, HashMap<String, Entry>>,
}

fn file() -> &'static File {
    static FILE: OnceLock<File> = OnceLock::new();
    FILE.get_or_init(|| {
        serde_json::from_str(include_str!("../catalog/models.json"))
            .expect("the shipped model catalog is valid")
    })
}

/// The catalog's name and the day it was taken.
pub fn source() -> FigureSource {
    let file = file();
    FigureSource {
        kind: FigureSourceKind::Catalog,
        name: file.source.clone(),
        date: Some(file.date.clone()),
    }
}

/// What the catalog knows about `model` of `provider`; empty when it does not
/// list the model.
pub fn details(provider: &str, model: &str) -> ModelDetails {
    let Some(entry) = file().models.get(provider).and_then(|m| m.get(model)) else {
        return ModelDetails::default();
    };
    let source = source();
    let figure = |value: Option<u64>| {
        value.map(|value| Figure {
            value,
            source: source.clone(),
        })
    };
    let capability = |value: Option<bool>| {
        value.map(|value| Capability {
            value,
            source: source.clone(),
        })
    };
    ModelDetails {
        context_window: figure(entry.context_window),
        max_output: figure(entry.max_output),
        input_price: figure(entry.input_price),
        output_price: figure(entry.output_price),
        cache_read_price: figure(entry.cache_read_price),
        cache_write_price: figure(entry.cache_write_price),
        tools: capability(entry.tools),
        images: capability(entry.images),
        reasoning: capability(entry.reasoning),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::openai_compat::PROVIDERS;

    #[test]
    fn the_shipped_file_parses_and_is_dated() {
        let source = source();
        assert_eq!(source.kind, FigureSourceKind::Catalog);
        let date = source.date.unwrap();
        assert_eq!(date.len(), 10, "{date} is YYYY-MM-DD");
    }

    #[test]
    fn a_listed_model_has_its_figures_with_the_catalog_as_source() {
        let details = details("anthropic", crate::anthropic::DEFAULT_MODEL);
        let input = details.input_price.expect("a price for the default model");
        assert!(input.value > 0);
        assert_eq!(input.source, source());
        assert!(details.context_window.is_some());
        assert!(details.output_price.is_some());
    }

    #[test]
    fn a_model_the_catalog_does_not_list_has_no_figures() {
        assert_eq!(
            details("anthropic", "no-such-model"),
            ModelDetails::default()
        );
        assert_eq!(details("no-such-provider", "x"), ModelDetails::default());
    }

    #[test]
    fn every_shipped_provider_has_a_section() {
        let ids = PROVIDERS.iter().map(|p| p.id).chain(["anthropic"]);
        for id in ids {
            assert!(
                file().models.contains_key(id),
                "no catalog section for {id}"
            );
        }
    }
}
