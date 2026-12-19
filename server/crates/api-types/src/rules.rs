//! Settings → Rules & Memory (PRD 2.0 §15): the user's global rules,
//! personal preferences, each repository's own `AGENTS.md`, and the memory
//! controls.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One instructions file and whether sessions use it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RuleText {
    pub text: String,
    pub enabled: bool,
    /// Where the file is on this machine.
    pub path: String,
}

/// A repository's own `AGENTS.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProjectRules {
    pub project_id: String,
    pub name: String,
    /// Where the file is on this machine.
    pub path: String,
    /// Empty when the repository has no `AGENTS.md` yet.
    pub text: String,
    pub enabled: bool,
}

/// How the agent keeps memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MemorySettings {
    /// Whether the agent suggests keeping a lasting preference.
    pub nudges: bool,
    /// How many days memory entries are kept, 1 to 3650.
    pub retention_days: u32,
}

/// When the agent shows what imports a file before editing it (#510).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ImpactSettings {
    /// Editing a file imported by more files than this first lists them;
    /// 0 turns the check off.
    pub threshold: u32,
}

/// The Rules & Memory page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RulesSettings {
    pub global: RuleText,
    pub preferences: RuleText,
    /// Recently opened repositories, newest first.
    pub projects: Vec<ProjectRules>,
    pub memory: MemorySettings,
    pub impact: ImpactSettings,
}

/// New text for an instructions file, and whether sessions use it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveRule {
    pub text: String,
    pub enabled: bool,
}

/// Something the agent keeps between sessions (#508).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MemoryEntry {
    pub id: String,
    pub text: String,
    /// The session that saved it; `None` when the user added it.
    #[ts(type = "string | null")]
    pub session_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Body of `POST /api/settings/memory/entries` and of `PUT` on one entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveMemoryEntry {
    pub text: String,
}
