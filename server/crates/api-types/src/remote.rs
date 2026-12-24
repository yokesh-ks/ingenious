//! Running a project on another machine (PRD §6.2 Remote execution).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The other machine a project's new sessions run on: an Ingenious server
/// there, reached over SSH or at a URL. Body of
/// `PUT /api/projects/{id}/remote`, and what `GET` returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProjectRemote {
    /// `user@host` or `user@host:port` to reach the machine over SSH, or
    /// the `http://` or `https://` address of an Ingenious server.
    pub target: String,
    /// The port the Ingenious server listens on, on that machine; used
    /// over SSH only.
    pub server_port: u16,
    /// The project's folder on that machine.
    pub path: String,
}

/// Whether a project's remote machine answers
/// (`POST /api/projects/{id}/remote/check`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RemoteCheck {
    pub reachable: bool,
    /// Why it cannot be reached; `None` when it can.
    pub error: Option<String>,
}

/// Where a session runs when it runs on another machine
/// (`GET /api/sessions/{id}/remote`; `null` for a session that runs here).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RemoteSession {
    /// The machine, as the project's remote names it.
    pub target: String,
    /// The session's id on that machine's server.
    pub remote_session_id: String,
}
