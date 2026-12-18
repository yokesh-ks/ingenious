//! Private web search through the user's own SearXNG instance (PRD 2.0 §7,
//! issue #468): its address, and which of its engines searches use.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One search engine the SearXNG instance offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchEngine {
    pub name: String,
    /// The bang that picks it in a query, such as `go` for `!go`.
    pub shortcut: String,
    /// The SearXNG categories it answers, such as `general` or `images`.
    pub categories: Vec<String>,
    /// Whether searches use it, after the user's choice.
    pub enabled: bool,
    /// True when the user's choice differs from the instance's default.
    pub changed: bool,
}

/// `GET /api/settings/search`: the instance and its engines.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchEngines {
    /// The instance's address; `None` when none is set.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub engines: Vec<SearchEngine>,
    /// Why the engines couldn't be read, when the instance didn't answer.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// `PUT /api/settings/search`: the instance's address; empty removes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveSearchInstance {
    pub url: String,
}

/// `PUT /api/settings/search/engines/{name}`: turns one engine on or off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetSearchEngine {
    pub enabled: bool,
}

/// Pictures or videos, for a chat's media gallery (issue #467).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    #[default]
    Images,
    Videos,
}

impl MediaKind {
    /// The SearXNG category that finds this kind.
    pub fn category(self) -> &'static str {
        match self {
            Self::Images => "images",
            Self::Videos => "videos",
        }
    }
}

/// One picture or video a media search found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaHit {
    pub title: String,
    /// The page the picture or video is on.
    pub url: String,
    /// The small picture the gallery shows, when the engine gave one.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
    /// The full picture, for images.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    pub engine: String,
}

/// `GET /api/sessions/{id}/media?q=…&kind=images|videos&page=1`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaResults {
    pub hits: Vec<MediaHit>,
}

/// One search kept in this machine's history (issue #471), listed by `GET
/// /api/search-history`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchHistoryEntry {
    #[ts(type = "number")]
    pub id: i64,
    /// The chat it ran in, while that chat exists.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub query: String,
    /// `web`, `images` or `videos`.
    pub kind: String,
    /// When it ran, in milliseconds since 1970.
    #[ts(type = "number")]
    pub at: i64,
}

/// A topic the Discover feed follows (issue #470).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DiscoverTopic {
    pub id: String,
    pub name: String,
    /// When its items were last fetched, in milliseconds since 1970.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetched_at: Option<i64>,
}

/// One item found for a followed topic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DiscoverItem {
    pub id: String,
    pub topic_id: String,
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub engine: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
}

/// `GET /api/discover`: the followed topics and their latest items.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct DiscoverFeed {
    pub topics: Vec<DiscoverTopic>,
    pub items: Vec<DiscoverItem>,
}

/// `POST /api/discover/topics`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AddDiscoverTopic {
    pub name: String,
}

/// `POST /api/discover/items/{id}/chat`: starts a chat about an item. The
/// prompt is the first line of the chat's first message, in the user's own
/// language; the item's title and address follow it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct DiscoverChat {
    #[serde(default)]
    pub prompt: String,
}
