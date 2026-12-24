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

/// The first-run checklist (`GET /api/onboarding/checklist`, #608): what a
/// new user has done so far.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FirstRunChecklist {
    /// A model provider can serve a session.
    pub provider: bool,
    /// A project is open.
    pub project: bool,
    /// A chat was started.
    pub chat: bool,
    /// A session was started in a project.
    pub session: bool,
}

impl FirstRunChecklist {
    /// True once every item is done.
    pub fn complete(&self) -> bool {
        self.provider && self.project && self.chat && self.session
    }
}

/// One step of a playbook (#610): a prompt the agent runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlaybookStep {
    pub title: String,
    /// What the agent is asked to do.
    pub prompt: String,
    /// True when the step needs the user's approval before it runs.
    pub risky: bool,
}

/// A playbook: a Markdown file with front matter and steps the agent runs
/// in order (#610).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Playbook {
    /// Lowercase letters, digits and hyphens; unique in a gallery.
    pub name: String,
    pub title: String,
    pub description: String,
    #[ts(type = "number")]
    pub version: i64,
    pub tags: Vec<String>,
    /// The text before the first step.
    pub overview: String,
    pub steps: Vec<PlaybookStep>,
}

/// Something wrong with a playbook file, at a line counted from 1, or 0
/// for the file as a whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlaybookProblem {
    #[ts(type = "number")]
    pub line: i64,
    pub message: String,
}

/// Body of `POST /api/playbooks/validate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ValidatePlaybook {
    pub text: String,
}

/// What `POST /api/playbooks/validate` found: the playbook, or its
/// problems.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlaybookCheck {
    pub playbook: Option<Playbook>,
    pub problems: Vec<PlaybookProblem>,
}

/// One step of a playbook run (#611). `status` is pending, approved,
/// waiting, running, done, skipped or failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlaybookRunStep {
    pub title: String,
    pub risky: bool,
    pub status: String,
}

/// A playbook run step by step in one project session (#611). `status` is
/// running, waiting (for approval of a risky step), paused, failed or done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlaybookRun {
    pub id: String,
    pub name: String,
    pub title: String,
    pub project_id: String,
    pub session_id: Option<String>,
    pub status: String,
    /// The index of the current step; the step count once done.
    #[ts(type = "number")]
    pub current_step: i64,
    pub steps: Vec<PlaybookRunStep>,
    pub error: Option<String>,
    /// True when the run can be resumed.
    pub resumable: bool,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
}

/// Body of `POST /api/playbooks/runs`: a playbook by `name` (bundled, or
/// from `package_id`), or a playbook file's `text`, run in a project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StartPlaybookRun {
    pub project_id: String,
    pub name: Option<String>,
    pub text: Option<String>,
    /// The installed package whose playbook `name` is; `None` for a
    /// bundled one (#612).
    #[serde(default)]
    pub package_id: Option<String>,
}

/// A playbook in the gallery (#612): bundled with Ingenious, or from an
/// installed package that is switched on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GalleryPlaybook {
    pub playbook: Playbook,
    /// The package it came from; `None` for a bundled playbook.
    pub package_id: Option<String>,
    pub package_name: Option<String>,
}

/// Body of `POST /api/onboarding/sample-project` (#613): the folder to make
/// the sample project in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateSampleProject {
    /// An absolute path to an existing folder.
    pub parent: String,
}
