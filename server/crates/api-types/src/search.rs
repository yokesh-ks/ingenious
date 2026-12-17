//! The command palette's search (PRD 2.0 §6.2): `GET /api/search` finds
//! chats, sessions, projects, work items and artifacts by title, ranked.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a palette result is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SearchKind {
    Chat,
    Session,
    Project,
    WorkItem,
    Artifact,
    /// A session or chat whose messages, not its title, match (#507).
    Message,
}

impl SearchKind {
    /// Every kind, in the order the palette shows its groups.
    pub const ALL: [SearchKind; 6] = [
        SearchKind::Chat,
        SearchKind::Session,
        SearchKind::Message,
        SearchKind::WorkItem,
        SearchKind::Artifact,
        SearchKind::Project,
    ];
}

/// One thing the palette found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct SearchHit {
    pub kind: SearchKind,
    pub id: String,
    pub title: String,
    /// What it belongs to, such as a session's project.
    pub detail: Option<String>,
    /// The app path that opens it.
    pub path: String,
    /// Higher is a better match.
    pub score: f32,
    /// Unix milliseconds of its last activity.
    #[ts(type = "number")]
    pub updated_at: i64,
    /// For a [`SearchKind::Message`] hit, the words around the match.
    #[serde(default)]
    pub excerpt: Vec<ExcerptPart>,
}

/// A piece of an excerpt: matched words, or the text around them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExcerptPart {
    pub text: String,
    pub hit: bool,
}

/// The hits of one kind, best first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct SearchGroup {
    pub kind: SearchKind,
    pub hits: Vec<SearchHit>,
}

/// Body of `GET /api/search`: groups that found something, in the order
/// of [`SearchKind::ALL`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct PaletteResults {
    pub groups: Vec<SearchGroup>,
}
