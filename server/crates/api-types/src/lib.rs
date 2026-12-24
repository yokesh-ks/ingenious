mod agent_events;
mod agents;
mod artifact_tools;
mod backup;
mod bots;
mod connectors;
mod customers;
mod export;
mod inbox;
mod inspect;
mod logs;
mod model_stats;
mod onboarding;
mod packages;
mod pairing;
mod remote;
mod reviewer;
mod rules;
mod schedules;
mod search;
mod searxng;
mod security;
mod sharing;
mod speech;
mod toolsets;
mod usage;
mod widgets;
mod wiki;
mod work_analytics;
mod work_automations;
mod work_groups;
mod work_items;
mod work_plans;
mod work_relations;
mod work_types;
mod work_views;
mod worklogs;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use agent_events::*;
pub use agents::*;
pub use artifact_tools::*;
pub use backup::*;
pub use bots::*;
pub use connectors::*;
pub use customers::*;
pub use export::*;
pub use inbox::*;
pub use inspect::*;
pub use logs::*;
pub use model_stats::*;
pub use onboarding::*;
pub use packages::*;
pub use pairing::*;
pub use remote::*;
pub use reviewer::*;
pub use rules::*;
pub use schedules::*;
pub use search::*;
pub use searxng::*;
pub use security::*;
pub use sharing::*;
pub use speech::*;
pub use toolsets::*;
pub use usage::*;
pub use widgets::*;
pub use wiki::*;
pub use work_analytics::*;
pub use work_automations::*;
pub use work_groups::*;
pub use work_items::*;
pub use work_plans::*;
pub use work_relations::*;
pub use work_types::*;
pub use work_views::*;
pub use worklogs::*;

/// A folder the user opened in Ingenious. Times are milliseconds since the
/// Unix epoch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    #[ts(type = "number")]
    pub last_opened_at: i64,
    /// True when the project's folder is no longer on disk.
    pub missing: bool,
    /// True when the user allows network access in this project's sandbox
    /// (PRD §6.1 Sandbox).
    pub allow_network: bool,
}

/// How hard the model thinks before answering (PRD §6.1 Models and
/// reasoning effort), from least to most.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    Low,
    Medium,
    #[default]
    High,
    Xhigh,
    Max,
}

impl ReasoningEffort {
    pub const ALL: [Self; 5] = [Self::Low, Self::Medium, Self::High, Self::Xhigh, Self::Max];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

impl std::str::FromStr for ReasoningEffort {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|e| e.as_str() == s)
            .ok_or_else(|| format!("unknown reasoning effort: {s}"))
    }
}

/// How much the agent may do without asking (PRD §6.1 Approval modes).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    /// Approve every edit and command.
    #[default]
    Ask,
    /// Edits apply freely; commands need approval.
    AutoEdit,
    /// Everything runs inside the sandbox without prompts.
    FullAuto,
}

impl ApprovalMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::AutoEdit => "auto_edit",
            Self::FullAuto => "full_auto",
        }
    }
}

impl std::str::FromStr for ApprovalMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [Self::Ask, Self::AutoEdit, Self::FullAuto]
            .into_iter()
            .find(|m| m.as_str() == s)
            .ok_or_else(|| format!("unknown approval mode: {s}"))
    }
}

/// Whether the agent may change the project (PRD 2.0 §8.2). In Plan mode
/// it only reads and plans: write and shell tools are refused until the
/// user switches the session to Build.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkMode {
    /// Reads the project and plans; changes nothing.
    Plan,
    /// Reads and changes the project as the approval mode allows.
    #[default]
    Build,
}

impl WorkMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Build => "build",
        }
    }
}

impl std::str::FromStr for WorkMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [Self::Plan, Self::Build]
            .into_iter()
            .find(|m| m.as_str() == s)
            .ok_or_else(|| format!("unknown work mode: {s}"))
    }
}

/// How hard a chat searches the web for an answer (PRD 2.0 §7, issue
/// #465): each mode caps the pages the agent may fetch in one answer and
/// the tokens those pages may add to its context.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    /// A quick answer from a couple of pages.
    Speed,
    /// A few pages, for most questions.
    #[default]
    Balanced,
    /// Many pages, for a thorough answer.
    Quality,
}

impl SearchMode {
    pub const ALL: [Self; 3] = [Self::Speed, Self::Balanced, Self::Quality];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Speed => "speed",
            Self::Balanced => "balanced",
            Self::Quality => "quality",
        }
    }

    /// The pages the agent may fetch in one answer.
    pub fn fetch_limit(self) -> u32 {
        match self {
            Self::Speed => 2,
            Self::Balanced => 5,
            Self::Quality => 12,
        }
    }

    /// The tokens, about four characters each, that fetched pages may add
    /// to one answer's context.
    pub fn token_limit(self) -> u64 {
        match self {
            Self::Speed => 8_000,
            Self::Balanced => 30_000,
            Self::Quality => 100_000,
        }
    }
}

impl std::str::FromStr for SearchMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|m| m.as_str() == s)
            .ok_or_else(|| format!("unknown search mode: {s}"))
    }
}

/// Where a chat's searches look (issue #466).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SearchSource {
    /// Ordinary web pages.
    Web,
    /// Forums and social sites.
    Discussions,
    /// Scientific papers.
    Academic,
}

impl SearchSource {
    pub const ALL: [Self; 3] = [Self::Web, Self::Discussions, Self::Academic];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Discussions => "discussions",
            Self::Academic => "academic",
        }
    }

    /// The SearXNG category this source searches.
    pub fn category(self) -> &'static str {
        match self {
            Self::Web => "general",
            Self::Discussions => "social media",
            Self::Academic => "science",
        }
    }
}

/// A chat's search settings, read with `GET` and saved with `PUT
/// /api/sessions/{id}/search-mode`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchSettings {
    pub mode: SearchMode,
    /// The sources its searches use; empty for the search instance's own
    /// choice (issue #466).
    #[serde(default)]
    pub sources: Vec<SearchSource>,
    /// When not empty, only results on these sites and their subdomains
    /// are kept.
    #[serde(default)]
    pub domains: Vec<String>,
}

/// A document attached to a chat (#472), listed by `GET
/// /api/sessions/{id}/documents` and added with `PUT
/// /api/sessions/{id}/documents/{name}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChatDocument {
    pub name: String,
    /// 0 for a file without pages, such as a text file.
    pub pages: u32,
    /// How many passages its text was split into.
    pub passages: u32,
    pub added_at: i64,
}

/// Body of `PUT /api/sessions/{id}/work-mode`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetWorkModeRequest {
    pub mode: WorkMode,
}

/// A snapshot of a session's working tree, kept under
/// `refs/ingenious/checkpoints` so HEAD and the index stay as they are
/// (PRD 2.0 §8.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Checkpoint {
    /// Its place among the session's checkpoints, from 1.
    pub number: u32,
    /// The git ref that holds it.
    pub ref_name: String,
    /// The snapshot commit.
    pub commit: String,
    /// What it was taken for.
    pub label: String,
    /// When it was taken, in milliseconds since the Unix epoch.
    pub created_at: i64,
    /// Kept whatever the retention setting says (#506).
    #[serde(default)]
    pub pinned: bool,
}

/// A symbol found in a repository's code index (`GET
/// /api/projects/{id}/code-index/symbols`, PRD 2.0 §8.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CodeSymbol {
    pub name: String,
    /// `function`, `struct`, `enum`, `trait`, `type`, `module`, `const`,
    /// `macro`, `class` or `interface`.
    pub kind: String,
    pub path: String,
    pub line: u32,
    /// `rust`, `typescript` or `python`.
    pub language: String,
}

/// A file that imports another (`GET
/// /api/projects/{id}/code-index/dependents`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CodeDependent {
    pub path: String,
    pub line: u32,
    /// The import as written.
    pub target: String,
}

/// What a repository's code index holds (`GET
/// /api/projects/{id}/code-index`), after bringing it up to date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CodeIndexStatus {
    pub files: u32,
    pub symbols: u32,
    pub imports: u32,
    /// Files read again by this refresh.
    pub changed: u32,
    /// Files dropped by this refresh.
    pub removed: u32,
}

/// Body of `PUT /api/sessions/{id}/checkpoints/{number}/pin`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PinCheckpointRequest {
    pub pinned: bool,
}

/// How long checkpoints are kept (`/api/settings/checkpoints`, #506): those
/// older than `days` or beyond the newest `count` of a session are removed,
/// pinned ones aside. Zero means no limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CheckpointRetention {
    pub days: u32,
    pub count: u32,
}

impl Default for CheckpointRetention {
    fn default() -> Self {
        Self {
            days: 30,
            count: 100,
        }
    }
}

/// Body of `POST /api/sessions/{id}/checkpoints`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateCheckpointRequest {
    /// What the checkpoint is for; "Checkpoint" when left out.
    #[serde(default)]
    pub label: Option<String>,
}

/// One file that differs between a checkpoint and the working tree now
/// (`GET /api/sessions/{id}/checkpoints/{number}/changes`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CheckpointChange {
    /// `/`-separated, relative to the folder.
    pub path: String,
    /// `added`, `modified` or `deleted` since the checkpoint.
    pub change: String,
    /// Unified diff from the checkpoint to now; empty for a file git cannot
    /// show as text.
    pub diff: String,
    pub additions: u32,
    pub deletions: u32,
}

/// Body of `POST /api/sessions/{id}/checkpoints/{number}/restore`. A
/// restore rewrites files, so the request has to say it was confirmed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RestoreCheckpointRequest {
    #[serde(default)]
    pub confirm: bool,
}

/// Body of `PUT /api/sessions/{id}/approval-mode`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetApprovalModeRequest {
    pub mode: ApprovalMode,
}

/// Body of `PATCH /api/sessions/{id}/sandbox`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SandboxPolicyRequest {
    pub network: bool,
    /// Turns Use my browser on or off (PRD §6.1 Browser); left out, it
    /// stays as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub use_my_browser: Option<bool>,
}

/// Body of `PUT /api/projects/{id}/network`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetProjectNetworkRequest {
    pub allow: bool,
}

/// A user's rating of an agent reply (PRD §6.2 Live session view).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ReplyRating {
    Up,
    Down,
}

impl ReplyRating {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            _ => None,
        }
    }
}

/// The rating of one turn's final reply; turns are numbered from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TurnRating {
    pub turn: u32,
    pub rating: ReplyRating,
}

/// Body of `PUT /api/sessions/{id}/ratings/{turn}`; `null` clears the rating.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetRatingRequest {
    pub rating: Option<ReplyRating>,
}

/// The provider, model and reasoning effort a session talks to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionModel {
    pub provider: String,
    pub model: String,
    pub effort: ReasoningEffort,
}

/// Body of `PUT /api/sessions/{id}/model`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetSessionModelRequest {
    pub model: SessionModel,
}

/// A published artifact (PRD 2.0 §11), as `GET /api/artifacts` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Artifact {
    pub id: String,
    pub title: String,
    /// The current version.
    pub version: u32,
    /// The session that published it last.
    pub session_id: String,
    /// Where the page is served: `/a/<id>`.
    pub url: String,
    pub kind: ArtifactKind,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
    /// When the user last opened it.
    #[ts(type = "number | null")]
    pub opened_at: Option<i64>,
    /// Whether the user published it, as against one shared with them.
    pub owned: bool,
    /// Whether anyone else can open it by link.
    pub shared: bool,
    /// The folder it sits in, if any.
    pub folder_id: Option<String>,
}

/// A folder on the Artifacts screen, as `GET /api/artifact-folders` lists
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArtifactFolder {
    pub id: String,
    pub name: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
}

/// Body of `POST /api/artifact-folders` and
/// `PATCH /api/artifact-folders/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArtifactFolderRequest {
    pub name: String,
}

/// Body of `POST /api/artifacts/from-template`: a new artifact of `kind`
/// from its template, with a chat to fill it in (issue #456).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateArtifactFromTemplateRequest {
    pub kind: ArtifactKind,
    /// The page's title until the agent names it.
    pub title: String,
    /// The folder to put it in, if any.
    #[serde(default)]
    pub folder_id: Option<String>,
    /// What it should hold, for the agent to start from.
    #[serde(default)]
    pub brief: Option<String>,
}

/// What `POST /api/artifacts/from-template` made: the artifact and the chat
/// that fills it in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArtifactFromTemplate {
    pub artifact: Artifact,
    pub session: Session,
}

/// Body of `PUT /api/artifacts/{id}/folder`: the folder to move it to, or
/// `null` for the top level.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveArtifactRequest {
    pub folder_id: Option<String>,
}

/// What a link to an artifact lets whoever opens it do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ShareRole {
    /// Can open the page and nothing more.
    Viewer,
    /// Can open the page and leave comments.
    Commenter,
    /// Can open the page, leave comments and publish a new version.
    Editor,
}

impl ShareRole {
    /// The name the role is stored under.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Commenter => "commenter",
            Self::Editor => "editor",
        }
    }

    /// The role a stored name stands for; anything unknown is `Viewer`,
    /// the role that allows least.
    pub fn parse(name: &str) -> Self {
        match name {
            "commenter" => Self::Commenter,
            "editor" => Self::Editor,
            _ => Self::Viewer,
        }
    }

    /// Whether the role may leave comments.
    pub fn can_comment(self) -> bool {
        matches!(self, Self::Commenter | Self::Editor)
    }

    /// Whether the role may publish a new version.
    pub fn can_edit(self) -> bool {
        matches!(self, Self::Editor)
    }
}

/// An artifact's link, as `GET /api/artifacts/{id}/share` returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArtifactShare {
    /// The secret part of the link, `/shared/a/<token>` in the app.
    pub token: String,
    pub role: ShareRole,
    #[ts(type = "number")]
    pub created_at: i64,
}

/// Body of `POST /api/artifacts/{id}/share`: the role the link gives. A
/// link that exists keeps its token and takes the new role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ShareArtifactRequest {
    pub role: ShareRole,
}

/// What a link to an artifact shows, as
/// `GET /api/shared/artifacts/{token}` returns it. The artifact's own id
/// stays out of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SharedArtifact {
    pub title: String,
    pub kind: ArtifactKind,
    pub version: u32,
    #[ts(type = "number")]
    pub updated_at: i64,
    pub role: ShareRole,
}

/// A comment on an artifact. A reply names the first comment of its thread
/// in `parent_id`; a thread is resolved on its first comment (#459).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArtifactComment {
    #[ts(type = "number")]
    pub id: i64,
    pub author: String,
    pub body: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub parent_id: Option<i64>,
    /// Whether the thread is resolved; set on its first comment.
    #[serde(default)]
    pub resolved: bool,
    /// Left by the owner in the app, as against through a link.
    #[serde(default)]
    pub by_owner: bool,
    /// The session the comment was sent to, once it was sent to the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sent_session_id: Option<String>,
}

/// Body of `POST /api/shared/artifacts/{token}/comments`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NewArtifactCommentRequest {
    pub author: String,
    pub body: String,
    /// The comment this one answers, for a reply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub parent_id: Option<i64>,
}

/// Body of `POST /api/artifacts/{id}/comments`: a comment the owner leaves
/// in the app. One that mentions `@agent` is sent to the agent at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OwnerArtifactCommentRequest {
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub parent_id: Option<i64>,
}

/// Body of `POST /api/artifacts/{id}/comments/{comment_id}/resolve`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ResolveArtifactCommentRequest {
    pub resolved: bool,
}

/// The page behind an editor link, as
/// `GET /api/shared/artifacts/{token}/source` returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SharedArtifactSource {
    pub html: String,
    pub version: u32,
}

/// Body of `PUT /api/shared/artifacts/{token}/source`: a new version from
/// an editor link. It is refused when `base_version` is no longer current.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EditSharedArtifactRequest {
    pub html: String,
    pub base_version: u32,
}

/// What kind of page an artifact is, for the Artifacts screen's Type
/// filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ArtifactKind {
    Doc,
    Slides,
    Sheet,
    Design,
    Dashboard,
    Whiteboard,
    Other,
}

impl ArtifactKind {
    /// The kind a stored name stands for; anything unknown is `Other`.
    pub fn parse(name: &str) -> Self {
        match name {
            "doc" => Self::Doc,
            "slides" => Self::Slides,
            "sheet" => Self::Sheet,
            "design" => Self::Design,
            "dashboard" => Self::Dashboard,
            "whiteboard" => Self::Whiteboard,
            _ => Self::Other,
        }
    }
}

/// One version of an artifact, as `GET /api/artifacts/{id}/versions`
/// lists them, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArtifactVersion {
    pub version: u32,
    /// The session that published it; none when the user restored it.
    pub session_id: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    /// The version it restored, when it is a restore.
    pub restored_from: Option<u32>,
    /// Where this version's page is served: `/a/<id>/v/<version>`.
    pub url: String,
}

/// A model offered by a provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelOption {
    pub id: String,
    pub name: String,
    /// The efforts this model accepts; empty when it has no effort setting.
    pub efforts: Vec<ReasoningEffort>,
    /// What the model offers and charges, as far as Ingenious knows.
    pub details: ModelDetails,
}

/// Where a model figure came from (PRD §6.1 Model details).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FigureSourceKind {
    /// The catalog that ships with Ingenious.
    Catalog,
    /// The provider's own model list.
    Provider,
    /// Entered by the user in Settings.
    User,
}

/// A figure's source, by name, and the day it was read or entered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FigureSource {
    pub kind: FigureSourceKind,
    pub name: String,
    /// `YYYY-MM-DD`; `None` for a figure saved before sources had dates.
    #[serde(default)]
    pub date: Option<String>,
}

/// A whole-number model figure, such as a token count or a price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Figure {
    #[ts(type = "number")]
    pub value: u64,
    pub source: FigureSource,
}

/// Whether a model supports something, and who says so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Capability {
    pub value: bool,
    pub source: FigureSource,
}

/// What a model offers and charges (PRD §6.1 Model details). Each figure is
/// `None` when unknown, which is never the same as zero. Prices are whole
/// numbers of millionths of a US dollar per million tokens (so $0.075 is
/// 75000), because the server's `ModelInfo` derives `Eq`, which floating point
/// numbers do not have.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelDetails {
    /// How many tokens the model's context holds.
    #[serde(default)]
    pub context_window: Option<Figure>,
    /// The longest reply, in tokens.
    #[serde(default)]
    pub max_output: Option<Figure>,
    #[serde(default)]
    pub input_price: Option<Figure>,
    #[serde(default)]
    pub output_price: Option<Figure>,
    #[serde(default)]
    pub cache_read_price: Option<Figure>,
    #[serde(default)]
    pub cache_write_price: Option<Figure>,
    #[serde(default)]
    pub tools: Option<Capability>,
    #[serde(default)]
    pub images: Option<Capability>,
    #[serde(default)]
    pub reasoning: Option<Capability>,
}

impl ModelDetails {
    /// These figures, each unknown one taken from `fallback`.
    pub fn or(self, fallback: ModelDetails) -> ModelDetails {
        ModelDetails {
            context_window: self.context_window.or(fallback.context_window),
            max_output: self.max_output.or(fallback.max_output),
            input_price: self.input_price.or(fallback.input_price),
            output_price: self.output_price.or(fallback.output_price),
            cache_read_price: self.cache_read_price.or(fallback.cache_read_price),
            cache_write_price: self.cache_write_price.or(fallback.cache_write_price),
            tools: self.tools.or(fallback.tools),
            images: self.images.or(fallback.images),
            reasoning: self.reasoning.or(fallback.reasoning),
        }
    }

    /// The source of every known figure, to change in place.
    pub fn sources_mut(&mut self) -> impl Iterator<Item = &mut FigureSource> {
        let figures = [
            &mut self.context_window,
            &mut self.max_output,
            &mut self.input_price,
            &mut self.output_price,
            &mut self.cache_read_price,
            &mut self.cache_write_price,
        ]
        .into_iter()
        .filter_map(|f| f.as_mut().map(|f| &mut f.source));
        let flags = [&mut self.tools, &mut self.images, &mut self.reasoning]
            .into_iter()
            .filter_map(|f| f.as_mut().map(|f| &mut f.source));
        figures.chain(flags)
    }
}

/// A model provider and the models it offers, the default first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProviderOption {
    pub id: String,
    pub name: String,
    pub models: Vec<ModelOption>,
}

/// Body of `GET /api/models`: what a new session can pick from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelCatalog {
    pub providers: Vec<ProviderOption>,
    /// The choice used when a session is created without one; `None` when
    /// no provider is configured.
    pub default: Option<SessionModel>,
}

/// Body of `POST /api/projects/{id}/sessions` and of `POST /api/chats`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateSessionRequest {
    /// The model to use; the saved default when left out.
    #[serde(default)]
    pub model: Option<SessionModel>,
    /// The approval mode; the saved default when left out.
    #[serde(default)]
    pub approval_mode: Option<ApprovalMode>,
    /// For a chat, the chat folder to start it in, whose instruction it
    /// keeps from now on (PRD §6.2 Chats).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub folder_id: Option<String>,
    /// For a project's session, true starts it in a new git worktree on a
    /// branch of its own, so its edits never touch the project's working
    /// copy (PRD §6.3 Isolated workspaces).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub worktree: Option<bool>,
}

/// What new sessions start with (`GET`/`PUT /api/settings/defaults`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionDefaults {
    /// `None` uses the first provider's first model.
    pub model: Option<SessionModel>,
    pub approval_mode: ApprovalMode,
    /// Whether new sessions start in Plan or Build mode.
    #[serde(default)]
    pub work_mode: WorkMode,
    /// The toolsets new sessions and chats start with; `None` turns every
    /// toolset on (#572). A bot's chat keeps the bot's.
    #[serde(default)]
    pub toolsets: Option<Vec<String>>,
    /// The Docker image a repository opened for the first time runs its
    /// commands in; `None` keeps the local sandbox (#572).
    #[serde(default)]
    pub docker_image: Option<String>,
}

/// The server the web UI talks to (`GET /api/server`, PRD §6.2 Settings).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ServerInfo {
    /// The server's version.
    pub version: String,
    /// The folder holding its database, keys and session logs.
    pub data_dir: String,
}

/// Whether a newer Ingenious is out (`GET /api/updates`, PRD 2.0 §2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateCheck {
    /// This build's version.
    pub current: String,
    /// The latest release's version, when there is one.
    pub latest: Option<String>,
    /// Whether the latest release is later than this build.
    pub newer: bool,
    /// The release's page, where it is downloaded.
    pub url: Option<String>,
    /// False when the check is turned off on this host.
    pub checking: bool,
}

/// Whether a session belongs to a project or is a chat (PRD §6.2 Chats).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    /// A session in a project, working in the project's folder.
    #[default]
    Project,
    /// A session with no project, working in a scratch folder Ingenious
    /// creates for it.
    Chat,
}

/// Body of `POST /api/sessions/{id}/branch` (#462): carry on from just
/// before the user's message `seq` in a new session, with `text` in its
/// place, or the same message again for another reply when `text` is absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BranchSessionRequest {
    #[ts(type = "number")]
    pub seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text: Option<String>,
}

/// One session of a conversation's branches, as
/// `GET /api/sessions/{id}/branches` lists them: the first session, then
/// each branch in the order it was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionBranch {
    pub session_id: String,
    /// The project it is in; absent for a chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_id: Option<String>,
    pub title: String,
    #[ts(type = "number")]
    pub created_at: i64,
    /// The user's message it split at; absent for the first session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub seq: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Session {
    pub id: String,
    /// `None` for a chat.
    pub project_id: Option<String>,
    pub kind: SessionKind,
    /// A chat's scratch folder; `None` for a project's session.
    pub folder: Option<String>,
    pub title: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
    /// True while the agent is working in this session.
    pub running: bool,
    /// True while an approval card or a question waits for the user's
    /// answer (PRD 2.0 §19.2); absent otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub awaiting_approval: bool,
    /// The model the session was started with; `None` for sessions created
    /// before models could be picked.
    pub model: Option<SessionModel>,
    pub approval_mode: ApprovalMode,
    /// Plan or Build; Build for sessions from before the choice existed.
    #[serde(default)]
    pub work_mode: WorkMode,
    /// Pinned sessions stay at the top of the project's list.
    pub pinned: bool,
    /// Archived sessions are hidden from the list until restored.
    pub archived: bool,
    /// The chat folder a chat is filed under; absent outside one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chat_folder_id: Option<String>,
    /// The project agent the session acts as, by name; absent for the
    /// default agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub agent: Option<String>,
    /// The git worktree the session works in instead of its project's
    /// folder; absent for every other session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub worktree: Option<SessionWorktree>,
}

/// A session's own git worktree (PRD §6.3 Isolated workspaces).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionWorktree {
    /// The worktree's folder.
    pub path: String,
    /// The branch made for it when the session started.
    pub branch: String,
    /// True once the worktree's folder is gone, as after it was removed.
    pub removed: bool,
}

/// A folder grouping chats under a shared instruction (PRD §6.2 Chats).
/// Every chat started in it begins with its instruction in the system
/// prompt; changing the instruction affects only chats started afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChatFolder {
    pub id: String,
    pub name: String,
    pub instruction: String,
    #[ts(type = "number")]
    pub created_at: i64,
    /// The names of its reference files, sorted; each new chat in it gets
    /// read-only copies in its `reference/` folder.
    pub files: Vec<String>,
    /// The model a new chat in it starts with; none for the saved default.
    #[serde(default)]
    pub model: Option<SessionModel>,
    /// A chat project, or a waypoint (PRD 2.0 §7).
    #[serde(default)]
    pub kind: ChatFolderKind,
    /// A waypoint's context: notes every chat started from it reads after
    /// the instruction. Empty for a project.
    #[serde(default)]
    pub context: String,
}

/// What a [`ChatFolder`] is (PRD 2.0 §7). A waypoint is a personal space:
/// a project with context, which can own scheduled tasks that deliver
/// into chats started from it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ChatFolderKind {
    #[default]
    Project,
    Waypoint,
}

impl ChatFolderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Waypoint => "waypoint",
        }
    }

    /// The kind stored as `text`; anything unknown reads as a project.
    pub fn parse(text: &str) -> Self {
        match text {
            "waypoint" => Self::Waypoint,
            _ => Self::Project,
        }
    }
}

/// Body of `POST /api/chat-folders`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateChatFolderRequest {
    pub name: String,
    #[serde(default)]
    pub instruction: String,
    #[serde(default)]
    #[ts(optional)]
    pub model: Option<SessionModel>,
    /// A project unless given.
    #[serde(default)]
    #[ts(optional)]
    pub kind: Option<ChatFolderKind>,
    /// A waypoint's context; refused for a project.
    #[serde(default)]
    #[ts(optional)]
    pub context: Option<String>,
}

/// Body of `PATCH /api/chat-folders/{id}`: what to change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateChatFolderRequest {
    #[serde(default)]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub instruction: Option<String>,
    /// A new default model.
    #[serde(default)]
    #[ts(optional)]
    pub model: Option<SessionModel>,
    /// Go back to the saved default model.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub clear_model: bool,
    /// A waypoint's new context; refused for a project.
    #[serde(default)]
    #[ts(optional)]
    pub context: Option<String>,
}

/// A scratchpad: notes the user writes, saved as versions, with a chat
/// beside it that can add to it (PRD 2.0 §7, issue #474).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Scratchpad {
    pub id: String,
    pub title: String,
    pub body: String,
    /// The template it was started from; `blank` when none.
    pub template: String,
    /// The chat beside it, once opened.
    #[ts(optional)]
    pub chat_id: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    /// When it last changed, by the user or by its chat; a save names it
    /// to find out whether the chat added text meanwhile.
    #[ts(type = "number")]
    pub updated_at: i64,
    /// The Work Wiki page it was promoted to (#614).
    #[serde(default)]
    #[ts(optional)]
    pub wiki_page_id: Option<String>,
    /// The artifact it was published as (#614).
    #[serde(default)]
    #[ts(optional)]
    pub artifact_id: Option<String>,
}

/// What made a [`ScratchpadVersion`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ScratchpadVersionSource {
    Create,
    Edit,
    Chat,
    Restore,
}

impl ScratchpadVersionSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Edit => "edit",
            Self::Chat => "chat",
            Self::Restore => "restore",
        }
    }

    /// The source stored as `text`; anything unknown reads as an edit.
    pub fn parse(text: &str) -> Self {
        match text {
            "create" => Self::Create,
            "chat" => Self::Chat,
            "restore" => Self::Restore,
            _ => Self::Edit,
        }
    }
}

/// One saved version of a [`Scratchpad`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ScratchpadVersion {
    #[ts(type = "number")]
    pub seq: i64,
    pub title: String,
    pub body: String,
    #[ts(type = "number")]
    pub saved_at: i64,
    pub source: ScratchpadVersionSource,
}

/// Body of `POST /api/scratchpads`: a blank scratchpad, or one started
/// from a template whose text the UI fills in in the user's language.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateScratchpadRequest {
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub body: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub template: Option<String>,
}

/// Body of `PUT /api/scratchpads/{id}`: the text to save.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateScratchpadRequest {
    pub title: String,
    pub body: String,
    /// The `updated_at` the editor last read. When the scratchpad changed
    /// since, the save is refused with `scratchpad_changed`.
    #[serde(default)]
    #[ts(type = "number", optional)]
    pub base: Option<i64>,
}

/// A session found by `GET /api/sessions/search`, with the name of its
/// project (`None` for a chat), for the composer's search (PRD §6.2
/// Projects and session list).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FoundSession {
    #[serde(flatten)]
    #[ts(flatten)]
    pub session: Session,
    pub project_name: Option<String>,
}

/// Body of `PATCH /api/sessions/{id}`: what to change about a session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
pub struct UpdateSessionRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pinned: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub archived: Option<bool>,
    /// For a chat, the chat folder to file it under, or `null` for none
    /// (PRD §6.2 Chats). Moving keeps the instruction and reference files
    /// the chat started with.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string | null")]
    pub chat_folder_id: Option<Option<String>>,
}

impl<'de> Deserialize<'de> for UpdateSessionRequest {
    /// Reads a `null` `chat_folder_id` as `Some(None)`, apart from an
    /// absent one.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            title: Option<String>,
            #[serde(default)]
            pinned: Option<bool>,
            #[serde(default)]
            archived: Option<bool>,
            #[serde(default, deserialize_with = "present")]
            chat_folder_id: Option<Option<String>>,
        }
        let raw = Raw::deserialize(deserializer)?;
        Ok(Self {
            title: raw.title,
            pinned: raw.pinned,
            archived: raw.archived,
            chat_folder_id: raw.chat_folder_id,
        })
    }
}

/// Reads a field that is present, `null` included, as `Some`, so that an
/// absent field (`None`, by `default`) differs from a `null` one.
fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// Body of `POST /api/sessions/{id}/move-to-project`: where a chat's folder
/// goes when it becomes a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveToProjectRequest {
    /// The existing folder the project's folder is made in.
    pub parent: String,
    /// The project folder's name; no folder of that name may exist yet.
    pub name: String,
}

/// The `meta` of a `present_files` result: the files the agent presented
/// to the user, shown as cards under its reply (PRD §6.2 Chats).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PresentedFiles {
    pub files: Vec<PresentedFile>,
}

/// One presented file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PresentedFile {
    /// Relative to the session's folder, `/`-separated.
    pub path: String,
    /// The file's name.
    pub name: String,
}

/// A program that can open a project's folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum OpenApp {
    FileManager,
    VsCode,
    Terminal,
    /// The program the system opens this kind of file with.
    DefaultApp,
}

/// Body of `POST /api/projects/{id}/open-in`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OpenInRequest {
    pub app: OpenApp,
    /// A file in the project to open instead of the project's folder.
    /// `FileManager` then shows the file in its folder.
    #[serde(default)]
    pub path: Option<String>,
    /// An application from the file's list to open it with, by its path.
    #[serde(default)]
    pub application: Option<String>,
}

/// A program that can open a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FileApplication {
    /// Where the program is installed; it names the program in requests.
    pub path: String,
    pub name: String,
    /// True for the program the system opens this kind of file with.
    pub default: bool,
    /// The program's icon as base64 PNG.
    pub icon: Option<String>,
}

/// The reply to `GET /api/projects/{id}/file/applications`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FileApplications {
    pub applications: Vec<FileApplication>,
}

/// Body of `POST /api/projects`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OpenProjectRequest {
    pub path: String,
}

/// Body of `PATCH /api/projects/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RenameProjectRequest {
    pub name: String,
}

/// Body of the `POST /api/fs/pick-folder` response: the folder chosen in
/// the operating system's dialog, or `null` when it was closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PickedFolder {
    pub path: Option<String>,
}

/// Body of `GET /api/projects/{id}/files`: the project's files for the
/// workspace file tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FileList {
    /// `/`-separated paths relative to the project folder, sorted.
    pub files: Vec<String>,
    /// True when the project has more files than were listed.
    pub truncated: bool,
}

/// What an entry in a project folder is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    File,
    Directory,
    /// A symbolic link, socket or the like: listed, but not opened.
    Other,
}

/// One entry of a project folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DirectoryEntry {
    pub name: String,
    pub kind: EntryKind,
}

/// Body of `GET /api/projects/{id}/directory?path=`: one folder's direct
/// entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DirectoryListing {
    pub entries: Vec<DirectoryEntry>,
    /// True when the folder has more entries than were listed.
    pub truncated: bool,
}

/// Body of `GET /api/projects/{id}/file?path=`: one text file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FileContent {
    pub path: String,
    pub content: String,
}

/// One page's size in PDF points, for laying the page out before its
/// picture arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PdfPageSize {
    pub width: u32,
    pub height: u32,
}

/// Body of `GET /api/projects/{id}/file/pdf?path=`: a PDF, or an office
/// file turned into one, ready to be shown a page at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PdfDocument {
    pub pages: Vec<PdfPageSize>,
    /// Fonts an office file asked for that this computer lacks, so the
    /// pages may not look as their author saw them.
    pub missing_fonts: Vec<String>,
}

/// Body of `GET /api/projects/{id}/file/table?path=`: one sheet of a
/// spreadsheet or CSV file, as text cells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SheetTable {
    /// Every sheet's name, in the workbook's order; one for CSV.
    pub sheets: Vec<String>,
    /// The sheet shown.
    pub sheet: String,
    pub rows: Vec<Vec<String>>,
    /// True when rows or columns past the limit were left out.
    pub truncated: bool,
}

/// Body of `GET /api/projects/{id}/git/status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GitStatus {
    /// The current branch, or the short commit when `detached`; `None`
    /// only when git cannot tell.
    pub branch: Option<String>,
    pub detached: bool,
    /// Files with staged changes.
    pub staged: u32,
    /// Files with changes not staged, including new files.
    pub changed: u32,
}

/// Body of `POST /api/projects/{id}/git/branch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateBranchRequest {
    pub name: String,
}

/// Body of `POST /api/projects/{id}/git/commit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommitRequest {
    pub message: String,
}

/// A commit just made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommitResult {
    /// The short commit id.
    pub sha: String,
    /// The first line of the message.
    pub summary: String,
}

/// A branch just pushed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PushResult {
    pub remote: String,
    /// The remote's URL, as git knows it.
    pub url: String,
    pub branch: String,
}

/// A file with changes not yet committed, as git sees it (`GET
/// /api/projects/{id}/git/changes`, Issue #627).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkingChange {
    /// `/`-separated, relative to the folder.
    pub path: String,
    /// Some of its changes are staged.
    pub staged: bool,
    /// Some of its changes are not staged, or it is a new file.
    pub unstaged: bool,
    /// Git does not track it yet.
    pub untracked: bool,
    /// Unified diff of the file against the last commit; empty for a file
    /// git cannot show as text.
    pub diff: String,
    pub additions: u32,
    pub deletions: u32,
}

/// Body of `POST /api/projects/{id}/git/stage`: stage one file's changes,
/// or with `staged` false take them back out of the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StageRequest {
    pub path: String,
    pub staged: bool,
}

/// Body of `POST /api/projects/{id}/git/discard`: throw away one file's
/// uncommitted changes, deleting it when git does not track it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DiscardRequest {
    pub path: String,
}

/// Body of `PUT /api/projects/{id}/file`: save an existing text file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveFileRequest {
    pub path: String,
    pub content: String,
}

/// One line that matched a search of the folder's files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchMatch {
    pub path: String,
    /// 1-based.
    pub line: u32,
    /// The line, cut to a readable length.
    pub text: String,
    /// The workspace repository the file is in, by name, when it is not the
    /// project's own folder (#502).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repository: Option<String>,
}

/// Body of `PUT /api/projects/{id}/workspace`: the other repositories in the
/// project's workspace, in order (#502).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetWorkspaceRequest {
    pub repository_ids: Vec<String>,
}

/// Where a project's sessions run their commands (PRD 2.0 §8.2, #516):
/// body of `GET /api/projects/{id}/execution`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExecutionBackend {
    /// The Docker image commands run in; `None` for the local sandbox.
    pub docker_image: Option<String>,
    /// Whether a Docker daemon answers on this host.
    pub docker_available: bool,
}

/// Body of `PUT /api/projects/{id}/execution`: a Docker image, or `None`
/// to go back to the local sandbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetExecutionBackendRequest {
    #[serde(default)]
    pub docker_image: Option<String>,
}

/// Body of `GET /api/projects/{id}/search?q=`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchResults {
    pub matches: Vec<SearchMatch>,
    /// True when more lines matched than were listed.
    pub truncated: bool,
}

/// Body of `POST /api/sessions/{id}/commit-message`: the agent's draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommitMessageDraft {
    pub message: String,
}

/// Body of `POST /api/sessions/{id}/pull-request`: the pull request just
/// opened on the project's GitHub remote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PullRequestResult {
    /// Its page on GitHub.
    pub url: String,
    #[ts(type = "number")]
    pub number: i64,
}

/// Where a session's pull request stands on GitHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PullRequestState {
    Open,
    /// Open, but marked as a draft.
    Draft,
    Merged,
    /// Closed without being merged.
    Closed,
}

/// Body of `GET /api/sessions/{id}/pull-request`: the pull request opened
/// from the session, as GitHub reports it now (PRD §6.2 Pull requests).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionPullRequest {
    #[ts(type = "number")]
    pub number: i64,
    /// Its page on GitHub.
    pub url: String,
    pub title: String,
    pub state: PullRequestState,
}

/// Where a provider's API key comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum KeySource {
    /// Saved in Settings, encrypted on this machine.
    Settings,
    /// Taken from an environment variable such as `ANTHROPIC_API_KEY`.
    Environment,
}

/// What a local API key may do (Issue #479).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ApiKeyScope {
    /// List the models (`GET /v1/models`).
    Models,
    /// Chat with them (`POST /v1/chat/completions`).
    Chat,
    /// Use Ingenious as an MCP server at `/mcp` (Issue #481).
    Mcp,
}

impl ApiKeyScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Models => "models",
            Self::Chat => "chat",
            Self::Mcp => "mcp",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "models" => Some(Self::Models),
            "chat" => Some(Self::Chat),
            "mcp" => Some(Self::Mcp),
            _ => None,
        }
    }
}

/// A key for the local OpenAI-compatible API, as Settings shows it: never
/// the key itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApiKey {
    pub id: String,
    pub name: String,
    /// The key's first characters, to tell keys apart.
    pub prefix: String,
    pub scopes: Vec<ApiKeyScope>,
    /// Requests allowed per minute.
    pub rate_limit_per_minute: u32,
    /// Milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub last_used_at: Option<i64>,
}

/// Body of `POST /api/settings/api-keys`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateApiKeyRequest {
    pub name: String,
    pub scopes: Vec<ApiKeyScope>,
    pub rate_limit_per_minute: u32,
}

/// Answer to `POST /api/settings/api-keys`: the key, shown this once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreatedApiKey {
    pub key: String,
    pub record: ApiKey,
}

/// Body of `GET /api/settings/ollama`: where Ollama is and what it serves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OllamaStatus {
    pub base_url: String,
    /// False when Ollama did not answer at `base_url`.
    pub reachable: bool,
    /// The models pulled into Ollama, as the model picker lists them.
    pub models: Vec<String>,
}

/// Body of `PUT /api/settings/ollama`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateOllamaRequest {
    pub base_url: String,
}

/// A model provider's API key as Settings shows it: never the key itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProviderKeyStatus {
    pub provider: String,
    pub name: String,
    /// One line on what the provider offers.
    pub description: String,
    /// The key's last four characters, when one is set.
    pub hint: Option<String>,
    pub source: Option<KeySource>,
    /// The environment variable that can hold this provider's key; empty for
    /// a custom provider.
    pub env_var: String,
    /// True for a provider the user added.
    pub custom: bool,
    /// The base URL the user set, if any.
    pub base_url: Option<String>,
    /// The base URL used when the user sets none.
    pub default_base_url: String,
    /// The model list the user set, if any.
    pub models: Option<Vec<ProviderModel>>,
    /// The models offered when the user sets none.
    pub default_models: Vec<ProviderModel>,
    /// Whether the key is good, as of the last save or key test. `None` when
    /// there is no key, or a key from the environment has not been tested.
    pub key_valid: Option<bool>,
}

/// A model a provider serves, by id and display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProviderModel {
    pub id: String,
    pub name: String,
    /// How many tokens the model's context holds, as saved before `details`
    /// existed; a fetched model list fills `details` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub context_window: Option<u64>,
    /// The figures the provider's model list reported, each with its source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub details: Option<ModelDetails>,
}

/// What the user changed about a provider, as it is saved. `None` means use
/// the provider's own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCustomization {
    pub base_url: Option<String>,
    pub models: Option<Vec<ProviderModel>>,
}

/// Body of `PUT /api/settings/providers/{id}/customization`. A new base URL is
/// checked before it is saved, with `key` when the form holds one; this request
/// never stores the key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetProviderCustomizationRequest {
    pub base_url: Option<String>,
    pub models: Option<Vec<ProviderModel>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub key: Option<String>,
}

/// Body of `POST /api/settings/providers/{id}/models/fetch`: what the form
/// currently shows, which may not be saved yet. Never stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FetchModelsRequest {
    pub base_url: Option<String>,
    pub key: Option<String>,
}

/// The wire format a custom provider speaks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ApiProtocol {
    #[default]
    OpenaiChat,
    OpenaiResponses,
    AnthropicMessages,
}

/// Body of `POST /api/settings/custom-providers/models`: what the form for a
/// new custom provider shows. Never stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FetchCustomModelsRequest {
    pub base_url: String,
    pub protocol: ApiProtocol,
    pub key: String,
}

/// Body of `POST /api/settings/custom-providers`: an API the user adds by its
/// base URL and protocol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AddCustomProviderRequest {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub protocol: ApiProtocol,
    pub key: String,
    /// The models to offer, the default first.
    pub models: Vec<ProviderModel>,
}

/// Body of `POST /api/settings/providers/{id}/key/test`: whether the provider
/// accepted its key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProviderKeyTest {
    pub ok: bool,
    /// Why the test failed, in the provider's words where it gave a reason.
    pub message: Option<String>,
}

/// Body of `PUT /api/settings/providers/{id}/key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetProviderKeyRequest {
    pub key: String,
}

/// The GitHub connection as Settings shows it (`GET /api/settings/github`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GitHubConnection {
    pub connected: bool,
    /// The connected account's login.
    pub login: Option<String>,
}

/// Body of `PUT /api/settings/github`: a personal access token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConnectGitHubRequest {
    pub token: String,
}

/// The GitLab connection as Settings shows it (`GET /api/settings/gitlab`,
/// #544).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GitLabConnection {
    pub connected: bool,
    /// The connected account's username.
    pub username: Option<String>,
    /// The GitLab address, such as `https://gitlab.com`.
    pub url: String,
}

/// Body of `PUT /api/settings/gitlab`: a personal access token and, for a
/// self-managed GitLab, its address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConnectGitLabRequest {
    pub token: String,
    #[serde(default)]
    pub url: Option<String>,
}

/// A shell a terminal can run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TerminalShell {
    /// The executable's name, as a tab shows it.
    pub name: String,
    pub path: String,
}

/// Body of `GET /api/terminal/shells`: the installed shells, the default
/// first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TerminalShells {
    pub shells: Vec<TerminalShell>,
}

/// What the browser sends on a project's terminal socket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TerminalInput {
    /// Keystrokes for the shell.
    Input {
        data: String,
    },
    Resize {
        cols: u16,
        rows: u16,
    },
}

/// Text frames the server sends on a terminal socket; output itself
/// arrives as binary frames.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TerminalNotice {
    /// The shell exited; reconnect to start a new one.
    Exit,
}

/// The body of every failed API response. `error` is English; a UI that
/// knows `code` shows its own text for it, filled from `params`, and falls
/// back to `error` for a code it does not know.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApiError {
    pub error: String,
    /// A stable name for the failure, such as `session_not_found`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub code: Option<String>,
    /// Values the localized text fills in, such as a file's path.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    #[ts(as = "Option<std::collections::BTreeMap<String, String>>", optional)]
    pub params: std::collections::BTreeMap<String, String>,
}

fn offer_tools() -> bool {
    true
}

/// An image attached to a message in the composer (PRD §6.1 Image input).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ImageAttachment {
    /// The file's name, such as `mockup.png`.
    pub name: String,
    /// `image/png`, `image/jpeg`, `image/gif` or `image/webp`.
    pub media_type: String,
    /// The image's bytes, base64-encoded.
    pub data: String,
}

/// An image a message carried, as the session log names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ImageInfo {
    pub name: String,
    pub media_type: String,
    /// The image's size in bytes.
    #[ts(type = "number")]
    pub bytes: u64,
}

/// Messages the browser sends to the server over the session WebSocket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// Start a turn in `session_id` with `text` as the user's message, or
    /// steer the running turn: the agent reads it at its next step.
    SendMessage {
        session_id: String,
        text: String,
        /// False sends the message as a quick answer: the turn offers the
        /// model no tools (PRD §6.2 Chats).
        #[serde(default = "offer_tools", skip_serializing_if = "Clone::clone")]
        #[ts(as = "Option<bool>", optional)]
        tools: bool,
        /// A skill the user ran by name: its instructions go with the
        /// message (PRD §6.1 Skills). `text` may then be empty.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        skill: Option<String>,
        /// Images attached to the message; they reach the model as image
        /// parts (PRD §6.1 Image input). `text` may then be empty.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<ImageAttachment>>", optional)]
        images: Vec<ImageAttachment>,
    },
    /// Stop the running turn in `session_id` at its next step.
    Interrupt { session_id: String },
    /// Restore every file the agent changed in `session_id` to how it was
    /// before the agent's first edit.
    RevertAll { session_id: String },
    /// Answer the approval card for tool call `call_id`.
    AnswerApproval {
        session_id: String,
        call_id: String,
        decision: ApprovalDecision,
        /// For a drafted skill, the folder to save it to: `user` or
        /// `project`; the card's default when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        skill_folder: Option<SkillSource>,
    },
    /// Answer the question card for tool call `call_id`, one answer per
    /// question. An answer with nothing selected and no custom text skips
    /// that question.
    AnswerQuestion {
        session_id: String,
        call_id: String,
        answers: Vec<QuestionAnswer>,
    },
    /// Watch `session_id`'s browser: its page streams to this socket as
    /// `browser_frame` messages until detached or closed (PRD §6.2
    /// Workspace panel).
    BrowserAttach { session_id: String },
    /// Stop watching `session_id`'s browser. The agent and its browser go
    /// on.
    BrowserDetach { session_id: String },
    /// Take control of `session_id`'s browser, pausing the agent's browser
    /// tools, or hand it back (PRD §6.2 Workspace panel).
    BrowserControl {
        session_id: String,
        action: BrowserControlAction,
    },
    /// A click, pointer move, scroll or key the user made on the Browser
    /// tab while holding control, for the page.
    BrowserInput {
        session_id: String,
        input: BrowserInput,
    },
}

/// What a `browser_control` message does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BrowserControlAction {
    Take,
    HandBack,
}

/// Input for the page of the agent's browser. A pointer position is in
/// the pixels of the frame the user saw, `width` by `height`; the agent
/// scales it to the page's viewport.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BrowserInput {
    Mouse {
        event: MouseEventKind,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        #[serde(default)]
        button: MouseButton,
        /// 1 for a click, 2 for a double click.
        #[serde(default)]
        click_count: u32,
        /// How far a wheel event scrolls, in the frame's pixels.
        #[serde(default)]
        delta_x: i32,
        #[serde(default)]
        delta_y: i32,
        /// Alt 1, Ctrl 2, Meta 4, Shift 8, as the DevTools Protocol counts
        /// them.
        #[serde(default)]
        modifiers: u32,
    },
    Key {
        event: KeyEventKind,
        /// The key's value, such as `a` or `Enter`.
        key: String,
        /// The physical key, such as `KeyA`.
        code: String,
        /// The text the key types, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        text: Option<String>,
        /// The Windows virtual key code, such as 13 for Enter.
        #[serde(default)]
        key_code: u32,
        #[serde(default)]
        modifiers: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MouseEventKind {
    Down,
    Up,
    Move,
    Wheel,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    #[default]
    None,
    Left,
    Middle,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum KeyEventKind {
    Down,
    Up,
}

/// Messages the server sends over the session WebSocket besides session
/// events. They are not written to the session log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// A frame of the page the agent's browser shows, sent to sockets
    /// attached to `session_id` (PRD §6.2 Workspace panel).
    BrowserFrame {
        session_id: String,
        /// The page's address.
        url: String,
        /// The frame as a base64-encoded JPEG.
        data: String,
    },
    /// A new Activity Inbox event, sent to every socket (PRD 2.0 §6.2).
    InboxEvent { event: InboxEvent },
    /// The shared interface preferences changed on some surface, sent to
    /// every socket so the others follow (PRD 2.0 §5.2 FR2).
    InterfaceChanged { preferences: InterfacePreferences },
}

/// Interface preferences every connected surface shares
/// (`GET`/`PUT /api/settings/interface`, PRD 2.0 §5.2 FR2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InterfacePreferences {
    /// The chosen language as a BCP 47 code, such as `ta` or `zh-Hans`;
    /// absent until someone picks one, when each surface follows its
    /// system language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub language: Option<String>,
}

/// A file the agent changed in a session and its diff from before the
/// first change (`GET /api/sessions/{id}/changes`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FileChange {
    pub path: String,
    pub diff: String,
    pub additions: u32,
    pub deletions: u32,
}

/// A session's transcript as exported (`GET /api/sessions/{id}/transcript`,
/// PRD §6.1 Sessions and resume): its logged events in order, holding its
/// messages, tool calls and their results, without the streamed pieces
/// the settled events repeat.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SessionTranscript {
    pub session_id: String,
    /// `None` for a chat, which has no project (PRD §6.2 Chats).
    pub project_id: Option<String>,
    pub title: String,
    /// Milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub exported_at: u64,
    /// True when a turn was still running: the transcript ends mid-turn.
    pub running: bool,
    pub events: Vec<SessionEnvelope>,
}

/// A session's totals for the metrics under the composer and the
/// Statistics view (`GET /api/sessions/{id}/stats`, ADR 0012), folded from
/// its whole log.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionStats {
    pub turns: u32,
    /// Model requests that settled.
    pub steps: u32,
    /// Steps whose provider reported the tokens they used; with steps but
    /// none of these, the provider reports no usage.
    pub usage_steps: u32,
    /// Summed token usage over every step and summary request that
    /// reported it.
    pub usage: Usage,
    /// Summed time from each step's start to its settled reply.
    #[ts(type = "number")]
    pub model_ms: u64,
    /// Summed time tool calls ran.
    #[ts(type = "number")]
    pub tool_ms: u64,
    /// Summed time to the first token, over `ttft_steps` steps.
    #[ts(type = "number")]
    pub ttft_ms: u64,
    pub ttft_steps: u32,
    /// Summed generation time and output tokens over steps that report
    /// both, for the output speed.
    #[ts(type = "number")]
    pub decode_ms: u64,
    #[ts(type = "number")]
    pub decode_tokens: u64,
    /// The prompt size of the latest request: its input, cache reads and
    /// cache writes; after a compaction, the summary's size until the next
    /// request.
    #[ts(type = "number")]
    pub last_context_tokens: u64,
    /// The latest request's model context window, when known.
    #[ts(type = "number | null")]
    pub context_window: Option<u64>,
    /// What the reported usage would cost at each model's prices, in
    /// millionths of a US dollar: an estimate. `None` when no usage was
    /// reported or a price the usage needs is unknown.
    #[serde(default)]
    #[ts(type = "number | null")]
    pub estimated_cost: Option<u64>,
}

/// One question the agent asks with `ask_user_question`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Question {
    /// Stable id, echoed in the answer.
    pub id: String,
    pub question: String,
    /// A short heading such as "Confirm".
    #[serde(default)]
    pub header: Option<String>,
    #[serde(default)]
    pub options: Vec<QuestionOption>,
    /// Whether the user may pick more than one option.
    #[serde(default)]
    pub multi_select: bool,
}

/// A choice offered for a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QuestionOption {
    pub label: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// The user's answer to one question: the option labels picked and any
/// text typed instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QuestionAnswer {
    pub id: String,
    #[serde(default)]
    pub selected: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub custom: Option<String>,
}

/// One entry of the agent's plan (`todo_write`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TodoItem {
    pub content: String,
    pub status: TodoStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TodoStatus {
    Pending,
    InProgress,
    Completed,
}

/// What an approval card asks about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalKind {
    Edit,
    Command,
    /// A skill the agent drafted, to save (PRD §6.1 Skills). Asked in
    /// every approval mode.
    Skill,
    /// A new tab the agent wants to open in the user's own browser (PRD
    /// §6.1 Browser, Use my browser). Asked in every approval mode, for
    /// every tab; it cannot be always allowed.
    BrowserTab,
    /// A page on a domain the WebFetch settings ask about first (PRD 2.0
    /// §8.5). Asked in every approval mode.
    WebFetch,
}

/// Which sites the agent's WebFetch may read (PRD 2.0 §8.5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WebFetchMode {
    /// Any public site but the blocked ones.
    #[default]
    AnySite,
    /// Only the allowed sites.
    AllowedOnly,
}

/// The WebFetch settings. A domain in a list covers its subdomains too;
/// blocked wins over allowed, and an ask-first domain shows an approval
/// card in every approval mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WebFetchPolicy {
    #[serde(default)]
    pub mode: WebFetchMode,
    #[serde(default)]
    pub allow: Vec<String>,
    #[serde(default)]
    pub deny: Vec<String>,
    #[serde(default)]
    pub ask: Vec<String>,
    /// How long a fetched page is kept; zero keeps nothing.
    pub cache_minutes: u32,
    /// The most kilobytes read from one page.
    pub max_kb: u32,
}

impl Default for WebFetchPolicy {
    fn default() -> Self {
        Self {
            mode: WebFetchMode::AnySite,
            allow: Vec::new(),
            deny: Vec::new(),
            ask: Vec::new(),
            cache_minutes: 15,
            max_kb: 5_000,
        }
    }
}

/// What became of one WebFetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WebFetchOutcome {
    Fetched,
    /// Read from the kept copy.
    Cached,
    /// Refused by the domain lists.
    Blocked,
    /// The user denied the approval card.
    Declined,
    Failed,
}

/// One line of the WebFetch audit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WebFetchRecord {
    /// When, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub at: u64,
    pub session_id: String,
    pub url: String,
    pub outcome: WebFetchOutcome,
}

/// The registry a package an install command adds comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PackageEcosystem {
    Npm,
    Cargo,
    Pypi,
}

/// Why a package in an install command is worth a second look (PRD 2.0
/// §8.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PackageConcern {
    /// On the local list of known-malicious packages.
    Flagged,
    /// One slip away from a widely used package it is not.
    LooksLike { popular: String },
    /// The project's lockfile says it runs a script when installed.
    InstallScript,
}

/// One package an approval card asks the user to check before the
/// command that installs it runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PackageWarning {
    pub ecosystem: PackageEcosystem,
    pub package: String,
    pub concern: PackageConcern,
}

/// The user's answer to an approval card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    Approve,
    Deny,
    /// Approve, and approve this exact command (or edits to this file)
    /// without asking for the rest of the session.
    AlwaysAllow,
}

/// The sandbox a session's commands run in, as the session header shows
/// it (PRD §6.1 Sandbox).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SandboxInfo {
    /// `sandbox-exec`, `bubblewrap`, `none` or `unavailable`.
    pub name: String,
    /// True when commands are confined.
    pub active: bool,
    /// Folders commands may write to.
    pub writable: Vec<String>,
    pub network: bool,
    /// Why commands cannot run, when the sandbox is unavailable.
    pub problem: Option<String>,
    /// True when the agent's browser tools work in tabs of the user's own
    /// browser (PRD §6.1 Browser); off by default.
    #[serde(default)]
    pub use_my_browser: bool,
}

/// Which output stream of a command a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum OutputStream {
    Stdout,
    Stderr,
}

/// Events the server streams to the browser while a session runs.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEvent {
    /// A new session's starting settings: its folder, model, approval mode
    /// and sandbox. Logged once, when the session is created.
    SessionStarted {
        session_id: String,
        cwd: String,
        provider: String,
        model: String,
        approval_mode: ApprovalMode,
        sandbox: Option<SandboxInfo>,
    },
    /// The user's message, as the agent accepted it (a new turn or a steer).
    UserMessage {
        session_id: String,
        text: String,
        /// How it reached the agent; `human` in logs written before ADR 0012.
        #[serde(default)]
        source: MessageSource,
        /// The images attached to it, by name (PRD §6.1 Image input).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<ImageInfo>>", optional)]
        images: Vec<ImageInfo>,
    },
    /// What the next model request is sent with; logged for the session's
    /// first request and whenever the provider, model, reply cap or tool
    /// set changes. Never holds keys or HTTP headers.
    RequestHeader {
        session_id: String,
        provider: String,
        model: String,
        max_tokens: Option<u32>,
        tools: Vec<ToolSchema>,
        reason: HeaderReason,
    },
    /// The model the next requests go to and its context window, when
    /// known; logged with every `RequestHeader`.
    RequestContext {
        session_id: String,
        provider: String,
        model: String,
        #[ts(type = "number | null")]
        context_window: Option<u64>,
    },
    /// The system prompt the next requests carry; logged when it changes.
    /// Empty text means the requests carry none.
    SystemPrompt {
        session_id: String,
        text: String,
    },
    /// The session switched model; it applies from the next request.
    ModelChanged {
        session_id: String,
        from: Option<ModelRef>,
        to: ModelRef,
    },
    /// The session's title was set, by its first message or by the user.
    SessionTitle {
        session_id: String,
        title: String,
        source: TitleSource,
    },
    /// A turn began; turns are numbered from 1 within a session. Logs
    /// written before turn numbers have `turn: 0`.
    TurnStarted {
        session_id: String,
        #[serde(default)]
        turn: u32,
        /// The turn answers with no tools, as the user asked (PRD §6.2
        /// Chats); absent for an ordinary turn.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        quick_answer: bool,
        /// The project agent the turn runs as (PRD §6.2 Composer); absent
        /// for the default agent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        agent: Option<String>,
        /// The chat's search mode for this answer (issue #465); absent
        /// outside chats.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        search_mode: Option<SearchMode>,
    },
    /// One model request of a turn began; steps are numbered from 1.
    StepStarted {
        session_id: String,
        turn: u32,
        step: u32,
    },
    /// A step's model reply settled and its tool calls returned (ADR 0012).
    StepEnded {
        session_id: String,
        turn: u32,
        step: u32,
        /// Token usage the provider reported; `None` when it reported none.
        #[serde(default)]
        usage: Option<Usage>,
        /// Step start to the first streamed delta.
        #[serde(default)]
        #[ts(type = "number | null")]
        first_token_ms: Option<u64>,
        /// First streamed delta to the settled reply.
        #[serde(default)]
        #[ts(type = "number | null")]
        generation_ms: Option<u64>,
    },
    /// A piece of the model's reasoning in step `step`, as it streams.
    ReasoningDelta {
        session_id: String,
        turn: u32,
        step: u32,
        chunk: String,
    },
    /// A step's settled assistant message: its content blocks (text,
    /// reasoning, tool calls), the provider and model that wrote it, and
    /// the tokens it used.
    AssistantMessage {
        session_id: String,
        turn: u32,
        step: u32,
        content: Vec<serde_json::Value>,
        provider: String,
        model: String,
        #[serde(default)]
        usage: Option<Usage>,
    },
    /// A model request of step `step` that failed or was stopped before
    /// its reply settled.
    AssistantAttempt {
        session_id: String,
        turn: u32,
        step: u32,
        error: String,
    },
    /// Up to three questions the user might ask next, suggested after an
    /// answer in a chat (PRD 2.0 §7, issue #471).
    FollowUps {
        session_id: String,
        /// The turn whose answer they follow.
        turn: u32,
        questions: Vec<String>,
        /// Tokens the suggestion request used; `None` when not reported.
        #[serde(default)]
        usage: Option<Usage>,
    },
    /// The session's conversation so far was summarised, and later requests
    /// send the summary in its place (PRD §6.1 Context management).
    Compacted {
        session_id: String,
        trigger: CompactionTrigger,
        summary: String,
        /// Tokens the summary request used; `None` when not reported.
        #[serde(default)]
        usage: Option<Usage>,
        /// About how many tokens the conversation held before and after
        /// the summary replaced it; `None` in logs written before them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(type = "number | null", optional)]
        tokens_before: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(type = "number | null", optional)]
        tokens_after: Option<u64>,
    },
    /// The user undid their last message: it and everything after it
    /// leave the conversation, and the next turn starts from what came
    /// before it (PRD §6.1 Sessions and resume).
    MessageUndone {
        session_id: String,
    },
    /// A turn ended, and why. Replaces `Done`, `Interrupted` and the
    /// turn-ending `Error` in logs written since ADR 0012.
    TurnEnded {
        session_id: String,
        turn: u32,
        reason: TurnEndReason,
    },
    Output {
        session_id: String,
        chunk: String,
    },
    /// The agent called a tool; `call_id` pairs it with its result.
    ToolCall {
        session_id: String,
        call_id: String,
        name: String,
        args: serde_json::Value,
        /// The turn and step that made the call; 0 in logs written before
        /// ADR 0012.
        #[serde(default)]
        turn: u32,
        #[serde(default)]
        step: u32,
    },
    /// A line of output from a running command, sent as it is produced.
    ToolOutput {
        session_id: String,
        call_id: String,
        stream: OutputStream,
        text: String,
    },
    ToolResult {
        session_id: String,
        call_id: String,
        output: String,
        is_error: bool,
        /// The exit code of a shell command; `None` for other tools and
        /// for a command that did not exit normally.
        #[serde(default)]
        exit_code: Option<i32>,
        /// Structured details of the result for the UI, such as the line
        /// numbers of a read; `None` for failures and older logs.
        #[serde(default)]
        meta: Option<serde_json::Value>,
        /// When the tool started and finished running, in milliseconds
        /// since the Unix epoch; 0 in logs written before ADR 0012.
        #[serde(default)]
        #[ts(type = "number")]
        started_at: u64,
        #[serde(default)]
        #[ts(type = "number")]
        ended_at: u64,
    },
    /// A tool call a helper agent made (PRD §6.1 Subagents), recorded in
    /// the session that asked for the helper, under the turn and step of
    /// its `subagent` call `helper_call_id`.
    HelperToolCall {
        session_id: String,
        helper_call_id: String,
        /// The helper's name in this session, such as "Helper 2".
        helper: String,
        call_id: String,
        name: String,
        args: serde_json::Value,
        turn: u32,
        step: u32,
        /// The helper's own step that made the call.
        helper_step: u32,
    },
    /// The result of a helper's tool call `call_id`.
    HelperToolResult {
        session_id: String,
        helper_call_id: String,
        helper: String,
        call_id: String,
        output: String,
        is_error: bool,
        exit_code: Option<i32>,
        #[ts(type = "number")]
        started_at: u64,
        #[ts(type = "number")]
        ended_at: u64,
    },
    /// A file the agent changed this session, as a unified diff from its
    /// content before the agent's first edit.
    FileChanged {
        session_id: String,
        path: String,
        diff: String,
        additions: u32,
        deletions: u32,
    },
    /// The agent's file changes were undone; `paths` are the files restored.
    ChangesReverted {
        session_id: String,
        paths: Vec<String>,
    },
    /// A session error outside a turn, such as a message the agent could
    /// not accept. Older logs also end failed turns with it.
    Error {
        session_id: String,
        message: String,
    },
    /// A turn finished. Logs written before ADR 0012 only.
    Done {
        session_id: String,
    },
    /// The user stopped the turn before it finished. Logs written before
    /// ADR 0012 only.
    Interrupted {
        session_id: String,
    },
    /// The session's approval mode changed; it applies to the next action.
    ApprovalModeChanged {
        session_id: String,
        mode: ApprovalMode,
    },
    /// The session switched between Plan and Build; it applies from the
    /// next message.
    WorkModeChanged {
        session_id: String,
        mode: WorkMode,
    },
    /// A snapshot of the session's working tree was taken.
    CheckpointCreated {
        session_id: String,
        checkpoint: Checkpoint,
    },
    /// The user put the working tree back as it was at checkpoint
    /// `number`; `saved` is the checkpoint taken just before, which undoes it.
    CheckpointRestored {
        session_id: String,
        number: u32,
        saved: u32,
    },
    /// The agent waits for the user to approve tool call `call_id`: the
    /// exact command, or the file and the diff the edit would make. For a
    /// skill, `path` is its name and `diff` holds its files.
    ApprovalRequested {
        session_id: String,
        call_id: String,
        kind: ApprovalKind,
        command: Option<String>,
        path: Option<String>,
        diff: Option<String>,
        /// The skills folders a drafted skill may be saved to, the default
        /// first; empty for any other approval.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<SkillSource>>", optional)]
        skill_folders: Vec<SkillSource>,
        /// For a skill, true when the draft updates an existing skill, in
        /// its own folder, rather than creating one.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        skill_update: bool,
        /// For a command, the packages it installs that the supply chain
        /// check flagged. Any warning makes the card show in every
        /// approval mode.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<PackageWarning>>", optional)]
        package_warnings: Vec<PackageWarning>,
    },
    /// The approval card for `call_id` was answered (a stopped turn counts
    /// as denied).
    ApprovalResolved {
        session_id: String,
        call_id: String,
        decision: ApprovalDecision,
    },
    /// The session's sandbox or writable folders changed.
    SandboxChanged {
        session_id: String,
        sandbox: SandboxInfo,
    },
    /// The agent replaced its plan with `todos` (tool call `call_id`).
    TodosUpdated {
        session_id: String,
        call_id: String,
        todos: Vec<TodoItem>,
    },
    /// The agent opened the session's Preview tab on `port` at `path` (a
    /// page inside the app, starting with `/`) with `preview_open` (tool
    /// call `call_id`; PRD §6.2 Workspace panel).
    PreviewOpened {
        session_id: String,
        call_id: String,
        port: u16,
        path: String,
    },
    /// The agent published a self-contained page with `publish_artifact`
    /// (tool call `call_id`, PRD 2.0 §11), or a new version of the artifact
    /// `artifact_id`; the page is served at `url`.
    ArtifactPublished {
        session_id: String,
        call_id: String,
        artifact_id: String,
        title: String,
        version: u32,
        url: String,
    },
    /// The user took control of the agent's browser: its browser tools wait
    /// until it is handed back (PRD §6.2 Workspace panel).
    BrowserControlTaken {
        session_id: String,
    },
    /// The user handed the browser back; the agent goes on from the page
    /// as the user left it.
    BrowserControlReturned {
        session_id: String,
    },
    /// The agent waits for the user to answer `questions` (tool call
    /// `call_id`).
    QuestionAsked {
        session_id: String,
        call_id: String,
        questions: Vec<Question>,
    },
    /// The question card for `call_id` was answered; `None` when it was
    /// cancelled because the turn stopped.
    QuestionAnswered {
        session_id: String,
        call_id: String,
        answers: Option<Vec<QuestionAnswer>>,
    },
    /// A local model's request waits its turn behind requests for another
    /// local model (issue #478): `Some(n)` is its place in line, 1 when
    /// next; `None` means it started. Not kept in the transcript.
    ModelQueued {
        session_id: String,
        position: Option<u32>,
    },
    /// The agent loaded a skill's instructions (PRD §6.1 Skills): with
    /// `skill_load` (tool call `call_id`) or because the user ran it.
    SkillLoaded {
        session_id: String,
        name: String,
        source: SkillSource,
        /// The skill's folder.
        path: String,
        /// The `skill_load` call that loaded it; absent when the user ran it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        call_id: Option<String>,
    },
}

/// An installed skill (PRD §6.1 Skills), as the composer's `/` list and
/// Settings show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Skill {
    /// Names the skill in `/api/skills/{id}`: its source, its project for
    /// a project skill, and its name.
    pub id: String,
    pub name: String,
    pub description: String,
    pub source: SkillSource,
    /// The skill's folder.
    pub path: String,
    pub enabled: bool,
    /// The project a project skill belongs to, and its name.
    pub project_id: Option<String>,
    pub project: Option<String>,
}

/// Body of `PATCH /api/skills/{id}`: turns a skill on or off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetSkillEnabledRequest {
    pub enabled: bool,
}

/// A saved version of a skill (PRD §6.1 Skills), as
/// `GET /api/skills/{id}/versions` lists it, oldest first; the last is the
/// skill as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SkillVersion {
    pub id: String,
    /// Milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub saved_at: i64,
    /// The session whose agent saved it, and its title; absent for the
    /// skill as it was before its first saved change, and for a restore.
    pub session_id: Option<String>,
    pub session_title: Option<String>,
    /// The version this one restored, when the user restored one.
    pub restored_from: Option<String>,
}

/// One file of a skill version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SkillVersionFile {
    /// Inside the skill's folder, e.g. `SKILL.md`.
    pub path: String,
    pub content: String,
}

/// `GET /api/skills/{id}/versions/{v}`: a version's files and the unified
/// diff to it from another version, by default the one before it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SkillVersionDetail {
    pub version: SkillVersion,
    pub files: Vec<SkillVersionFile>,
    /// The version the diff starts from; absent when the diff shows every
    /// file as added.
    pub compared_with: Option<String>,
    pub diff: String,
}

/// Where a skill comes from (PRD §6.1 Skills).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SkillSource {
    /// The project's `.agents/skills/`.
    Project,
    /// The user's skills folder, `~/.agents/skills/`.
    User,
    /// A skill that ships with Ingenious.
    BuiltIn,
}

/// Whether an extension (an MCP server or a plugin) is usable (PRD §6.1
/// MCP tools).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionState {
    /// Being started; its tools are not offered yet.
    Starting,
    /// Its tools are offered to the agent.
    Ready,
    /// It could not be started, and adds no tools.
    Failed,
}

/// A tool an extension adds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExtensionToolInfo {
    /// The extension's own name for it.
    pub name: String,
    /// The name the agent sees, such as `mcp__docs__search`.
    pub offered_as: String,
    pub description: String,
}

/// How Ingenious reaches an MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum McpTransport {
    /// A program Ingenious starts, talking over its standard input and output.
    Stdio {
        command: String,
        #[serde(default)]
        args: Vec<String>,
    },
    /// A remote server's Streamable HTTP endpoint.
    Http { url: String },
}

/// One sign-in value of an MCP server: an environment variable for a
/// program, a request header for a remote server. Stored encrypted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct McpSecretInput {
    pub name: String,
    /// The value; `None` keeps the one saved under this name.
    pub value: Option<String>,
}

/// Body of `POST /api/settings/mcp-servers` and `PUT .../{id}`. On a
/// change, a saved sign-in value not listed is removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveMcpServerRequest {
    pub name: String,
    pub transport: McpTransport,
    #[serde(default)]
    pub secrets: Vec<McpSecretInput>,
}

/// A saved sign-in value, shown only by a hint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct McpSecret {
    pub name: String,
    pub hint: String,
}

/// An MCP server configured in Settings, and how it is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct McpServer {
    pub id: String,
    pub name: String,
    pub transport: McpTransport,
    pub secrets: Vec<McpSecret>,
    pub state: ExtensionState,
    /// Why it failed. Beside `ready`, why the last start failed while the
    /// earlier connection stays in use.
    pub error: Option<String>,
    pub tools: Vec<ExtensionToolInfo>,
}

/// A plugin found in the plugins folder (PRD §6.2 Plugin architecture).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Plugin {
    /// Its folder's name, which names its tools (`plugin__<id>__<tool>`).
    pub id: String,
    pub name: String,
    pub description: String,
    /// Its folder.
    pub path: String,
    /// `ready` when it loaded, `failed` when it did not.
    pub state: ExtensionState,
    /// Why it failed to load.
    pub error: Option<String>,
    pub tools: Vec<ExtensionToolInfo>,
    /// The model providers it adds.
    pub providers: Vec<PluginProvider>,
    /// What its package manifest says it may do; its hooks get no more
    /// (#525).
    pub permissions: Vec<String>,
    /// `id@version` when it carries a package manifest.
    pub package: Option<String>,
    /// How many hooks it runs around tool calls.
    #[ts(type = "number")]
    pub hooks: u32,
}

/// The plugins a package registry offers (#525), with what is installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PluginCatalogue {
    /// The registry read, when one is set (`INGENIOUS_REGISTRY`).
    pub registry: Option<String>,
    /// Why the registry could not be read.
    pub problem: Option<String>,
    pub plugins: Vec<CataloguePlugin>,
}

/// One plugin package in the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CataloguePlugin {
    /// Its package id.
    pub id: String,
    pub name: String,
    pub description: String,
    /// Its newest version.
    pub version: String,
    /// What it asks to be allowed to do.
    pub permissions: Vec<String>,
    /// The version installed, if any.
    pub installed: Option<String>,
    /// Installed and not switched off.
    pub enabled: bool,
    /// Installed, switched on, with every permission granted, and its
    /// integrity checked, so it loads.
    pub loaded: bool,
}

/// Installs a plugin from the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InstallPluginRequest {
    /// Accept a package no trusted key signed.
    #[serde(default)]
    pub allow_unsigned: bool,
}

/// A model provider a plugin adds; its models join the model catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PluginProvider {
    /// The id it is registered under (`plugin__<plugin>__<provider>`).
    pub id: String,
    pub name: String,
    /// Its models' names.
    pub models: Vec<String>,
}

/// The plugins folder and the plugins found in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PluginList {
    pub folder: String,
    pub plugins: Vec<Plugin>,
}

/// The MCP servers and plugins after a reload (PRD §6.1 MCP tools, §6.2
/// Plugin architecture). One that failed to reload says why, and keeps its
/// earlier version in use when it had one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReloadedExtensions {
    pub mcp_servers: Vec<McpServer>,
    pub plugins: PluginList,
}

/// Tokens one model request used, normalized across providers: `input`
/// excludes tokens served from or written to the prompt cache (ADR 0012).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Usage {
    #[ts(type = "number")]
    pub input: u64,
    #[ts(type = "number")]
    pub output: u64,
    #[ts(type = "number")]
    pub cache_read: u64,
    #[ts(type = "number")]
    pub cache_write: u64,
}

/// How a user message reached the agent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MessageSource {
    /// Typed to start a turn.
    #[default]
    Human,
    /// Typed while a turn ran; the agent reads it at its next step.
    Steering,
}

/// A tool as a model request offers it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    /// The JSON Schema of its arguments.
    pub parameters: serde_json::Value,
}

/// Why a `RequestHeader` was logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum HeaderReason {
    /// The session's first request.
    First,
    /// The provider or model changed.
    ModelChanged,
    /// The tool set or reply cap changed.
    ToolsChanged,
}

/// A provider and one of its models.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelRef {
    pub provider: String,
    pub model: String,
}

/// What started a compaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CompactionTrigger {
    /// The user asked for it.
    Manual,
    /// The session neared its model's context window.
    Auto,
}

/// Who set a session's title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TitleSource {
    /// Taken from the session's first message.
    FirstMessage,
    /// Renamed by the user.
    User,
}

/// Why a turn ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TurnEndReason {
    Completed,
    /// The user stopped it.
    Interrupted,
    /// It failed; `code` is a stable identifier such as `PROVIDER_ERROR`.
    Error {
        code: String,
        message: String,
    },
}

/// A session event as sent to the browser: the event's fields plus its
/// per-session sequence number, which starts at 1, and the time it was
/// published.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SessionEnvelope {
    #[ts(type = "number")]
    pub seq: u64,
    /// Milliseconds since the Unix epoch; 0 in logs written before
    /// ADR 0012.
    #[serde(default)]
    #[ts(type = "number")]
    pub ts: u64,
    #[serde(flatten)]
    #[ts(flatten)]
    pub event: SessionEvent,
}

impl SessionEvent {
    pub fn session_id(&self) -> &str {
        match self {
            Self::UserMessage { session_id, .. }
            | Self::TurnStarted { session_id, .. }
            | Self::StepStarted { session_id, .. }
            | Self::StepEnded { session_id, .. }
            | Self::TurnEnded { session_id, .. }
            | Self::ReasoningDelta { session_id, .. }
            | Self::AssistantMessage { session_id, .. }
            | Self::AssistantAttempt { session_id, .. }
            | Self::Compacted { session_id, .. }
            | Self::FollowUps { session_id, .. }
            | Self::MessageUndone { session_id }
            | Self::RequestHeader { session_id, .. }
            | Self::RequestContext { session_id, .. }
            | Self::SystemPrompt { session_id, .. }
            | Self::ModelChanged { session_id, .. }
            | Self::SessionTitle { session_id, .. }
            | Self::SessionStarted { session_id, .. }
            | Self::Output { session_id, .. }
            | Self::ToolCall { session_id, .. }
            | Self::ToolOutput { session_id, .. }
            | Self::ToolResult { session_id, .. }
            | Self::HelperToolCall { session_id, .. }
            | Self::HelperToolResult { session_id, .. }
            | Self::FileChanged { session_id, .. }
            | Self::ChangesReverted { session_id, .. }
            | Self::Error { session_id, .. }
            | Self::Done { session_id }
            | Self::Interrupted { session_id }
            | Self::ApprovalModeChanged { session_id, .. }
            | Self::WorkModeChanged { session_id, .. }
            | Self::CheckpointCreated { session_id, .. }
            | Self::CheckpointRestored { session_id, .. }
            | Self::ApprovalRequested { session_id, .. }
            | Self::ApprovalResolved { session_id, .. }
            | Self::SandboxChanged { session_id, .. }
            | Self::TodosUpdated { session_id, .. }
            | Self::PreviewOpened { session_id, .. }
            | Self::ArtifactPublished { session_id, .. }
            | Self::BrowserControlTaken { session_id }
            | Self::BrowserControlReturned { session_id }
            | Self::QuestionAsked { session_id, .. }
            | Self::QuestionAnswered { session_id, .. }
            | Self::ModelQueued { session_id, .. }
            | Self::SkillLoaded { session_id, .. } => session_id,
        }
    }
}

/// TypeScript declarations for every type the client exchanges with the
/// server. `scripts/gen-web-types.sh` writes them into the React app
/// (`apps/web/src/protocol/generated/api-types.ts`, #739), and
/// `scripts/check-web-types.sh` fails when that file is out of date.
pub fn typescript_bindings() -> String {
    let cfg = ts_rs::Config::default();
    let decls = [
        serde_json::Value::decl(&cfg),
        Project::decl(&cfg),
        ApprovalMode::decl(&cfg),
        SetApprovalModeRequest::decl(&cfg),
        WorkMode::decl(&cfg),
        SetWorkModeRequest::decl(&cfg),
        SearchMode::decl(&cfg),
        SearchSource::decl(&cfg),
        SearchSettings::decl(&cfg),
        ChatDocument::decl(&cfg),
        Checkpoint::decl(&cfg),
        CreateCheckpointRequest::decl(&cfg),
        CheckpointChange::decl(&cfg),
        RestoreCheckpointRequest::decl(&cfg),
        SandboxPolicyRequest::decl(&cfg),
        SetProjectNetworkRequest::decl(&cfg),
        ProjectRemote::decl(&cfg),
        RemoteCheck::decl(&cfg),
        RemoteSession::decl(&cfg),
        SessionShare::decl(&cfg),
        InboxKind::decl(&cfg),
        InboxEvent::decl(&cfg),
        InterfacePreferences::decl(&cfg),
        SharedSession::decl(&cfg),
        ReplyRating::decl(&cfg),
        TurnRating::decl(&cfg),
        SetRatingRequest::decl(&cfg),
        ReasoningEffort::decl(&cfg),
        SessionModel::decl(&cfg),
        SetSessionModelRequest::decl(&cfg),
        Artifact::decl(&cfg),
        ArtifactVersion::decl(&cfg),
        ArtifactKind::decl(&cfg),
        ArtifactFolder::decl(&cfg),
        ShareRole::decl(&cfg),
        ArtifactShare::decl(&cfg),
        ShareArtifactRequest::decl(&cfg),
        SharedArtifact::decl(&cfg),
        ArtifactComment::decl(&cfg),
        NewArtifactCommentRequest::decl(&cfg),
        OwnerArtifactCommentRequest::decl(&cfg),
        ResolveArtifactCommentRequest::decl(&cfg),
        BranchSessionRequest::decl(&cfg),
        SessionBranch::decl(&cfg),
        SharedArtifactSource::decl(&cfg),
        EditSharedArtifactRequest::decl(&cfg),
        ArtifactFolderRequest::decl(&cfg),
        MoveArtifactRequest::decl(&cfg),
        CreateArtifactFromTemplateRequest::decl(&cfg),
        ArtifactFromTemplate::decl(&cfg),
        WorkItem::decl(&cfg),
        WorkItemState::decl(&cfg),
        WorkSessionStatus::decl(&cfg),
        WorkItemSession::decl(&cfg),
        StartWorkSessionRequest::decl(&cfg),
        ChecksState::decl(&cfg),
        WorkItemPullRequest::decl(&cfg),
        WorkItemPriority::decl(&cfg),
        WorkStateGroup::decl(&cfg),
        WorkState::decl(&cfg),
        CreateWorkStateRequest::decl(&cfg),
        UpdateWorkStateRequest::decl(&cfg),
        ReorderWorkStatesRequest::decl(&cfg),
        WorkItemFilters::decl(&cfg),
        WorkGroupBy::decl(&cfg),
        WorkOrderBy::decl(&cfg),
        WorkProperty::decl(&cfg),
        WorkLayout::decl(&cfg),
        WorkViewDisplay::decl(&cfg),
        WorkItemQuery::decl(&cfg),
        WorkView::decl(&cfg),
        AutomationTrigger::decl(&cfg),
        AutomationField::decl(&cfg),
        AutomationCondition::decl(&cfg),
        AutomationAction::decl(&cfg),
        WorkAutomation::decl(&cfg),
        SaveWorkAutomationRequest::decl(&cfg),
        WorkAutomationRun::decl(&cfg),
        WorkTemplate::decl(&cfg),
        SaveWorkTemplateRequest::decl(&cfg),
        UseWorkTemplateRequest::decl(&cfg),
        Customer::decl(&cfg),
        SaveCustomerRequest::decl(&cfg),
        LinkCustomerRequest::decl(&cfg),
        UsageProviderKind::decl(&cfg),
        UsageMeter::decl(&cfg),
        UsageBalance::decl(&cfg),
        UsageReport::decl(&cfg),
        UsageAccount::decl(&cfg),
        UsageModel::decl(&cfg),
        UsagePeriodKind::decl(&cfg),
        UsageBalanceChange::decl(&cfg),
        UsagePeriod::decl(&cfg),
        UsageDay::decl(&cfg),
        UsageHistory::decl(&cfg),
        UsagePace::decl(&cfg),
        UsageBoardRow::decl(&cfg),
        BudgetAction::decl(&cfg),
        BudgetCaps::decl(&cfg),
        BudgetPeriod::decl(&cfg),
        BudgetLevel::decl(&cfg),
        BudgetLine::decl(&cfg),
        BudgetStatus::decl(&cfg),
        MemoryAmount::decl(&cfg),
        GpuMemory::decl(&cfg),
        LocalModelFit::decl(&cfg),
        LocalRuntime::decl(&cfg),
        LocalMemory::decl(&cfg),
        ReviewProvider::decl(&cfg),
        ReviewStyle::decl(&cfg),
        ReviewGate::decl(&cfg),
        ReviewScope::decl(&cfg),
        ReviewDefaults::decl(&cfg),
        ReviewerConfig::decl(&cfg),
        ReviewOverride::decl(&cfg),
        ReviewRepo::decl(&cfg),
        ReviewRepos::decl(&cfg),
        ReviewJobState::decl(&cfg),
        ReviewTrigger::decl(&cfg),
        ReviewVerdict::decl(&cfg),
        ReviewJob::decl(&cfg),
        ReviewSeverity::decl(&cfg),
        ReviewFinding::decl(&cfg),
        ReviewJobDetail::decl(&cfg),
        ReviewMemoryKind::decl(&cfg),
        ReviewMemorySource::decl(&cfg),
        ReviewMemory::decl(&cfg),
        ReviewMemoryInput::decl(&cfg),
        ReviewMemoryClear::decl(&cfg),
        ReviewMemoryCleared::decl(&cfg),
        ReviewMemorySettings::decl(&cfg),
        ReviewImportState::decl(&cfg),
        ReviewImport::decl(&cfg),
        ReviewMemorySync::decl(&cfg),
        ReviewMetricsWeek::decl(&cfg),
        ReviewMetrics::decl(&cfg),
        SeverityCounts::decl(&cfg),
        SecurityOverview::decl(&cfg),
        StartSecurityScan::decl(&cfg),
        SecurityScan::decl(&cfg),
        SecurityFinding::decl(&cfg),
        SetFindingStatus::decl(&cfg),
        LinkFindingWorkItem::decl(&cfg),
        SecuritySession::decl(&cfg),
        SecurityConnection::decl(&cfg),
        CreateSecurityConnection::decl(&cfg),
        SecurityProvider::decl(&cfg),
        SecuritySimulation::decl(&cfg),
        RequestSecuritySimulation::decl(&cfg),
        SecurityScenario::decl(&cfg),
        AskSecurityBot::decl(&cfg),
        SecurityBotEntry::decl(&cfg),
        SecurityBotAccess::decl(&cfg),
        SetSecurityPlan::decl(&cfg),
        Bot::decl(&cfg),
        SaveBot::decl(&cfg),
        BotEngine::decl(&cfg),
        BotComputers::decl(&cfg),
        BotMemory::decl(&cfg),
        SaveBotProfile::decl(&cfg),
        BotSessionMatch::decl(&cfg),
        BotAuditEntry::decl(&cfg),
        Connector::decl(&cfg),
        ConnectorAction::decl(&cfg),
        SaveConnectorClient::decl(&cfg),
        ConnectorKey::decl(&cfg),
        ConnectorAuthorize::decl(&cfg),
        ConnectorSettings::decl(&cfg),
        SpeechSettings::decl(&cfg),
        SaveSpeechSettings::decl(&cfg),
        SpeechText::decl(&cfg),
        BotVoiceReply::decl(&cfg),
        PluginCatalogue::decl(&cfg),
        CataloguePlugin::decl(&cfg),
        InstallPluginRequest::decl(&cfg),
        CreateBotRoutine::decl(&cfg),
        Gateway::decl(&cfg),
        SaveGateway::decl(&cfg),
        GatewayChat::decl(&cfg),
        GatewaySender::decl(&cfg),
        GatewayPairing::decl(&cfg),
        ResponderRule::decl(&cfg),
        BotChannel::decl(&cfg),
        SaveBotChannel::decl(&cfg),
        BotChannelMessage::decl(&cfg),
        PostBotChannelMessage::decl(&cfg),
        Toolset::decl(&cfg),
        ToolsetChoice::decl(&cfg),
        CreateWorkViewRequest::decl(&cfg),
        UpdateWorkViewRequest::decl(&cfg),
        CreateWorkItemRequest::decl(&cfg),
        UpdateWorkItemRequest::decl(&cfg),
        WorkItemActivity::decl(&cfg),
        WorkPropertyKind::decl(&cfg),
        WorkItemProperty::decl(&cfg),
        WorkItemType::decl(&cfg),
        CreateWorkItemTypeRequest::decl(&cfg),
        CreateWorkPropertyRequest::decl(&cfg),
        WorkPropertyFilter::decl(&cfg),
        WorkRelationKind::decl(&cfg),
        WorkItemLink::decl(&cfg),
        WorkItemRelation::decl(&cfg),
        WorkItemRelations::decl(&cfg),
        SetWorkItemParentRequest::decl(&cfg),
        AddWorkRelationRequest::decl(&cfg),
        WorkCycle::decl(&cfg),
        WorkModule::decl(&cfg),
        CreateWorkCycleRequest::decl(&cfg),
        CreateWorkModuleRequest::decl(&cfg),
        AddWorkGroupItemRequest::decl(&cfg),
        InitiativeEpic::decl(&cfg),
        WorkInitiative::decl(&cfg),
        WorkRelease::decl(&cfg),
        CreateWorkPlanRequest::decl(&cfg),
        WorkWidgetKind::decl(&cfg),
        WorkWidget::decl(&cfg),
        WorkDashboard::decl(&cfg),
        SaveWorkDashboardRequest::decl(&cfg),
        WorkBucket::decl(&cfg),
        WorkTrendPoint::decl(&cfg),
        InspectTargets::decl(&cfg),
        EnvEntry::decl(&cfg),
        EnvFile::decl(&cfg),
        EnvValue::decl(&cfg),
        DbTable::decl(&cfg),
        DbRows::decl(&cfg),
        PostgresRequest::decl(&cfg),
        ContainerInfo::decl(&cfg),
        ContainerStatus::decl(&cfg),
        WorkAnalytics::decl(&cfg),
        WorkBurnupPoint::decl(&cfg),
        WorkBurnup::decl(&cfg),
        WikiPage::decl(&cfg),
        CreateWikiPageRequest::decl(&cfg),
        UpdateWikiPageRequest::decl(&cfg),
        BinnedWorkItem::decl(&cfg),
        PinCheckpointRequest::decl(&cfg),
        CodeSymbol::decl(&cfg),
        CodeDependent::decl(&cfg),
        CodeIndexStatus::decl(&cfg),
        CheckpointRetention::decl(&cfg),
        WorkLog::decl(&cfg),
        WorkLogs::decl(&cfg),
        AddWorkLogRequest::decl(&cfg),
        UpdateWorkLogRequest::decl(&cfg),
        WorkLogStatus::decl(&cfg),
        TimesheetRow::decl(&cfg),
        Timesheet::decl(&cfg),
        TimesheetRangeRequest::decl(&cfg),
        ModelOption::decl(&cfg),
        FigureSourceKind::decl(&cfg),
        FigureSource::decl(&cfg),
        Figure::decl(&cfg),
        Capability::decl(&cfg),
        ModelDetails::decl(&cfg),
        ProviderOption::decl(&cfg),
        ModelCatalog::decl(&cfg),
        CreateSessionRequest::decl(&cfg),
        SessionDefaults::decl(&cfg),
        ServerInfo::decl(&cfg),
        UpdateCheck::decl(&cfg),
        PrerequisiteKind::decl(&cfg),
        Prerequisite::decl(&cfg),
        FirstRunChecklist::decl(&cfg),
        PlaybookStep::decl(&cfg),
        Playbook::decl(&cfg),
        PlaybookProblem::decl(&cfg),
        ValidatePlaybook::decl(&cfg),
        PlaybookCheck::decl(&cfg),
        PlaybookRunStep::decl(&cfg),
        PlaybookRun::decl(&cfg),
        StartPlaybookRun::decl(&cfg),
        GalleryPlaybook::decl(&cfg),
        CreateSampleProject::decl(&cfg),
        SessionKind::decl(&cfg),
        Session::decl(&cfg),
        SessionWorktree::decl(&cfg),
        ChatFolder::decl(&cfg),
        ChatFolderKind::decl(&cfg),
        CreateChatFolderRequest::decl(&cfg),
        UpdateChatFolderRequest::decl(&cfg),
        Scratchpad::decl(&cfg),
        ScratchpadVersionSource::decl(&cfg),
        ScratchpadVersion::decl(&cfg),
        CreateScratchpadRequest::decl(&cfg),
        UpdateScratchpadRequest::decl(&cfg),
        FoundSession::decl(&cfg),
        OpenProjectRequest::decl(&cfg),
        RenameProjectRequest::decl(&cfg),
        UpdateSessionRequest::decl(&cfg),
        MoveToProjectRequest::decl(&cfg),
        PresentedFiles::decl(&cfg),
        PresentedFile::decl(&cfg),
        ScheduleRule::decl(&cfg),
        ScheduleTarget::decl(&cfg),
        ScheduleState::decl(&cfg),
        ScheduleTemplate::decl(&cfg),
        CreateFromTemplateRequest::decl(&cfg),
        Schedule::decl(&cfg),
        CreateScheduleRequest::decl(&cfg),
        UpdateScheduleRequest::decl(&cfg),
        ScheduleRunStatus::decl(&cfg),
        ScheduleRun::decl(&cfg),
        OpenApp::decl(&cfg),
        OpenInRequest::decl(&cfg),
        FileApplication::decl(&cfg),
        FileApplications::decl(&cfg),
        PickedFolder::decl(&cfg),
        FileList::decl(&cfg),
        EntryKind::decl(&cfg),
        DirectoryEntry::decl(&cfg),
        DirectoryListing::decl(&cfg),
        FileContent::decl(&cfg),
        PdfPageSize::decl(&cfg),
        PdfDocument::decl(&cfg),
        SheetTable::decl(&cfg),
        KeySource::decl(&cfg),
        ProviderKeyStatus::decl(&cfg),
        OllamaStatus::decl(&cfg),
        ApiKeyScope::decl(&cfg),
        ApiKey::decl(&cfg),
        CreateApiKeyRequest::decl(&cfg),
        CreatedApiKey::decl(&cfg),
        UpdateOllamaRequest::decl(&cfg),
        ApiProtocol::decl(&cfg),
        FetchCustomModelsRequest::decl(&cfg),
        AddCustomProviderRequest::decl(&cfg),
        ProviderKeyTest::decl(&cfg),
        ProviderModel::decl(&cfg),
        SetProviderCustomizationRequest::decl(&cfg),
        FetchModelsRequest::decl(&cfg),
        SetProviderKeyRequest::decl(&cfg),
        GitHubConnection::decl(&cfg),
        GitLabConnection::decl(&cfg),
        ConnectGitLabRequest::decl(&cfg),
        ConnectGitHubRequest::decl(&cfg),
        GitStatus::decl(&cfg),
        CreateBranchRequest::decl(&cfg),
        CommitRequest::decl(&cfg),
        CommitResult::decl(&cfg),
        PushResult::decl(&cfg),
        WorkingChange::decl(&cfg),
        StageRequest::decl(&cfg),
        DiscardRequest::decl(&cfg),
        SaveFileRequest::decl(&cfg),
        SearchMatch::decl(&cfg),
        SetWorkspaceRequest::decl(&cfg),
        ExecutionBackend::decl(&cfg),
        SetExecutionBackendRequest::decl(&cfg),
        SearchResults::decl(&cfg),
        CommitMessageDraft::decl(&cfg),
        PullRequestResult::decl(&cfg),
        PullRequestState::decl(&cfg),
        SessionPullRequest::decl(&cfg),
        TerminalShell::decl(&cfg),
        TerminalShells::decl(&cfg),
        TerminalInput::decl(&cfg),
        TerminalNotice::decl(&cfg),
        ApiError::decl(&cfg),
        ApprovalKind::decl(&cfg),
        PackageEcosystem::decl(&cfg),
        WebFetchMode::decl(&cfg),
        WebFetchPolicy::decl(&cfg),
        WebFetchOutcome::decl(&cfg),
        WebFetchRecord::decl(&cfg),
        PackageConcern::decl(&cfg),
        PackageWarning::decl(&cfg),
        ApprovalDecision::decl(&cfg),
        ImageAttachment::decl(&cfg),
        ImageInfo::decl(&cfg),
        ClientMessage::decl(&cfg),
        BrowserControlAction::decl(&cfg),
        BrowserInput::decl(&cfg),
        MouseEventKind::decl(&cfg),
        MouseButton::decl(&cfg),
        KeyEventKind::decl(&cfg),
        ServerMessage::decl(&cfg),
        OutputStream::decl(&cfg),
        SandboxInfo::decl(&cfg),
        Usage::decl(&cfg),
        TurnEndReason::decl(&cfg),
        MessageSource::decl(&cfg),
        ToolSchema::decl(&cfg),
        HeaderReason::decl(&cfg),
        ModelRef::decl(&cfg),
        TitleSource::decl(&cfg),
        CompactionTrigger::decl(&cfg),
        FileChange::decl(&cfg),
        SessionStats::decl(&cfg),
        Question::decl(&cfg),
        QuestionOption::decl(&cfg),
        QuestionAnswer::decl(&cfg),
        TodoItem::decl(&cfg),
        TodoStatus::decl(&cfg),
        SkillSource::decl(&cfg),
        Skill::decl(&cfg),
        SetSkillEnabledRequest::decl(&cfg),
        ExtensionState::decl(&cfg),
        ExtensionToolInfo::decl(&cfg),
        McpTransport::decl(&cfg),
        McpSecretInput::decl(&cfg),
        SaveMcpServerRequest::decl(&cfg),
        McpSecret::decl(&cfg),
        McpServer::decl(&cfg),
        Plugin::decl(&cfg),
        PluginProvider::decl(&cfg),
        PluginList::decl(&cfg),
        GrantState::decl(&cfg),
        PackagePermission::decl(&cfg),
        InstalledPackage::decl(&cfg),
        PackageList::decl(&cfg),
        EnableRequest::decl(&cfg),
        NetworkAccess::decl(&cfg),
        PairingStatus::decl(&cfg),
        NetworkRequest::decl(&cfg),
        PairRequest::decl(&cfg),
        RemotePolicy::decl(&cfg),
        DeviceAccess::decl(&cfg),
        RemoteApproval::decl(&cfg),
        ApprovalAnswer::decl(&cfg),
        RemoteAuditEntry::decl(&cfg),
        RemoteControlStatus::decl(&cfg),
        RuleText::decl(&cfg),
        ProjectRules::decl(&cfg),
        MemorySettings::decl(&cfg),
        ImpactSettings::decl(&cfg),
        ModelStat::decl(&cfg),
        ModelStats::decl(&cfg),
        Widget::decl(&cfg),
        WidgetSettings::decl(&cfg),
        SaveWidgetSettings::decl(&cfg),
        SearchEngine::decl(&cfg),
        SearchEngines::decl(&cfg),
        SaveSearchInstance::decl(&cfg),
        SetSearchEngine::decl(&cfg),
        MediaKind::decl(&cfg),
        MediaHit::decl(&cfg),
        MediaResults::decl(&cfg),
        SearchHistoryEntry::decl(&cfg),
        DiscoverTopic::decl(&cfg),
        DiscoverItem::decl(&cfg),
        DiscoverFeed::decl(&cfg),
        AddDiscoverTopic::decl(&cfg),
        DiscoverChat::decl(&cfg),
        ArtifactToolCall::decl(&cfg),
        ArtifactToolResult::decl(&cfg),
        ArtifactToolGrant::decl(&cfg),
        ArtifactToolAudit::decl(&cfg),
        ArtifactTools::decl(&cfg),
        RulesSettings::decl(&cfg),
        SaveRule::decl(&cfg),
        MemoryEntry::decl(&cfg),
        SaveMemoryEntry::decl(&cfg),
        BackupSchedule::decl(&cfg),
        BackupSettings::decl(&cfg),
        S3Settings::decl(&cfg),
        SaveS3Settings::decl(&cfg),
        BackupEntry::decl(&cfg),
        BackupInfo::decl(&cfg),
        BackupState::decl(&cfg),
        SaveBackupSettings::decl(&cfg),
        RunBackup::decl(&cfg),
        OpenBackup::decl(&cfg),
        ExportFile::decl(&cfg),
        ExportCounts::decl(&cfg),
        ExportState::decl(&cfg),
        ExportResult::decl(&cfg),
        SearchKind::decl(&cfg),
        SearchHit::decl(&cfg),
        ExcerptPart::decl(&cfg),
        SearchGroup::decl(&cfg),
        PaletteResults::decl(&cfg),
        PairedDevice::decl(&cfg),
        DeviceInfo::decl(&cfg),
        DeviceList::decl(&cfg),
        RenameDevice::decl(&cfg),
        RemoteCapability::decl(&cfg),
        GrantRequest::decl(&cfg),
        ReloadedExtensions::decl(&cfg),
        SkillVersion::decl(&cfg),
        SkillVersionFile::decl(&cfg),
        SkillVersionDetail::decl(&cfg),
        ProjectAgent::decl(&cfg),
        AgentProblem::decl(&cfg),
        ProjectAgents::decl(&cfg),
        SetSessionAgentRequest::decl(&cfg),
        SessionEvent::decl(&cfg),
        SessionEnvelope::decl(&cfg),
        SessionTranscript::decl(&cfg),
        HighlightRequest::decl(&cfg),
        HighlightToken::decl(&cfg),
        Highlighted::decl(&cfg),
    ];
    let mut out = String::from(
        "// Generated from server/crates/api-types. Do not edit by hand;\n\
         // run scripts/gen-web-types.sh from the repository root.\n",
    );
    for decl in decls {
        out.push_str("\nexport ");
        out.push_str(&decl);
        out.push('\n');
    }
    out
}

/// A request to colour a code block (`POST /api/highlight`, Issue #623).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HighlightRequest {
    /// The code, as the message shows it.
    pub code: String,
    /// The fence's language, such as `rust` or `ts`.
    pub lang: String,
}

/// One coloured run of text in a highlighted line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HighlightToken {
    /// The text of the run.
    pub content: String,
    /// Its colour in the light theme, as `#rrggbb`.
    pub light: String,
    /// Its colour in the dark theme, as `#rrggbb`.
    pub dark: String,
    /// Whether the run is italic.
    #[serde(default)]
    pub italic: bool,
    /// Whether the run is bold.
    #[serde(default)]
    pub bold: bool,
}

/// A highlighted code block: one list of runs per line, or none when the
/// language is unknown, so the UI keeps the plain text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Highlighted {
    pub lines: Option<Vec<Vec<HighlightToken>>>,
}
