//! Read-only links to a session (PRD §6.2 Session sharing).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A session's read-only link (`GET`/`POST /api/sessions/{id}/share`). The
/// web UI shows it at `/shared/{token}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionShare {
    pub token: String,
    /// Milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub created_at: i64,
}

/// What a read-only link shows about its session (`GET /api/shared/{token}`).
/// Its events are addressed to the token, not to the session's id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SharedSession {
    pub title: String,
    /// The project's name; `None` for a chat.
    pub project_name: Option<String>,
    /// True while the agent is working in the session.
    pub running: bool,
}
