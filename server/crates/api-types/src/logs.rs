//! The host's own log, as Settings → Diagnostics reads it (PRD 2.0 §21,
//! issue #574).

use serde::{Deserialize, Serialize};

/// One line of the host's log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    /// RFC 3339 time the line was written.
    pub ts: String,
    /// `ERROR`, `WARN`, `INFO`, `DEBUG` or `TRACE`.
    pub level: String,
    /// The Rust module that wrote it, like `services::agent`.
    pub target: String,
    pub message: String,
    /// The line's other fields, secrets already redacted.
    #[serde(default)]
    pub fields: serde_json::Map<String, serde_json::Value>,
}

/// `GET /api/logs`: the newest lines that pass the filters, newest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogPage {
    pub entries: Vec<LogEntry>,
    /// The modules (first path segment) in the current log file, sorted,
    /// for the module filter.
    pub modules: Vec<String>,
    /// The folder the log files are in.
    pub dir: String,
    /// More lines matched than `limit`.
    pub truncated: bool,
}
