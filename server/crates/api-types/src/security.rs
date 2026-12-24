//! Security Hub (PRD 2.0 §13): scans, the findings and threats they raise,
//! and the Overview's counts (#545).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Open findings or threats by severity.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SeverityCounts {
    #[ts(type = "number")]
    pub critical: i64,
    #[ts(type = "number")]
    pub high: i64,
    #[ts(type = "number")]
    pub medium: i64,
    #[ts(type = "number")]
    pub low: i64,
    #[ts(type = "number")]
    pub info: i64,
}

impl SeverityCounts {
    pub fn total(&self) -> i64 {
        self.critical + self.high + self.medium + self.low + self.info
    }
}

/// `GET /api/security/overview`: what the Security Hub's Overview shows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecurityOverview {
    /// Open findings.
    pub findings: SeverityCounts,
    /// Open threats.
    pub threats: SeverityCounts,
    /// Scans run so far.
    #[ts(type = "number")]
    pub scans: i64,
    /// Scans queued or running.
    #[ts(type = "number")]
    pub running: i64,
    /// When the latest scan started, in milliseconds.
    #[ts(type = "number | null")]
    pub last_scan_at: Option<i64>,
}

/// `POST /api/security/scans`: what to scan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StartSecurityScan {
    /// The repository (project) to scan.
    pub project_id: String,
    /// The branch to scan; the working copy as it stands when empty.
    #[serde(default)]
    pub branch: Option<String>,
    /// The scan type, e.g. `dependencies`.
    pub kind: String,
}

/// A scan, as the Scans list shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecurityScan {
    pub id: String,
    /// The repository's folder.
    pub repo: String,
    pub branch: Option<String>,
    pub kind: String,
    /// `queued`, `running`, `done` or `failed`.
    pub state: String,
    /// The session the scan made in its repository.
    pub session_id: Option<String>,
    /// Findings it reported.
    #[ts(type = "number")]
    pub findings: i64,
    /// Why it failed, or what it skipped.
    pub error: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub started_at: Option<i64>,
    #[ts(type = "number | null")]
    pub finished_at: Option<i64>,
}

/// A finding in the one model every scanner reports into.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecurityFinding {
    pub id: String,
    /// `finding` or `threat`.
    pub kind: String,
    pub scan_id: Option<String>,
    pub repo: String,
    pub scanner: String,
    /// `critical`, `high`, `medium`, `low` or `info`.
    pub severity: String,
    pub title: String,
    pub detail: String,
    pub package: Option<String>,
    pub version: Option<String>,
    pub advisory: Option<String>,
    /// What to upgrade to, when a fix is known.
    pub fix: Option<String>,
    pub path: Option<String>,
    #[ts(type = "number | null")]
    pub line: Option<i64>,
    /// `open`, `dismissed`, `false_positive` or `fixed`.
    pub status: String,
    /// Why it was dismissed or marked a false positive.
    pub status_reason: Option<String>,
    /// When its status last changed.
    #[ts(type = "number | null")]
    pub status_at: Option<i64>,
    /// The work item that tracks its fix.
    pub work_item_id: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
}

/// `PUT /api/security/findings/{id}/status`: reopens a finding, or
/// dismisses it or marks it a false positive, which needs a reason.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetFindingStatus {
    /// `open`, `dismissed` or `false_positive`.
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
}

/// `POST /api/security/findings/{id}/work-item`: links a work item to a
/// finding, or creates one for it when none is named.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LinkFindingWorkItem {
    #[serde(default)]
    pub work_item_id: Option<String>,
}

/// A session the Security Hub started (`GET /api/security/sessions`): a
/// scan's, or one fixing a finding with the state of its pull request
/// (PRD 2.0 §13, #549).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecuritySession {
    pub session_id: String,
    /// The project the session works in, to open it.
    pub project_id: Option<String>,
    pub title: String,
    /// `scan` or `remediation`.
    pub kind: String,
    /// True while its agent is working.
    pub running: bool,
    pub scan_id: Option<String>,
    pub finding_id: Option<String>,
    pub finding_title: Option<String>,
    /// The pull request a remediation opened. Its state is the last one
    /// read from GitHub.
    pub pull_request: Option<crate::SessionPullRequest>,
    #[ts(type = "number")]
    pub created_at: i64,
}

/// An external security tool the Hub syncs findings from (`GET
/// /api/security/connections`, PRD 2.0 §13, #550).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecurityConnection {
    pub id: String,
    /// The provider's id, e.g. `osv`.
    pub provider: String,
    pub name: String,
    /// The repository it checks.
    pub project_id: String,
    /// Its API, when not the provider's own.
    pub url: Option<String>,
    /// `new`, `syncing`, `ok` or `error`.
    pub status: String,
    #[ts(type = "number | null")]
    pub last_sync_at: Option<i64>,
    pub last_error: Option<String>,
    /// Findings the last good sync reported.
    #[ts(type = "number")]
    pub findings: i64,
    /// Requests the provider allows, and how many are left, when it says.
    #[ts(type = "number | null")]
    pub rate_limit: Option<i64>,
    #[ts(type = "number | null")]
    pub rate_remaining: Option<i64>,
    /// The end of its API key, when it has one.
    pub key_hint: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
}

/// `POST /api/security/connections`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateSecurityConnection {
    pub provider: String,
    pub project_id: String,
    /// The provider's name when left out.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    /// For a provider that signs requests; kept in the secret store.
    #[serde(default)]
    pub api_key: Option<String>,
}

/// A tool a connection can use (`GET /api/security/providers`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecurityProvider {
    pub id: String,
    pub name: String,
    /// `none` or `api_key`.
    pub auth: String,
    pub default_url: String,
}

/// A red-team simulation (`GET /api/security/simulations`, PRD 2.0 §13,
/// #551). It waits for approval, then runs in a sandboxed session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecuritySimulation {
    pub id: String,
    pub project_id: String,
    pub repo: String,
    /// Scenario ids.
    pub scenarios: Vec<String>,
    /// `pending`, `rejected`, `running`, `done` or `failed`.
    pub state: String,
    pub session_id: Option<String>,
    /// Threats it logged.
    #[ts(type = "number")]
    pub threats: i64,
    pub error: Option<String>,
    #[ts(type = "number")]
    pub requested_at: i64,
    #[ts(type = "number | null")]
    pub decided_at: Option<i64>,
    #[ts(type = "number | null")]
    pub finished_at: Option<i64>,
}

/// `POST /api/security/simulations`: asks for a simulation of a
/// repository with these scenarios.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RequestSecuritySimulation {
    pub project_id: String,
    pub scenarios: Vec<String>,
}

/// A scenario a simulation can run (`GET /api/security/scenarios`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecurityScenario {
    pub id: String,
    pub title: String,
    pub brief: String,
}

/// Opens a repository's Security Bot (`POST /api/security/bot`, PRD 2.0
/// §13, #552): name the repository, or a finding to ask the bot about in
/// its chat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AskSecurityBot {
    #[serde(default)]
    pub repo: Option<String>,
    #[serde(default)]
    pub finding_id: Option<String>,
}

/// A repository's Security Bot (#552).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecurityBotEntry {
    pub repo: String,
    pub bot_id: String,
}

/// Who may ask the Security Bot (`GET /api/security/bot`, PRD 2.0 §13,
/// #553): the plan saved in settings, whether it unlocks the bot, the
/// plans to choose from, and each repository's bot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecurityBotAccess {
    pub plan: String,
    pub unlocked: bool,
    pub plans: Vec<String>,
    pub bots: Vec<SecurityBotEntry>,
}

/// Saves the plan (`PUT /api/security/plan`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetSecurityPlan {
    pub plan: String,
}
