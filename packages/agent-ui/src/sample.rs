//! A sample session's runs, as the agent event stream fills them, for the
//! gallery and tests.

use agent_client::{
    AGENT_EVENTS_VERSION, AgentEvent, AgentEventEnvelope, AgentStore, ApprovalDecision,
    ApprovalKind, TurnEndReason,
};

pub fn store() -> AgentStore {
    let events = vec![
        AgentEvent::RunStarted {
            turn: 1,
            message: Some("Fix the failing date test".into()),
        },
        AgentEvent::ToolCall {
            call_id: "c1".into(),
            name: "shell".into(),
            args: serde_json::json!({ "cmd": "cargo test dates" }),
        },
        AgentEvent::ToolResult {
            call_id: "c1".into(),
            output: "1 failed".into(),
            is_error: true,
        },
        AgentEvent::ApprovalRequested {
            call_id: "c2".into(),
            kind: ApprovalKind::Edit,
            command: None,
            path: Some("src/dates.rs".into()),
            diff: None,
        },
        AgentEvent::ApprovalResolved {
            call_id: "c2".into(),
            decision: ApprovalDecision::Approve,
        },
        AgentEvent::MessageCompleted {
            turn: 1,
            step: 0,
            text: "The test expected UTC; dates now format in UTC.".into(),
        },
        AgentEvent::RunFinished {
            turn: 1,
            reason: TurnEndReason::Completed,
        },
        AgentEvent::RunStarted {
            turn: 2,
            message: Some("Run the whole suite".into()),
        },
        AgentEvent::TextDelta {
            text: "Running all 312 tests".into(),
        },
    ];
    let mut store = AgentStore::new();
    for (i, event) in events.into_iter().enumerate() {
        store.apply(&AgentEventEnvelope {
            v: AGENT_EVENTS_VERSION.into(),
            session_id: "gallery".into(),
            seq: i as u64 + 1,
            ts: 0,
            event,
        });
    }
    store
}
