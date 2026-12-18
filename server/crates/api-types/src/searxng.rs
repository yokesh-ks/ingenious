//! Private web search through the user's own SearXNG instance (PRD 2.0 §7,
//! issue #468): its address, and which of its engines searches use.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One search engine the SearXNG instance offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchEngine {
    pub name: String,
    /// The bang that picks it in a query, such as `go` for `!go`.
    pub shortcut: String,
    /// The SearXNG categories it answers, such as `general` or `images`.
    pub categories: Vec<String>,
    /// Whether searches use it, after the user's choice.
    pub enabled: bool,
    /// True when the user's choice differs from the instance's default.
    pub changed: bool,
}

/// `GET /api/settings/search`: the instance and its engines.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchEngines {
    /// The instance's address; `None` when none is set.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub engines: Vec<SearchEngine>,
    /// Why the engines couldn't be read, when the instance didn't answer.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// `PUT /api/settings/search`: the instance's address; empty removes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveSearchInstance {
    pub url: String,
}

/// `PUT /api/settings/search/engines/{name}`: turns one engine on or off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetSearchEngine {
    pub enabled: bool,
}
