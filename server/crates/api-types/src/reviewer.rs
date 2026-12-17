//! Reviewer (PRD 2.0 §12): automated AI reviews of the developer's pull
//! requests. R1 (#536) is its configuration.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::SessionModel;

/// Where the repositories under review live.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewProvider {
    #[default]
    Github,
}

/// How hard a review judges the change.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStyle {
    Strict,
    #[default]
    Balanced,
    Lenient,
    /// Blunt and playful, for those who ask for it.
    Roast,
}

/// The lowest severity of finding that fails the pull request's check;
/// `Off` never fails it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewGate {
    Off,
    Critical,
    #[default]
    High,
    Medium,
    Low,
}

/// Which repositories are reviewed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewScope {
    #[default]
    All,
    Selected,
}

/// How reviews run unless a repository says otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewDefaults {
    /// The model and thinking effort; the session default when `None`.
    #[serde(default)]
    pub model: Option<SessionModel>,
    #[serde(default)]
    pub gate: ReviewGate,
    #[serde(default)]
    pub style: ReviewStyle,
    /// Follow the repository's REVIEW.md when it has one.
    #[serde(default = "yes")]
    pub use_review_md: bool,
    /// `owner/name` repositories whose guidelines reviews may read.
    #[serde(default)]
    pub guideline_repos: Vec<String>,
    #[serde(default = "yes")]
    pub skip_bot_prs: bool,
    /// Resolve a review thread once a later push fixes it.
    #[serde(default = "yes")]
    pub resolve_fixed_threads: bool,
    /// What reviews look at most, such as `security` or `tests`.
    #[serde(default)]
    pub focus_areas: Vec<String>,
    /// Branch names or `*` patterns whose pull requests are not reviewed.
    #[serde(default)]
    pub skipped_branches: Vec<String>,
}

fn yes() -> bool {
    true
}

impl Default for ReviewDefaults {
    fn default() -> Self {
        Self {
            model: None,
            gate: ReviewGate::default(),
            style: ReviewStyle::default(),
            use_review_md: true,
            guideline_repos: Vec::new(),
            skip_bot_prs: true,
            resolve_fixed_threads: true,
            focus_areas: Vec::new(),
            skipped_branches: Vec::new(),
        }
    }
}

/// Body and answer of `GET`/`PUT /api/reviewer/config`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewerConfig {
    #[serde(default)]
    pub provider: ReviewProvider,
    /// The master toggle: no pull request is reviewed while off.
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub scope: ReviewScope,
    /// `owner/name` of each repository reviewed when the scope is
    /// `Selected`.
    #[serde(default)]
    pub repos: Vec<String>,
    #[serde(default)]
    pub defaults: ReviewDefaults,
    /// Per-repository changes to the defaults (#537).
    #[serde(default)]
    pub overrides: Vec<ReviewOverride>,
}

/// One repository's changes to [`ReviewDefaults`]; a field left `None`
/// follows the default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewOverride {
    /// `owner/name`.
    pub repo: String,
    #[serde(default)]
    pub model: Option<SessionModel>,
    #[serde(default)]
    pub gate: Option<ReviewGate>,
    #[serde(default)]
    pub style: Option<ReviewStyle>,
    #[serde(default)]
    pub use_review_md: Option<bool>,
    #[serde(default)]
    pub guideline_repos: Option<Vec<String>>,
    #[serde(default)]
    pub skip_bot_prs: Option<bool>,
    #[serde(default)]
    pub resolve_fixed_threads: Option<bool>,
    #[serde(default)]
    pub focus_areas: Option<Vec<String>>,
    #[serde(default)]
    pub skipped_branches: Option<Vec<String>>,
}

/// A repository the GitHub connection can reach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewRepo {
    /// `owner/name`.
    pub full_name: String,
    pub private: bool,
}

/// Answer of `GET /api/reviewer/repos`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewRepos {
    /// False when GitHub is not connected; then `repos` is empty.
    pub connected: bool,
    pub repos: Vec<ReviewRepo>,
    /// Why the list could not be read, when it could not.
    pub error: Option<String>,
}
