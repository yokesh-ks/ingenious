//! Connector tools an artifact page calls through the host (PRD 2.0 §11,
//! #460).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// Body of `POST /api/artifacts/{id}/tools/call`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ArtifactToolCall {
    /// The tool's name as the agent sees it, such as `mcp__weather__now`.
    pub tool: String,
    #[serde(default)]
    #[ts(type = "unknown")]
    pub input: Value,
}

/// What an allowed call returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArtifactToolResult {
    pub output: String,
    pub is_error: bool,
}

/// A tool the user let the artifact call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArtifactToolGrant {
    pub tool: String,
    pub granted_at: i64,
}

/// One call the artifact page made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArtifactToolAudit {
    pub tool: String,
    /// `false` when it was refused because the tool was not allowed.
    pub allowed: bool,
    pub is_error: bool,
    pub created_at: i64,
}

/// `GET /api/artifacts/{id}/tools`: what the artifact may call and what it
/// called.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArtifactTools {
    pub granted: Vec<ArtifactToolGrant>,
    /// The most recent calls, newest first.
    pub calls: Vec<ArtifactToolAudit>,
}
