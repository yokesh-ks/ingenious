//! The agent event protocol (PRD 2.0 §20; issue #602): a small, stable view
//! of a session's run that the host streams as server-sent events at
//! `GET /api/sessions/{id}/agent-events`, for the agent-ui packages and for
//! apps outside Ingenious. It is documented in `docs/protocol/agent-events.md`
//! and published as JSON Schema in `docs/protocol/agent-events.schema.json`.
//!
//! The full [`SessionEvent`] log stays the host's own; this protocol keeps
//! only what an embedded chat needs and changes only with its version.

use serde::{Deserialize, Serialize};

use crate::{ApprovalDecision, ApprovalKind, SessionEnvelope, SessionEvent, TurnEndReason};

/// The protocol version. A new event type or field is a minor change that
/// clients ignore; a removed or reshaped one raises the major version.
pub const AGENT_EVENTS_VERSION: &str = "1.0";

/// The SSE path of a session's agent events, with `{id}` for the session.
pub const AGENT_EVENTS_PATH: &str = "/api/sessions/{id}/agent-events";

/// Where a client of the stream answers the approval for `{call_id}`: a
/// POST with `{"decision": "approve" | "deny" | "always_allow"}`.
pub const AGENT_APPROVAL_PATH: &str = "/api/sessions/{id}/agent-events/approvals/{call_id}";

/// One event of an agent run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEvent {
    /// A run (a turn) began; runs are numbered from 1. `message` is the
    /// user's message that started it, when the stream saw it.
    RunStarted { turn: u32, message: Option<String> },
    /// A piece of the assistant's reply text as it streams; the deltas of
    /// a step add up to its `message_completed` text.
    TextDelta { text: String },
    /// A piece of the model's reasoning as it streams.
    ReasoningDelta { turn: u32, step: u32, text: String },
    /// One model reply settled; `text` is its whole text.
    MessageCompleted { turn: u32, step: u32, text: String },
    /// The agent called a tool.
    ToolCall {
        call_id: String,
        name: String,
        args: serde_json::Value,
    },
    /// A tool call returned.
    ToolResult {
        call_id: String,
        output: String,
        is_error: bool,
    },
    /// The agent waits for the user to approve tool call `call_id`.
    ApprovalRequested {
        call_id: String,
        kind: ApprovalKind,
        command: Option<String>,
        path: Option<String>,
        diff: Option<String>,
    },
    /// The approval for `call_id` was answered.
    ApprovalResolved {
        call_id: String,
        decision: ApprovalDecision,
    },
    /// The run ended: `completed`, `interrupted` or `error`.
    RunFinished { turn: u32, reason: TurnEndReason },
    /// An error outside a run, such as a message the agent could not take.
    Error { message: String },
}

impl AgentEvent {
    /// This protocol's view of a session event, or `None` for the events it
    /// leaves out.
    pub fn from_session(event: &SessionEvent) -> Option<Self> {
        Some(match event {
            SessionEvent::TurnStarted { turn, .. } => AgentEvent::RunStarted {
                turn: *turn,
                message: None,
            },
            SessionEvent::Output { chunk, .. } => AgentEvent::TextDelta {
                text: chunk.clone(),
            },
            SessionEvent::ReasoningDelta {
                turn, step, chunk, ..
            } => AgentEvent::ReasoningDelta {
                turn: *turn,
                step: *step,
                text: chunk.clone(),
            },
            SessionEvent::AssistantMessage {
                turn,
                step,
                content,
                ..
            } => AgentEvent::MessageCompleted {
                turn: *turn,
                step: *step,
                text: content_text(content),
            },
            SessionEvent::ToolCall {
                call_id,
                name,
                args,
                ..
            } => AgentEvent::ToolCall {
                call_id: call_id.clone(),
                name: name.clone(),
                args: args.clone(),
            },
            SessionEvent::ToolResult {
                call_id,
                output,
                is_error,
                ..
            } => AgentEvent::ToolResult {
                call_id: call_id.clone(),
                output: output.clone(),
                is_error: *is_error,
            },
            SessionEvent::ApprovalRequested {
                call_id,
                kind,
                command,
                path,
                diff,
                ..
            } => AgentEvent::ApprovalRequested {
                call_id: call_id.clone(),
                kind: *kind,
                command: command.clone(),
                path: path.clone(),
                diff: diff.clone(),
            },
            SessionEvent::ApprovalResolved {
                call_id, decision, ..
            } => AgentEvent::ApprovalResolved {
                call_id: call_id.clone(),
                decision: *decision,
            },
            SessionEvent::TurnEnded { turn, reason, .. } => AgentEvent::RunFinished {
                turn: *turn,
                reason: reason.clone(),
            },
            SessionEvent::Error { message, .. } => AgentEvent::Error {
                message: message.clone(),
            },
            _ => return None,
        })
    }

    /// The event's `type`, which is also its SSE event name.
    pub fn name(&self) -> &'static str {
        match self {
            AgentEvent::RunStarted { .. } => "run_started",
            AgentEvent::TextDelta { .. } => "text_delta",
            AgentEvent::ReasoningDelta { .. } => "reasoning_delta",
            AgentEvent::MessageCompleted { .. } => "message_completed",
            AgentEvent::ToolCall { .. } => "tool_call",
            AgentEvent::ToolResult { .. } => "tool_result",
            AgentEvent::ApprovalRequested { .. } => "approval_requested",
            AgentEvent::ApprovalResolved { .. } => "approval_resolved",
            AgentEvent::RunFinished { .. } => "run_finished",
            AgentEvent::Error { .. } => "error",
        }
    }
}

/// The text blocks of an assistant message's content, joined.
fn content_text(content: &[serde_json::Value]) -> String {
    content
        .iter()
        .filter(|block| block.get("type").and_then(|t| t.as_str()) == Some("text"))
        .filter_map(|block| block.get("text").and_then(|t| t.as_str()))
        .collect::<Vec<_>>()
        .join("")
}

/// One SSE message's `data`: the event with the protocol version, the
/// session, its sequence number (also the SSE `id`, for resuming) and when
/// the host published it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentEventEnvelope {
    /// [`AGENT_EVENTS_VERSION`].
    pub v: String,
    pub session_id: String,
    pub seq: u64,
    /// Milliseconds since the Unix epoch.
    pub ts: u64,
    #[serde(flatten)]
    pub event: AgentEvent,
}

impl AgentEventEnvelope {
    pub fn from_session(envelope: &SessionEnvelope) -> Option<Self> {
        Some(AgentEventEnvelope {
            v: AGENT_EVENTS_VERSION.to_string(),
            session_id: envelope.event.session_id().to_string(),
            seq: envelope.seq,
            ts: envelope.ts,
            event: AgentEvent::from_session(&envelope.event)?,
        })
    }

    /// The SSE wire form: `id`, `event` and one `data` line.
    pub fn to_sse(&self) -> String {
        format!(
            "id: {}\nevent: {}\ndata: {}\n\n",
            self.seq,
            self.event.name(),
            serde_json::to_string(self).unwrap_or_default()
        )
    }
}

/// Turns a session's events into agent events, carrying the user's message
/// into the `run_started` that follows it.
#[derive(Debug, Default)]
pub struct AgentEventMapper {
    last_message: Option<String>,
}

impl AgentEventMapper {
    pub fn map(&mut self, envelope: &SessionEnvelope) -> Option<AgentEventEnvelope> {
        if let SessionEvent::UserMessage { text, .. } = &envelope.event {
            self.last_message = Some(text.clone());
            return None;
        }
        let mut out = AgentEventEnvelope::from_session(envelope)?;
        if let AgentEvent::RunStarted { message, .. } = &mut out.event {
            *message = self.last_message.take();
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MessageSource, OutputStream};

    fn env(seq: u64, event: SessionEvent) -> SessionEnvelope {
        SessionEnvelope { seq, ts: 7, event }
    }

    fn sid() -> String {
        "s1".into()
    }

    /// One sample of every event type, from the session events behind them.
    pub(crate) fn samples() -> Vec<AgentEventEnvelope> {
        let events = vec![
            SessionEvent::UserMessage {
                session_id: sid(),
                text: "fix the test".into(),
                source: MessageSource::default(),
                images: vec![],
            },
            SessionEvent::TurnStarted {
                session_id: sid(),
                turn: 1,
                quick_answer: false,
                agent: None,
                search_mode: None,
            },
            SessionEvent::Output {
                session_id: sid(),
                chunk: "Look".into(),
            },
            SessionEvent::ReasoningDelta {
                session_id: sid(),
                turn: 1,
                step: 1,
                chunk: "hmm".into(),
            },
            SessionEvent::AssistantMessage {
                session_id: sid(),
                turn: 1,
                step: 1,
                content: vec![
                    serde_json::json!({"type": "thinking", "thinking": "hmm"}),
                    serde_json::json!({"type": "text", "text": "Looking"}),
                    serde_json::json!({"type": "text", "text": " now."}),
                ],
                provider: "anthropic".into(),
                model: "m".into(),
                usage: None,
            },
            SessionEvent::ToolCall {
                session_id: sid(),
                call_id: "c1".into(),
                name: "shell".into(),
                args: serde_json::json!({"command": "cargo test"}),
                turn: 1,
                step: 1,
            },
            SessionEvent::ApprovalRequested {
                session_id: sid(),
                call_id: "c1".into(),
                kind: ApprovalKind::Command,
                command: Some("cargo test".into()),
                path: None,
                diff: None,
                skill_folders: vec![],
                skill_update: false,
                package_warnings: vec![],
            },
            SessionEvent::ApprovalResolved {
                session_id: sid(),
                call_id: "c1".into(),
                decision: ApprovalDecision::Approve,
            },
            SessionEvent::ToolOutput {
                session_id: sid(),
                call_id: "c1".into(),
                stream: OutputStream::Stdout,
                text: "ok".into(),
            },
            SessionEvent::ToolResult {
                session_id: sid(),
                call_id: "c1".into(),
                output: "ok".into(),
                is_error: false,
                exit_code: Some(0),
                meta: None,
                started_at: 1,
                ended_at: 2,
            },
            SessionEvent::TurnEnded {
                session_id: sid(),
                turn: 1,
                reason: TurnEndReason::Completed,
            },
            SessionEvent::Error {
                session_id: sid(),
                message: "busy".into(),
            },
        ];
        let mut mapper = AgentEventMapper::default();
        events
            .into_iter()
            .enumerate()
            .filter_map(|(i, e)| mapper.map(&env(i as u64 + 1, e)))
            .collect()
    }

    #[test]
    fn a_run_maps_to_its_agent_events() {
        let names: Vec<&str> = samples().iter().map(|e| e.event.name()).collect();
        assert_eq!(
            names,
            [
                "run_started",
                "text_delta",
                "reasoning_delta",
                "message_completed",
                "tool_call",
                "approval_requested",
                "approval_resolved",
                "tool_result",
                "run_finished",
                "error"
            ]
        );
        let all = samples();
        assert_eq!(
            all[0].event,
            AgentEvent::RunStarted {
                turn: 1,
                message: Some("fix the test".into())
            }
        );
        assert_eq!(
            all[3].event,
            AgentEvent::MessageCompleted {
                turn: 1,
                step: 1,
                text: "Looking now.".into()
            }
        );
        // Every event names the protocol version, the session and its number.
        assert!(all.iter().all(|e| e.v == "1.0" && e.session_id == "s1"));
        assert_eq!(all[1].seq, 3);
    }

    #[test]
    fn the_wire_form_is_flat_json_with_the_type() {
        let e = &samples()[4];
        let json: serde_json::Value = serde_json::to_value(e).unwrap();
        assert_eq!(json["type"], "tool_call");
        assert_eq!(json["v"], "1.0");
        assert_eq!(json["name"], "shell");
        assert_eq!(json["args"]["command"], "cargo test");
        let back: AgentEventEnvelope = serde_json::from_value(json).unwrap();
        assert_eq!(&back, e);
        let sse = e.to_sse();
        assert!(sse.starts_with("id: 6\nevent: tool_call\ndata: {"));
        assert!(sse.ends_with("}\n\n"));
    }

    #[test]
    fn run_finished_carries_why() {
        let e = AgentEvent::from_session(&SessionEvent::TurnEnded {
            session_id: sid(),
            turn: 2,
            reason: TurnEndReason::Error {
                code: "PROVIDER_ERROR".into(),
                message: "down".into(),
            },
        })
        .unwrap();
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["type"], "run_finished");
        assert_eq!(json["reason"]["kind"], "error");
        assert_eq!(json["reason"]["code"], "PROVIDER_ERROR");
    }

    /// The published JSON Schema lists every event type with the fields the
    /// host sends, so the documented protocol and the Rust types agree.
    #[test]
    fn the_json_schema_matches_the_rust_types() {
        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../docs/protocol/agent-events.schema.json"
        ))
        .unwrap();
        assert_eq!(schema["properties"]["v"]["const"], AGENT_EVENTS_VERSION);
        let variants = schema["oneOf"].as_array().unwrap();
        let envelope_required: Vec<&str> = schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap())
            .collect();
        let mut seen = Vec::new();
        for sample in samples() {
            let json = serde_json::to_value(&sample).unwrap();
            let object = json.as_object().unwrap();
            let name = sample.event.name();
            let variant = variants
                .iter()
                .find(|v| v["properties"]["type"]["const"] == name)
                .unwrap_or_else(|| panic!("{name} is not in the schema"));
            for key in object.keys() {
                assert!(
                    variant["properties"].get(key).is_some()
                        || schema["properties"].get(key).is_some(),
                    "{name}.{key} is not in the schema"
                );
            }
            for required in variant["required"].as_array().unwrap() {
                assert!(
                    object.contains_key(required.as_str().unwrap()),
                    "{name} lacks {required}"
                );
            }
            for required in &envelope_required {
                assert!(object.contains_key(*required), "{name} lacks {required}");
            }
            seen.push(name);
        }
        assert_eq!(variants.len(), seen.len(), "the schema lists other types");
    }
}
