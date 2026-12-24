//! Toolsets (PRD 2.0 §9, #526): named groups of tools a bot or a session
//! turns on.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A toolset the agent can offer (`GET /api/toolsets`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Toolset {
    /// `files`, `shell` and the other built-in ids, or `mcp:<server>`,
    /// `plugin:<id>` and `rpc:<bridge>`.
    pub id: String,
    pub name: String,
    pub description: String,
    /// `built_in`, `mcp`, `plugin` or `rpc`.
    pub kind: String,
    /// False for `core`, which is always on.
    pub optional: bool,
    /// The names of its tools.
    pub tools: Vec<String>,
}

/// The toolsets a session or a bot has turned on
/// (`GET`/`PUT /api/sessions/{id}/toolsets`, `/api/bots/{id}/toolsets`).
/// `None` turns every toolset on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ToolsetChoice {
    #[serde(default)]
    pub toolsets: Option<Vec<String>>,
}
