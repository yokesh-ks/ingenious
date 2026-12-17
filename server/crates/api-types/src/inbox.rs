//! The Activity Inbox (PRD 2.0 §6.2): events across sessions, bots,
//! routines, reviews and scans that may need the user.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What an inbox event is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum InboxKind {
    ApprovalRequested,
    AgentQuestion,
    RunFinished,
    RunFailed,
    ReviewCompleted,
    ScanCompleted,
    RoutineDelivered,
    UsageAlert,
    /// A page, selection or screenshot sent from the browser extension.
    Capture,
}

impl InboxKind {
    /// The kind's stored name, as it is serialized.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ApprovalRequested => "approval_requested",
            Self::AgentQuestion => "agent_question",
            Self::RunFinished => "run_finished",
            Self::RunFailed => "run_failed",
            Self::ReviewCompleted => "review_completed",
            Self::ScanCompleted => "scan_completed",
            Self::RoutineDelivered => "routine_delivered",
            Self::UsageAlert => "usage_alert",
            Self::Capture => "capture",
        }
    }

    /// The kind with the stored name `name`.
    pub fn parse(name: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(name.to_string())).ok()
    }
}

/// One inbox event (`GET /api/inbox`; pushed live as an `inbox_event`
/// message on the WebSocket).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InboxEvent {
    pub id: String,
    pub kind: InboxKind,
    pub title: String,
    /// The app path it opens, such as `/repositories/p1/sessions/s1`.
    pub link: Option<String>,
    pub session_id: Option<String>,
    /// The approval card or question to answer, for those kinds.
    pub call_id: Option<String>,
    pub read: bool,
    /// Milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub created_at: i64,
}
