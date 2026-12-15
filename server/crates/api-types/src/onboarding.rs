//! The first-run guide (PRD §6.2 Onboarding).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Something this machine needs before the agent can work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PrerequisiteKind {
    /// The `git` command, which projects and git actions use.
    Git,
    /// The command sandbox the agent's shell commands run in.
    Sandbox,
}

/// One prerequisite and whether this machine meets it
/// (`GET /api/prerequisites`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Prerequisite {
    pub kind: PrerequisiteKind,
    pub ok: bool,
    /// What was found when it is met, such as git's version; otherwise
    /// what is wrong and how to fix it.
    pub detail: String,
}
