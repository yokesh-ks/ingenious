//! Settings → Backup & Export (PRD 2.0 §15): a readable export of chats,
//! memory and settings as Markdown and JSON, with secrets redacted.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One export zip kept on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExportFile {
    pub name: String,
    /// Where it is on this machine.
    pub path: String,
    #[ts(type = "number")]
    pub size: u64,
    /// Unix milliseconds.
    #[ts(type = "number")]
    pub created_at: i64,
}

/// What an export holds, counted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExportCounts {
    pub chats: u32,
    pub projects: u32,
    pub settings: u32,
    pub secrets_redacted: u32,
}

/// The exports kept on this machine, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExportState {
    pub files: Vec<ExportFile>,
}

/// The export just made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExportResult {
    pub file: ExportFile,
    pub counts: ExportCounts,
}
