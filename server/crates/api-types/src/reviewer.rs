//! Reviewer (PRD 2.0 §12): automated AI reviews of the developer's pull
//! requests: its configuration (#536, #537), its review jobs (#539, #540)
//! and its memory (#541, #542).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::SessionModel;

/// Where the repositories under review live.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewProvider {
    #[default]
    Github,
    /// GitLab.com or a self-managed GitLab (#544).
    Gitlab,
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
    /// False when the configured provider, GitHub or GitLab, is not
    /// connected; then `repos` is empty.
    pub connected: bool,
    pub repos: Vec<ReviewRepo>,
    /// Why the list could not be read, when it could not.
    pub error: Option<String>,
}

/// Where a review job stands (#539).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewJobState {
    #[default]
    Queued,
    Running,
    Done,
    Failed,
}

impl ReviewJobState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Queued, Self::Running, Self::Done, Self::Failed]
            .into_iter()
            .find(|s| s.as_str() == text)
    }
}

/// What started a review job.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewTrigger {
    /// The pull request's first review.
    #[default]
    Opened,
    /// A later push to it.
    Pushed,
    /// A failed job run again.
    Retry,
    /// A finished job run again.
    Rerun,
}

/// What a posted review said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewVerdict {
    Commented,
    /// A finding reached the gate.
    ChangesRequested,
}

/// One review of one pull request at one commit, as Reviewer → Jobs
/// lists it (`GET /api/reviewer/jobs`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewJob {
    pub id: String,
    /// `owner/name`.
    pub repo: String,
    pub number: i64,
    pub title: String,
    pub author: String,
    pub url: String,
    pub head_sha: String,
    pub trigger: ReviewTrigger,
    pub state: ReviewJobState,
    pub verdict: Option<ReviewVerdict>,
    pub findings: i64,
    pub summary: Option<String>,
    pub review_url: Option<String>,
    pub error: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    /// Where the pull or merge request lives (#544).
    #[serde(default)]
    pub forge: ReviewProvider,
}

/// How serious a review finding is (#540).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "snake_case")]
pub enum ReviewSeverity {
    Critical,
    High,
    Medium,
    #[default]
    Low,
}

/// One problem a review found, with the diff lines around it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewFinding {
    pub severity: ReviewSeverity,
    pub path: Option<String>,
    /// A line of the new file.
    pub line: Option<u32>,
    pub title: String,
    pub body: String,
    /// True when it was posted as an inline comment on that line.
    pub inline: bool,
    /// The diff lines around `line`, as the diff shows them.
    #[serde(default)]
    pub excerpt: Vec<String>,
}

/// One job with everything Reviewer → Jobs shows when it is opened
/// (`GET /api/reviewer/jobs/{id}`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct ReviewJobDetail {
    pub job: ReviewJob,
    pub findings: Vec<ReviewFinding>,
    /// From start to finish, in milliseconds.
    pub duration_ms: Option<i64>,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    /// In US dollars, when the model's prices are known.
    pub cost_usd: Option<f64>,
    /// What the job did, step by step, with secrets masked.
    pub log: String,
    /// The job a retry or re-run repeats.
    pub retry_of: Option<String>,
}

/// What a memory entry is about (#541).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewMemoryKind {
    #[default]
    Convention,
    Architecture,
    Feedback,
}

impl ReviewMemoryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Convention => "convention",
            Self::Architecture => "architecture",
            Self::Feedback => "feedback",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "convention" => Self::Convention,
            "architecture" => Self::Architecture,
            "feedback" => Self::Feedback,
            _ => return None,
        })
    }
}

/// Where a memory entry came from (#541).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewMemorySource {
    /// Written on the Memory page.
    #[default]
    Human,
    /// A resolved review thread.
    Thread,
    /// A repository's REVIEW.md.
    ReviewMd,
}

impl ReviewMemorySource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Thread => "thread",
            Self::ReviewMd => "review_md",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "human" => Self::Human,
            "thread" => Self::Thread,
            "review_md" => Self::ReviewMd,
            _ => return None,
        })
    }
}

/// Something reviews keep in mind, for every repository or one (#541).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewMemory {
    pub id: String,
    /// `owner/name`, or none for every repository.
    pub repo: Option<String>,
    pub kind: ReviewMemoryKind,
    pub source: ReviewMemorySource,
    pub content: String,
    /// Where an imported entry came from, such as a thread's address.
    pub source_ref: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// A memory entry to add or change (#541).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewMemoryInput {
    /// `owner/name`, or none for every repository.
    #[serde(default)]
    pub repo: Option<String>,
    pub kind: ReviewMemoryKind,
    pub content: String,
}

/// Which memory entries a bulk clear deletes; an empty field matches any
/// (#541).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewMemoryClear {
    /// `global` for the entries for every repository, or `owner/name`.
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub kind: Option<ReviewMemoryKind>,
    #[serde(default)]
    pub source: Option<ReviewMemorySource>,
    /// Text the entries hold.
    #[serde(default)]
    pub query: Option<String>,
}

/// How many entries a bulk clear deleted (#541).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewMemoryCleared {
    pub removed: u64,
}

/// How reviews use memory and how long it is kept (#541).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewMemorySettings {
    /// Reviews read the memory for their repository.
    pub use_in_reviews: bool,
    /// Entries unchanged for this many days are deleted; 0 keeps them.
    pub retention_days: u32,
    /// At most this many entries are kept, the most recently changed;
    /// 0 keeps them all.
    pub max_entries: u32,
    /// Resolved review threads with a reply become feedback entries (#542).
    #[serde(default = "yes")]
    pub capture_threads: bool,
    /// Each reviewed repository's REVIEW.md becomes convention entries
    /// (#542).
    #[serde(default = "yes")]
    pub import_review_md: bool,
}

impl Default for ReviewMemorySettings {
    fn default() -> Self {
        Self {
            use_in_reviews: true,
            retention_days: 0,
            max_entries: 1000,
            capture_threads: true,
            import_review_md: true,
        }
    }
}

/// How one repository's REVIEW.md import went (#542).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewImportState {
    /// Read and turned into entries.
    #[default]
    Imported,
    /// The same as last time, so left as it was.
    Unchanged,
    /// The repository has no REVIEW.md.
    Missing,
    /// It could not be read.
    Failed,
}

/// One repository's REVIEW.md import (#542).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewImport {
    /// `owner/name`.
    pub repo: String,
    pub state: ReviewImportState,
    /// Entries the file became.
    pub entries: u32,
    /// When it was last checked, in milliseconds.
    pub checked_at: i64,
    /// When its entries last changed.
    pub changed_at: Option<i64>,
    pub error: Option<String>,
}

/// Where feeding memory stands (#542): each repository's REVIEW.md import
/// and the last look at resolved review threads.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewMemorySync {
    #[serde(default)]
    pub imports: Vec<ReviewImport>,
    /// When resolved threads were last read, in milliseconds.
    #[serde(default)]
    pub threads_checked_at: Option<i64>,
    /// Pull requests whose threads were read then.
    #[serde(default)]
    pub threads_pulls: u32,
    /// Feedback entries added then.
    #[serde(default)]
    pub threads_captured: u32,
    #[serde(default)]
    pub threads_error: Option<String>,
    /// Why nothing could be read, such as GitHub not being connected.
    #[serde(default)]
    pub error: Option<String>,
}

/// One week of Reviewer's throughput (#543), Monday to Sunday in the
/// host's time zone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewMetricsWeek {
    /// When the week starts, in milliseconds.
    pub start: i64,
    /// Pull requests whose first review finished this week.
    pub first_reviews: u32,
    /// The median time from opening to the first review, in milliseconds,
    /// over those with a known opening time.
    pub first_review_ms: Option<i64>,
    /// Reviewed pull requests merged this week.
    pub merged: u32,
    /// The median time from opening to merging, in milliseconds.
    pub merge_ms: Option<i64>,
    /// Findings posted in reviews finished this week.
    pub findings_raised: u32,
    /// Findings gone from a review of a newer commit finished this week.
    pub findings_fixed: u32,
}

/// Reviewer's throughput over recent weeks (#543), oldest week first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewMetrics {
    pub weeks: Vec<ReviewMetricsWeek>,
    /// Medians and totals over every week shown.
    pub first_review_ms: Option<i64>,
    pub merge_ms: Option<i64>,
    pub first_reviews: u32,
    pub merged: u32,
    pub findings_raised: u32,
    pub findings_fixed: u32,
}
