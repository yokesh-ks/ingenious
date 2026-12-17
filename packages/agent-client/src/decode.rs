//! Turns SSE frames into typed agent events (`docs/protocol/agent-events.md`).

use api_types::{AGENT_EVENTS_VERSION, AgentEventEnvelope};
use serde_json::Value;

use crate::sse::Frame;

/// The event types of protocol 1.0. A frame with another type is from a
/// newer host and is skipped, as the protocol asks.
pub const KNOWN_TYPES: &[&str] = &[
    "run_started",
    "text_delta",
    "reasoning_delta",
    "message_completed",
    "tool_call",
    "tool_result",
    "approval_requested",
    "approval_resolved",
    "run_finished",
    "error",
];

/// What one frame held.
#[derive(Debug, Clone, PartialEq)]
pub enum Decoded {
    Event(AgentEventEnvelope),
    /// An event type this client doesn't know; its `seq` still counts.
    Unknown {
        seq: Option<u64>,
        kind: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    /// The host speaks another major version.
    Version(String),
    /// The data is not an agent event.
    Malformed(String),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::Version(v) => write!(
                f,
                "the host speaks agent events {v}; this client reads {AGENT_EVENTS_VERSION}"
            ),
            DecodeError::Malformed(why) => write!(f, "not an agent event: {why}"),
        }
    }
}

impl std::error::Error for DecodeError {}

fn major(version: &str) -> &str {
    version.split('.').next().unwrap_or(version)
}

/// Reads one frame's data.
pub fn decode(frame: &Frame) -> Result<Decoded, DecodeError> {
    let value: Value =
        serde_json::from_str(&frame.data).map_err(|e| DecodeError::Malformed(e.to_string()))?;
    let version = value.get("v").and_then(Value::as_str).unwrap_or_default();
    if major(version) != major(AGENT_EVENTS_VERSION) {
        return Err(DecodeError::Version(version.to_string()));
    }
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .or(frame.event.as_deref())
        .unwrap_or_default()
        .to_string();
    if !KNOWN_TYPES.contains(&kind.as_str()) {
        let seq = value
            .get("seq")
            .and_then(Value::as_u64)
            .or_else(|| frame.id.as_deref().and_then(|id| id.parse().ok()));
        return Ok(Decoded::Unknown { seq, kind });
    }
    serde_json::from_value(value)
        .map(Decoded::Event)
        .map_err(|e| DecodeError::Malformed(e.to_string()))
}

#[cfg(test)]
mod tests {
    use api_types::{
        AgentEvent, ApprovalDecision, ApprovalKind, SessionEnvelope, SessionEvent, TurnEndReason,
    };

    use super::*;
    use crate::sse::SseParser;

    /// One envelope of every event type, as the host builds them.
    pub(crate) fn every_event() -> Vec<AgentEventEnvelope> {
        let events = vec![
            AgentEvent::RunStarted {
                turn: 1,
                message: Some("fix the test".into()),
            },
            AgentEvent::TextDelta {
                text: "Looking".into(),
            },
            AgentEvent::ReasoningDelta {
                turn: 1,
                step: 0,
                text: "hmm".into(),
            },
            AgentEvent::MessageCompleted {
                turn: 1,
                step: 0,
                text: "Looking now".into(),
            },
            AgentEvent::ToolCall {
                call_id: "c1".into(),
                name: "shell".into(),
                args: serde_json::json!({"cmd": "cargo test"}),
            },
            AgentEvent::ToolResult {
                call_id: "c1".into(),
                output: "ok".into(),
                is_error: false,
            },
            AgentEvent::ApprovalRequested {
                call_id: "c2".into(),
                kind: ApprovalKind::Command,
                command: Some("rm -r target".into()),
                path: None,
                diff: None,
            },
            AgentEvent::ApprovalResolved {
                call_id: "c2".into(),
                decision: ApprovalDecision::Approve,
            },
            AgentEvent::RunFinished {
                turn: 1,
                reason: TurnEndReason::Error {
                    code: "x".into(),
                    message: "y".into(),
                },
            },
            AgentEvent::Error {
                message: "disk full".into(),
            },
        ];
        events
            .into_iter()
            .enumerate()
            .map(|(i, event)| AgentEventEnvelope {
                v: AGENT_EVENTS_VERSION.into(),
                session_id: "s1".into(),
                seq: i as u64 + 1,
                ts: 7,
                event,
            })
            .collect()
    }

    #[test]
    fn every_event_type_parses_from_the_wire() {
        let events = every_event();
        let names: Vec<&str> = events.iter().map(|e| e.event.name()).collect();
        assert_eq!(names, KNOWN_TYPES, "one sample per known type, in order");
        let wire: String = events.iter().map(AgentEventEnvelope::to_sse).collect();
        let frames = SseParser::new().feed(wire.as_bytes());
        let decoded: Vec<Decoded> = frames.iter().map(|f| decode(f).unwrap()).collect();
        let expected: Vec<Decoded> = events.into_iter().map(Decoded::Event).collect();
        assert_eq!(decoded, expected);
    }

    #[test]
    fn the_host_mapping_and_this_client_agree() {
        let session = SessionEnvelope {
            seq: 3,
            ts: 1,
            event: SessionEvent::TurnEnded {
                session_id: "s1".into(),
                turn: 2,
                reason: TurnEndReason::Interrupted,
            },
        };
        let wire = AgentEventEnvelope::from_session(&session).unwrap().to_sse();
        let frame = &SseParser::new().feed(wire.as_bytes())[0];
        let Decoded::Event(event) = decode(frame).unwrap() else {
            panic!("a known event")
        };
        assert_eq!(event.seq, 3);
        assert_eq!(
            event.event,
            AgentEvent::RunFinished {
                turn: 2,
                reason: TurnEndReason::Interrupted
            }
        );
    }

    fn frame(data: &str) -> Frame {
        Frame {
            id: Some("5".into()),
            event: None,
            data: data.into(),
        }
    }

    #[test]
    fn a_newer_minor_version_and_unknown_fields_still_read() {
        let decoded = decode(&frame(
            r#"{"v":"1.4","session_id":"s","seq":5,"ts":0,"type":"text_delta","text":"hi","lang":"en"}"#,
        ))
        .unwrap();
        assert!(
            matches!(decoded, Decoded::Event(e) if e.event == AgentEvent::TextDelta { text: "hi".into() })
        );
    }

    #[test]
    fn an_unknown_type_is_skipped_with_its_seq() {
        let decoded = decode(&frame(
            r#"{"v":"1.1","session_id":"s","seq":5,"ts":0,"type":"plan_updated"}"#,
        ))
        .unwrap();
        assert_eq!(
            decoded,
            Decoded::Unknown {
                seq: Some(5),
                kind: "plan_updated".into()
            }
        );
    }

    #[test]
    fn another_major_version_or_bad_data_is_an_error() {
        let newer = decode(&frame(r#"{"v":"2.0","type":"text_delta"}"#));
        assert_eq!(newer, Err(DecodeError::Version("2.0".into())));
        assert!(matches!(
            decode(&frame("not json")),
            Err(DecodeError::Malformed(_))
        ));
        assert!(matches!(
            decode(&frame(r#"{"v":"1.0","type":"text_delta"}"#)),
            Err(DecodeError::Malformed(_))
        ));
    }
}
