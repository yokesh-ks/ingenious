//! A session's runs, folded from its agent events, for a chat view to
//! render. Applying the same event twice changes nothing, so a replay
//! after a reconnect is safe.

use api_types::{AgentEvent, AgentEventEnvelope, ApprovalDecision, ApprovalKind, TurnEndReason};

/// One run (turn) of the agent.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// Numbered from 1; 0 for events the stream saw without a start.
    pub turn: u32,
    /// The user's message that started the run, when the stream saw it.
    pub message: Option<String>,
    pub items: Vec<Item>,
    /// `None` while the run goes on.
    pub ended: Option<TurnEndReason>,
}

impl Run {
    fn new(turn: u32, message: Option<String>) -> Self {
        Self {
            turn,
            message,
            items: Vec::new(),
            ended: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.ended.is_none()
    }
}

/// Something a run showed, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// The assistant's reply. `complete` once `message_completed` arrived;
    /// until then `text` grows with each delta.
    Text {
        step: Option<u32>,
        text: String,
        complete: bool,
    },
    Reasoning {
        step: u32,
        text: String,
    },
    Tool {
        call_id: String,
        name: String,
        args: serde_json::Value,
        /// The output and whether it was an error, once it returned.
        result: Option<(String, bool)>,
    },
    Approval {
        call_id: String,
        kind: ApprovalKind,
        command: Option<String>,
        path: Option<String>,
        diff: Option<String>,
        /// The user's answer, once given.
        decision: Option<ApprovalDecision>,
    },
}

/// Everything the stream has said about one session.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AgentStore {
    pub runs: Vec<Run>,
    /// Errors outside a run, newest last.
    pub errors: Vec<String>,
    /// The highest sequence number applied; resume after it.
    pub last_seq: u64,
}

impl AgentStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// The run in progress, if any.
    pub fn current(&self) -> Option<&Run> {
        self.runs.last().filter(|run| run.is_running())
    }

    pub fn is_running(&self) -> bool {
        self.current().is_some()
    }

    /// Approvals still waiting for the user, oldest first.
    pub fn pending_approvals(&self) -> impl Iterator<Item = &Item> {
        self.runs
            .iter()
            .flat_map(|run| &run.items)
            .filter(|item| matches!(item, Item::Approval { decision: None, .. }))
    }

    /// The running run, starting one when the stream joined mid-way.
    fn run_mut(&mut self) -> &mut Run {
        if self.current().is_none() {
            self.runs.push(Run::new(0, None));
        }
        self.runs.last_mut().expect("a run was just ensured")
    }

    /// Applies one event; returns whether it changed anything. Events at
    /// or below [`AgentStore::last_seq`] are ones already applied.
    pub fn apply(&mut self, envelope: &AgentEventEnvelope) -> bool {
        if envelope.seq <= self.last_seq {
            return false;
        }
        self.last_seq = envelope.seq;
        match &envelope.event {
            AgentEvent::RunStarted { turn, message } => {
                // A start without an end means the stream missed the end.
                if let Some(run) = self.runs.last_mut().filter(|r| r.is_running()) {
                    run.ended = Some(TurnEndReason::Interrupted);
                }
                self.runs.push(Run::new(*turn, message.clone()));
            }
            AgentEvent::TextDelta { text } => {
                let run = self.run_mut();
                match run.items.last_mut() {
                    Some(Item::Text {
                        text: so_far,
                        complete: false,
                        ..
                    }) => so_far.push_str(text),
                    _ => run.items.push(Item::Text {
                        step: None,
                        text: text.clone(),
                        complete: false,
                    }),
                }
            }
            AgentEvent::ReasoningDelta { step, text, .. } => {
                let run = self.run_mut();
                let open = run.items.iter_mut().rev().find_map(|item| match item {
                    Item::Reasoning { step: s, text } if s == step => Some(text),
                    _ => None,
                });
                match open {
                    Some(so_far) => so_far.push_str(text),
                    None => run.items.push(Item::Reasoning {
                        step: *step,
                        text: text.clone(),
                    }),
                }
            }
            AgentEvent::MessageCompleted { step, text, .. } => {
                let run = self.run_mut();
                let open = run.items.iter_mut().rev().find(|item| {
                    matches!(
                        item,
                        Item::Text {
                            complete: false,
                            ..
                        }
                    )
                });
                let done = Item::Text {
                    step: Some(*step),
                    text: text.clone(),
                    complete: true,
                };
                match open {
                    Some(item) => *item = done,
                    None => run.items.push(done),
                }
            }
            AgentEvent::ToolCall {
                call_id,
                name,
                args,
            } => self.run_mut().items.push(Item::Tool {
                call_id: call_id.clone(),
                name: name.clone(),
                args: args.clone(),
                result: None,
            }),
            AgentEvent::ToolResult {
                call_id,
                output,
                is_error,
            } => {
                let found = self.item_mut(call_id, |item| matches!(item, Item::Tool { .. }));
                if let Some(Item::Tool { result, .. }) = found {
                    *result = Some((output.clone(), *is_error));
                }
            }
            AgentEvent::ApprovalRequested {
                call_id,
                kind,
                command,
                path,
                diff,
            } => self.run_mut().items.push(Item::Approval {
                call_id: call_id.clone(),
                kind: *kind,
                command: command.clone(),
                path: path.clone(),
                diff: diff.clone(),
                decision: None,
            }),
            AgentEvent::ApprovalResolved { call_id, decision } => {
                let found = self.item_mut(call_id, |item| matches!(item, Item::Approval { .. }));
                if let Some(Item::Approval { decision: d, .. }) = found {
                    *d = Some(*decision);
                }
            }
            AgentEvent::RunFinished { turn, reason } => {
                let run = match self.runs.iter_mut().rev().find(|r| r.turn == *turn) {
                    Some(run) => run,
                    None => self.run_mut(),
                };
                run.ended = Some(reason.clone());
            }
            AgentEvent::Error { message } => self.errors.push(message.clone()),
        }
        true
    }

    /// The newest item with `call_id` that `kind` accepts.
    fn item_mut(&mut self, call_id: &str, kind: impl Fn(&Item) -> bool) -> Option<&mut Item> {
        self.runs
            .iter_mut()
            .rev()
            .flat_map(|run| run.items.iter_mut().rev())
            .find(|item| {
                kind(item)
                    && match item {
                        Item::Tool { call_id: id, .. } | Item::Approval { call_id: id, .. } => {
                            id == call_id
                        }
                        _ => false,
                    }
            })
    }
}

#[cfg(test)]
mod tests {
    use api_types::AGENT_EVENTS_VERSION;

    use super::*;

    fn feed(store: &mut AgentStore, events: Vec<AgentEvent>) {
        let start = store.last_seq;
        for (i, event) in events.into_iter().enumerate() {
            store.apply(&AgentEventEnvelope {
                v: AGENT_EVENTS_VERSION.into(),
                session_id: "s".into(),
                seq: start + i as u64 + 1,
                ts: 0,
                event,
            });
        }
    }

    fn delta(text: &str) -> AgentEvent {
        AgentEvent::TextDelta { text: text.into() }
    }

    #[test]
    fn a_run_folds_into_text_tools_and_approvals() {
        let mut store = AgentStore::new();
        feed(
            &mut store,
            vec![
                AgentEvent::RunStarted {
                    turn: 1,
                    message: Some("fix it".into()),
                },
                delta("Look"),
                delta("ing"),
                AgentEvent::MessageCompleted {
                    turn: 1,
                    step: 0,
                    text: "Looking.".into(),
                },
                AgentEvent::ToolCall {
                    call_id: "c1".into(),
                    name: "shell".into(),
                    args: serde_json::json!({}),
                },
                AgentEvent::ApprovalRequested {
                    call_id: "c1".into(),
                    kind: ApprovalKind::Command,
                    command: Some("ls".into()),
                    path: None,
                    diff: None,
                },
            ],
        );
        assert!(store.is_running());
        assert_eq!(store.pending_approvals().count(), 1);
        feed(
            &mut store,
            vec![
                AgentEvent::ApprovalResolved {
                    call_id: "c1".into(),
                    decision: ApprovalDecision::Approve,
                },
                AgentEvent::ToolResult {
                    call_id: "c1".into(),
                    output: "a\nb".into(),
                    is_error: false,
                },
                delta("Done"),
                AgentEvent::RunFinished {
                    turn: 1,
                    reason: TurnEndReason::Completed,
                },
            ],
        );
        assert!(!store.is_running());
        assert_eq!(store.pending_approvals().count(), 0);
        let run = &store.runs[0];
        assert_eq!(run.message.as_deref(), Some("fix it"));
        assert_eq!(
            run.items[0],
            Item::Text {
                step: Some(0),
                text: "Looking.".into(),
                complete: true
            }
        );
        assert!(
            matches!(&run.items[1], Item::Tool { result: Some((out, false)), .. } if out == "a\nb")
        );
        assert!(matches!(
            run.items[2],
            Item::Approval {
                decision: Some(ApprovalDecision::Approve),
                ..
            }
        ));
        assert!(
            matches!(&run.items[3], Item::Text { text, complete: false, .. } if text == "Done")
        );
        assert_eq!(run.ended, Some(TurnEndReason::Completed));
    }

    #[test]
    fn replayed_events_change_nothing() {
        let mut store = AgentStore::new();
        let event = AgentEventEnvelope {
            v: AGENT_EVENTS_VERSION.into(),
            session_id: "s".into(),
            seq: 4,
            ts: 0,
            event: delta("x"),
        };
        assert!(store.apply(&event));
        let once = store.clone();
        assert!(!store.apply(&event));
        assert_eq!(store, once);
        assert_eq!(store.last_seq, 4);
    }

    #[test]
    fn joining_mid_run_and_missed_ends_are_handled() {
        let mut store = AgentStore::new();
        feed(
            &mut store,
            vec![
                delta("half"),
                AgentEvent::RunStarted {
                    turn: 2,
                    message: None,
                },
                AgentEvent::ReasoningDelta {
                    turn: 2,
                    step: 0,
                    text: "a".into(),
                },
                AgentEvent::ReasoningDelta {
                    turn: 2,
                    step: 0,
                    text: "b".into(),
                },
                AgentEvent::Error {
                    message: "disk full".into(),
                },
            ],
        );
        assert_eq!(store.runs.len(), 2);
        assert_eq!(store.runs[0].turn, 0);
        assert_eq!(store.runs[0].ended, Some(TurnEndReason::Interrupted));
        assert_eq!(
            store.runs[1].items,
            vec![Item::Reasoning {
                step: 0,
                text: "ab".into()
            }]
        );
        assert_eq!(store.errors, vec!["disk full".to_string()]);
    }
}
