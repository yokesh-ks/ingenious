//! Widgets above an answer (PRD 2.0 §7, #469): a calculation, the weather
//! or a stock price, as a typed result of the agent's `widget` tool.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the `widget` tool shows, in its result's `meta.widget`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Widget {
    /// A calculation, worked out on this machine.
    Calculator { expression: String, result: String },
    /// The weather now. `condition` is one of `clear`, `cloudy`, `fog`,
    /// `drizzle`, `rain`, `snow`, `showers`, `thunderstorm` or `unknown`.
    Weather {
        location: String,
        temperature_c: f64,
        condition: String,
    },
    /// A stock's latest price.
    Stock {
        symbol: String,
        price: f64,
        change_percent: Option<f64>,
    },
    /// No provider is set for `widget` (`weather` or `stock`).
    Unavailable { widget: String },
}

/// Where weather and stock widgets get their data
/// (`GET /api/settings/widgets`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WidgetSettings {
    /// Whether weather comes from Open-Meteo, which needs no key.
    pub weather: bool,
    /// The end of the saved Alpha Vantage key for stock prices, when one
    /// is saved.
    pub stock_key_hint: Option<String>,
}

/// A change to the widget settings (`PUT /api/settings/widgets`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveWidgetSettings {
    pub weather: bool,
    /// A new Alpha Vantage key; an empty one removes the saved key, and
    /// none keeps it.
    #[serde(default)]
    pub stock_api_key: Option<String>,
}
