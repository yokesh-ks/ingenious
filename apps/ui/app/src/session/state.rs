//! A session's timeline, built from its events (Issue #624). Ported from
//! the web app's `session-reducer.ts`. The state holds facts only; notices
//! and labels are put into words where they are shown, so a language
//! switch needs no rebuild.

use protocol::types::{
    ApprovalDecision, ApprovalKind, ApprovalMode, CompactionTrigger, FileChange, ImageInfo,
    MessageSource, OutputStream, PackageWarning, Question, QuestionAnswer, SearchMode,
    SessionEnvelope, SessionEvent, SkillSource, TodoItem, TurnEndReason, Usage, WorkMode,
};
use serde_json::Value;

/// Shell lines kept per tool call, so long output stays fast to render.
pub const MAX_SHELL_LINES: usize = 1000;

/// Who wrote a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

/// A line about the session itself, put into words where it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Reverted(usize),
    Compacted {
        near_limit: bool,
        /// About how many tokens the conversation held before and after,
        /// when the host said.
        saved: Option<(u64, u64)>,
    },
    TurnInterrupted,
    ApprovalMode(ApprovalMode),
    WorkMode(WorkMode),
    /// A snapshot of the working tree was saved: its number and label.
    Checkpoint {
        number: u32,
        label: String,
    },
    /// The files went back to checkpoint `number`; `saved` holds them as
    /// they were just before.
    CheckpointRestored {
        number: u32,
        saved: u32,
    },
}

/// Context the model was given apart from the conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContextKind {
    /// The system prompt, with the instruction files it holds and whether
    /// it lists the available skills.
    SystemPrompt { files: Vec<String>, skills: bool },
    /// The summary that replaced earlier turns.
    Compaction,
}

/// Whether a tool call is still running, and how it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStatus {
    Running,
    Done,
    Error,
    /// Still running when the user stopped the turn.
    Stopped,
}

/// A shell output line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputLine {
    pub stream: OutputStream,
    pub text: String,
}

/// An approval card and, once answered, the answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Approval {
    pub kind: ApprovalKind,
    pub command: Option<String>,
    pub path: Option<String>,
    pub diff: Option<String>,
    pub skill_folders: Vec<SkillSource>,
    pub skill_update: bool,
    /// Packages the command installs that the supply chain check flagged.
    pub package_warnings: Vec<PackageWarning>,
    /// None while it waits.
    pub decision: Option<ApprovalDecision>,
}

/// Where a question card stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionStatus {
    Pending,
    Answered,
    Cancelled,
}

/// What the agent asked and, once answered, the answers.
#[derive(Clone, Debug, PartialEq)]
pub struct QuestionCard {
    pub questions: Vec<Question>,
    pub answers: Option<Vec<QuestionAnswer>>,
    pub status: QuestionStatus,
}

/// A tool call a helper agent made.
#[derive(Clone, Debug, PartialEq)]
pub struct HelperCall {
    pub call_id: String,
    pub name: String,
    pub args: Value,
    pub status: ToolStatus,
    pub output: Option<String>,
}

/// The helper a `subagent` call started and the calls it made.
#[derive(Clone, Debug, PartialEq)]
pub struct HelperRun {
    pub name: String,
    pub calls: Vec<HelperCall>,
}

/// A tool call, with its result once it arrives.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolItem {
    pub call_id: String,
    pub name: String,
    pub args: Value,
    pub status: ToolStatus,
    pub output: Option<String>,
    /// The newest output lines a shell command streamed, oldest first.
    pub lines: Vec<OutputLine>,
    /// Earlier lines dropped to keep at most [`MAX_SHELL_LINES`].
    pub hidden_lines: usize,
    pub exit_code: Option<i32>,
    pub approval: Option<Approval>,
    pub meta: Option<Value>,
    pub question: Option<QuestionCard>,
    pub todos: Option<Vec<TodoItem>>,
    pub helper: Option<HelperRun>,
}

/// What one entry of the timeline is.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    Message {
        role: Role,
        text: String,
        /// Typed while a turn ran.
        steering: bool,
        images: Vec<ImageInfo>,
        /// When it was logged, in ms since the epoch, if known.
        at: Option<u64>,
    },
    Reasoning(String),
    Context {
        kind: ContextKind,
        text: String,
    },
    Tool(Box<ToolItem>),
    Notice(Notice),
}

/// One entry of the timeline. `id` is its place when it was added, which
/// stays its key while it is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: usize,
    pub body: Body,
}

/// How a turn ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnStatus {
    Running,
    Completed,
    Failed {
        code: Option<String>,
        message: String,
    },
    Stopped,
}

/// One turn: where its items start, when it ran and how it ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub turn: u32,
    /// Index in the timeline of the turn's first item.
    pub start: usize,
    pub started_at: Option<u64>,
    pub ended_at: Option<u64>,
    pub status: TurnStatus,
    /// Model requests that settled in the turn.
    pub steps: u32,
    /// Their summed token usage, once one reports it.
    pub usage: Option<Usage>,
    /// The project agent the turn ran as; none for the default agent.
    pub agent: Option<String>,
    /// The chat's search mode for the turn (issue #465); none outside chats.
    pub search_mode: Option<SearchMode>,
}

/// A session as its events have built it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionState {
    pub items: Vec<Item>,
    pub running: bool,
    /// Why the last turn failed, or a local error such as a failed send.
    pub error: Option<String>,
    /// The item the current turn is streaming into.
    streaming: Option<usize>,
    /// Files the agent changed, in the order it first edited them.
    pub changed_files: Vec<FileChange>,
    pub turns: Vec<Turn>,
    /// What the agent's browser is doing.
    pub browser: crate::workspace::browser::BrowserActivity,
    /// How full the model's context is, as of the latest request.
    pub context: ContextUse,
    /// Plan or Build, once the session switched while open.
    pub work_mode: Option<WorkMode>,
    /// The log number of each message the user typed to start a turn, by
    /// its item's id: where a branch from it ends.
    pub user_seqs: std::collections::BTreeMap<usize, u64>,
    /// The turn's place in line for a local model, while it waits behind
    /// another local model (issue #478).
    pub queued: Option<u32>,
    /// Questions suggested after the last answer (issue #471), until the
    /// next turn starts.
    pub follow_ups: Vec<String>,
}

/// The prompt size of the latest request and the model's context window,
/// when known (Issue #445).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextUse {
    pub tokens: u64,
    pub window: Option<u64>,
}

impl SessionState {
    /// The state `events` build from nothing.
    pub fn from_events<'a>(events: impl IntoIterator<Item = &'a SessionEnvelope>) -> Self {
        let mut state = Self::default();
        state.apply_all(events);
        state
    }

    /// The text of the last message the user typed to start a turn, if it
    /// carried no images: what a retry sends again.
    pub fn last_prompt(&self) -> Option<String> {
        let (&id, _) = self.user_seqs.last_key_value()?;
        match &self.items.get(id)?.body {
            Body::Message { text, images, .. } if images.is_empty() && !text.is_empty() => {
                Some(text.clone())
            }
            _ => None,
        }
    }

    /// The tools the agent called, by name, most used first.
    pub fn tool_counts(&self) -> Vec<(String, usize)> {
        let mut counts = std::collections::BTreeMap::<&str, usize>::new();
        for item in &self.items {
            if let Body::Tool(tool) = &item.body {
                *counts.entry(tool.name.as_str()).or_default() += 1;
            }
        }
        let mut list: Vec<_> = counts
            .into_iter()
            .map(|(name, n)| (name.to_owned(), n))
            .collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        list
    }

    /// A message was sent; it shows when the host echoes it.
    pub fn sent(&mut self) {
        self.running = true;
        self.error = None;
        self.follow_ups.clear();
    }

    /// Sending failed here, before the host saw it.
    pub fn local_error(&mut self, message: String) {
        self.running = false;
        self.error = Some(message);
        self.streaming = None;
    }

    /// Rebuilds the timeline from `events`, such as after loading an older
    /// page. The changed files are kept: older events cannot change them.
    pub fn reset<'a>(&mut self, events: impl IntoIterator<Item = &'a SessionEnvelope>) {
        let changed = std::mem::take(&mut self.changed_files);
        *self = Self::from_events(events);
        self.changed_files = changed;
    }

    /// Applies several events; returns whether anything changed.
    pub fn apply_all<'a>(&mut self, events: impl IntoIterator<Item = &'a SessionEnvelope>) -> bool {
        let mut changed = false;
        for envelope in events {
            changed |= self.apply(envelope);
        }
        changed
    }

    fn push(&mut self, body: Body) -> usize {
        let id = self.items.len();
        self.items.push(Item { id, body });
        id
    }

    fn tool_mut(&mut self, call_id: &str) -> Option<&mut ToolItem> {
        self.items
            .iter_mut()
            .rev()
            .find_map(|item| match &mut item.body {
                Body::Tool(tool) if tool.call_id == call_id => Some(tool.as_mut()),
                _ => None,
            })
    }

    /// Applies one event; returns whether it changed the state.
    pub fn apply(&mut self, envelope: &SessionEnvelope) -> bool {
        let at = (envelope.ts > 0).then_some(envelope.ts);
        self.browser.apply(&envelope.event);
        match &envelope.event {
            SessionEvent::ModelQueued { position, .. } => self.queued = *position,
            SessionEvent::UserMessage {
                text,
                source,
                images,
                ..
            } => {
                if *source == MessageSource::Human && envelope.seq > 0 {
                    self.user_seqs.insert(self.items.len(), envelope.seq);
                }
                self.push(Body::Message {
                    role: Role::User,
                    text: text.clone(),
                    steering: *source == MessageSource::Steering,
                    images: images.clone(),
                    at,
                });
                self.streaming = None;
            }
            SessionEvent::TurnStarted {
                turn,
                agent,
                search_mode,
                ..
            } => {
                self.running = true;
                self.queued = None;
                self.streaming = None;
                self.follow_ups.clear();
                self.turns.push(Turn {
                    turn: *turn,
                    start: self.items.len(),
                    started_at: at,
                    ended_at: None,
                    status: TurnStatus::Running,
                    steps: 0,
                    usage: None,
                    agent: agent.clone(),
                    search_mode: *search_mode,
                });
            }
            SessionEvent::StepEnded { usage, .. } => {
                let Some(last) = self.turns.last_mut() else {
                    return false;
                };
                last.steps += 1;
                if let Some(add) = usage {
                    last.usage = Some(add_usage(last.usage.as_ref(), add));
                    self.context.tokens = add.input + add.cache_read + add.cache_write;
                }
            }
            SessionEvent::SystemPrompt { text, .. } => {
                let (files, skills) = instruction_files(text);
                self.push(Body::Context {
                    kind: ContextKind::SystemPrompt { files, skills },
                    text: text.clone(),
                });
                self.streaming = None;
            }
            SessionEvent::Output { chunk, .. } => self.stream(false, chunk),
            SessionEvent::ReasoningDelta { chunk, .. } => self.stream(true, chunk),
            SessionEvent::ToolCall {
                call_id,
                name,
                args,
                ..
            } => {
                // Text after a tool call belongs to a new message.
                self.streaming = None;
                self.push(Body::Tool(Box::new(ToolItem {
                    call_id: call_id.clone(),
                    name: name.clone(),
                    args: args.clone(),
                    status: ToolStatus::Running,
                    output: None,
                    lines: Vec::new(),
                    hidden_lines: 0,
                    exit_code: None,
                    approval: None,
                    meta: None,
                    question: None,
                    todos: None,
                    helper: None,
                })));
            }
            SessionEvent::ApprovalRequested {
                call_id,
                kind,
                command,
                path,
                diff,
                skill_folders,
                skill_update,
                package_warnings,
                ..
            } => {
                let Some(tool) = self.tool_mut(call_id) else {
                    return false;
                };
                tool.approval = Some(Approval {
                    kind: *kind,
                    command: command.clone(),
                    path: path.clone(),
                    diff: diff.clone(),
                    skill_folders: skill_folders.clone(),
                    skill_update: *skill_update,
                    package_warnings: package_warnings.clone(),
                    decision: None,
                });
            }
            SessionEvent::ApprovalResolved {
                call_id, decision, ..
            } => {
                let Some(approval) = self.tool_mut(call_id).and_then(|t| t.approval.as_mut())
                else {
                    return false;
                };
                approval.decision = Some(*decision);
            }
            SessionEvent::QuestionAsked {
                call_id, questions, ..
            } => {
                let Some(tool) = self.tool_mut(call_id) else {
                    return false;
                };
                tool.question = Some(QuestionCard {
                    questions: questions.clone(),
                    answers: None,
                    status: QuestionStatus::Pending,
                });
            }
            SessionEvent::QuestionAnswered {
                call_id, answers, ..
            } => {
                let Some(card) = self.tool_mut(call_id).and_then(|t| t.question.as_mut()) else {
                    return false;
                };
                card.status = if answers.is_some() {
                    QuestionStatus::Answered
                } else {
                    QuestionStatus::Cancelled
                };
                card.answers = answers.clone();
            }
            SessionEvent::TodosUpdated { call_id, todos, .. } => {
                let Some(tool) = self.tool_mut(call_id) else {
                    return false;
                };
                tool.todos = Some(todos.clone());
            }
            SessionEvent::ToolOutput {
                call_id,
                stream,
                text,
                ..
            } => {
                let Some(tool) = self.tool_mut(call_id) else {
                    return false;
                };
                if tool.lines.len() >= MAX_SHELL_LINES {
                    tool.lines.remove(0);
                    tool.hidden_lines += 1;
                }
                tool.lines.push(OutputLine {
                    stream: *stream,
                    text: text.clone(),
                });
            }
            SessionEvent::ToolResult {
                call_id,
                output,
                is_error,
                exit_code,
                meta,
                ..
            } => {
                let Some(tool) = self.tool_mut(call_id) else {
                    return false;
                };
                tool.status = if *is_error {
                    ToolStatus::Error
                } else {
                    ToolStatus::Done
                };
                tool.output = Some(output.clone());
                tool.exit_code = *exit_code;
                tool.meta = meta.clone();
                if let Some(name) = helper_name(meta.as_ref()) {
                    let calls = tool.helper.take().map(|h| h.calls).unwrap_or_default();
                    tool.helper = Some(HelperRun { name, calls });
                }
            }
            SessionEvent::HelperToolCall {
                helper_call_id,
                helper,
                call_id,
                name,
                args,
                ..
            } => {
                let Some(tool) = self.tool_mut(helper_call_id) else {
                    return false;
                };
                let mut calls = tool.helper.take().map(|h| h.calls).unwrap_or_default();
                calls.push(HelperCall {
                    call_id: call_id.clone(),
                    name: name.clone(),
                    args: args.clone(),
                    status: ToolStatus::Running,
                    output: None,
                });
                tool.helper = Some(HelperRun {
                    name: helper.clone(),
                    calls,
                });
            }
            SessionEvent::HelperToolResult {
                helper_call_id,
                call_id,
                output,
                is_error,
                ..
            } => {
                let Some(run) = self
                    .tool_mut(helper_call_id)
                    .and_then(|t| t.helper.as_mut())
                else {
                    return false;
                };
                for call in run.calls.iter_mut().filter(|c| &c.call_id == call_id) {
                    call.status = if *is_error {
                        ToolStatus::Error
                    } else {
                        ToolStatus::Done
                    };
                    call.output = Some(output.clone());
                }
            }
            SessionEvent::FollowUps {
                turn, questions, ..
            } => {
                if self.turns.last().is_some_and(|last| last.turn == *turn) {
                    self.follow_ups = questions.clone();
                }
            }
            SessionEvent::ChangesReverted { paths, .. } => {
                self.changed_files.clear();
                self.push(Body::Notice(Notice::Reverted(paths.len())));
            }
            SessionEvent::Compacted {
                trigger,
                summary,
                tokens_before,
                tokens_after,
                ..
            } => {
                self.push(Body::Notice(Notice::Compacted {
                    near_limit: *trigger == CompactionTrigger::Auto,
                    saved: tokens_before.zip(*tokens_after),
                }));
                self.push(Body::Context {
                    kind: ContextKind::Compaction,
                    text: summary.clone(),
                });
                self.streaming = None;
            }
            SessionEvent::MessageUndone { .. } => self.undo_last_message(),
            SessionEvent::RequestContext { context_window, .. } => {
                self.context.window = *context_window;
            }
            SessionEvent::ApprovalModeChanged { mode, .. } => {
                self.push(Body::Notice(Notice::ApprovalMode(*mode)));
            }
            SessionEvent::WorkModeChanged { mode, .. } => {
                self.work_mode = Some(*mode);
                self.push(Body::Notice(Notice::WorkMode(*mode)));
            }
            SessionEvent::CheckpointRestored { number, saved, .. } => {
                self.push(Body::Notice(Notice::CheckpointRestored {
                    number: *number,
                    saved: *saved,
                }));
            }
            SessionEvent::CheckpointCreated { checkpoint, .. } => {
                self.push(Body::Notice(Notice::Checkpoint {
                    number: checkpoint.number,
                    label: checkpoint.label.clone(),
                }));
            }
            SessionEvent::FileChanged {
                path,
                diff,
                additions,
                deletions,
                ..
            } => upsert_change(
                &mut self.changed_files,
                FileChange {
                    path: path.clone(),
                    diff: diff.clone(),
                    additions: *additions,
                    deletions: *deletions,
                },
            ),
            SessionEvent::TurnEnded { reason, .. } => match reason {
                TurnEndReason::Completed => {
                    self.close_turn(TurnStatus::Completed, at);
                    self.end_turn();
                }
                TurnEndReason::Interrupted => {
                    self.close_turn(TurnStatus::Stopped, at);
                    self.interrupt_turn();
                }
                TurnEndReason::Error { code, message } => {
                    self.close_turn(
                        TurnStatus::Failed {
                            code: Some(code.clone()),
                            message: message.clone(),
                        },
                        at,
                    );
                    self.fail_turn(message.clone());
                }
            },
            // Logs from before ADR 0012 end turns with these three.
            SessionEvent::Done { .. } => {
                self.close_turn(TurnStatus::Completed, at);
                self.end_turn();
            }
            SessionEvent::Interrupted { .. } => {
                self.close_turn(TurnStatus::Stopped, at);
                self.interrupt_turn();
            }
            SessionEvent::Error { message, .. } => {
                self.close_turn(
                    TurnStatus::Failed {
                        code: None,
                        message: message.clone(),
                    },
                    at,
                );
                self.fail_turn(message.clone());
            }
            _ => return false,
        }
        true
    }

    /// Appends a streamed chunk to the newest item when it streams the same
    /// kind of text, else starts a new item.
    fn stream(&mut self, reasoning: bool, chunk: &str) {
        if let Some(id) = self.streaming
            && let Some(last) = self.items.last_mut()
            && last.id == id
        {
            match &mut last.body {
                Body::Reasoning(text) if reasoning => return text.push_str(chunk),
                Body::Message {
                    role: Role::Assistant,
                    text,
                    ..
                } if !reasoning => return text.push_str(chunk),
                _ => {}
            }
        }
        let body = if reasoning {
            Body::Reasoning(chunk.to_owned())
        } else {
            Body::Message {
                role: Role::Assistant,
                text: chunk.to_owned(),
                steering: false,
                images: Vec::new(),
                at: None,
            }
        };
        let id = self.push(body);
        self.streaming = Some(id);
    }

    /// Removes the last typed message and everything after it.
    fn undo_last_message(&mut self) {
        let cut = self
            .items
            .iter()
            .rposition(|item| {
                matches!(
                    item.body,
                    Body::Message {
                        role: Role::User,
                        steering: false,
                        ..
                    }
                )
            })
            .unwrap_or(0);
        self.items.truncate(cut);
        self.user_seqs.retain(|id, _| *id < cut);
        self.turns.retain(|turn| turn.start < cut);
        self.running = false;
        self.error = None;
        self.streaming = None;
    }

    fn close_turn(&mut self, status: TurnStatus, at: Option<u64>) {
        if let Some(last) = self.turns.last_mut()
            && last.status == TurnStatus::Running
        {
            last.status = status;
            last.ended_at = at;
        }
    }

    fn end_turn(&mut self) {
        self.running = false;
        self.queued = None;
        self.streaming = None;
        // A question still waiting when the turn ends can no longer be
        // answered. Only this turn's items can hold one.
        for item in self.items.iter_mut().rev() {
            match &mut item.body {
                Body::Message {
                    role: Role::User,
                    steering: false,
                    ..
                } => break,
                Body::Tool(tool) => {
                    if let Some(card) = tool.question.as_mut()
                        && card.status == QuestionStatus::Pending
                    {
                        card.status = QuestionStatus::Cancelled;
                    }
                }
                _ => {}
            }
        }
    }

    fn interrupt_turn(&mut self) {
        for item in &mut self.items {
            if let Body::Tool(tool) = &mut item.body
                && tool.status == ToolStatus::Running
            {
                tool.status = ToolStatus::Stopped;
            }
        }
        self.push(Body::Notice(Notice::TurnInterrupted));
        self.end_turn();
    }

    fn fail_turn(&mut self, message: String) {
        self.error = Some(message);
        self.end_turn();
    }

    /// The turn an item belongs to, if any.
    pub fn turn_of(&self, index: usize) -> Option<&Turn> {
        self.turns.iter().rev().find(|turn| turn.start <= index)
    }
}

fn add_usage(sum: Option<&Usage>, add: &Usage) -> Usage {
    match sum {
        None => *add,
        Some(sum) => Usage {
            input: sum.input + add.input,
            output: sum.output + add.output,
            cache_read: sum.cache_read + add.cache_read,
            cache_write: sum.cache_write + add.cache_write,
        },
    }
}

/// The instruction files a system prompt holds, by their tags, and whether
/// it lists the available skills.
fn instruction_files(text: &str) -> (Vec<String>, bool) {
    const TAG: &str = "<project_instructions path=\"";
    let files = text
        .match_indices(TAG)
        .filter_map(|(at, _)| {
            let rest = &text[at + TAG.len()..];
            rest.find("\">").map(|end| rest[..end].to_owned())
        })
        .collect();
    (files, text.contains("<available_skills>"))
}

/// The helper a `subagent` result names in its details, if any.
fn helper_name(meta: Option<&Value>) -> Option<String> {
    match meta?.get("helper")? {
        Value::String(name) if !name.is_empty() => Some(name.clone()),
        _ => None,
    }
}

fn upsert_change(files: &mut Vec<FileChange>, change: FileChange) {
    // An edit that restores the original content leaves nothing to review.
    if change.diff.is_empty() {
        files.retain(|f| f.path != change.path);
        return;
    }
    match files.iter_mut().find(|f| f.path == change.path) {
        Some(file) => *file = change,
        None => files.push(change),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// An envelope from the event's JSON, as the host sends it.
    pub(crate) fn ev(seq: u64, event: Value) -> SessionEnvelope {
        let mut value = event;
        value["seq"] = json!(seq);
        value["session_id"] = json!("s1");
        serde_json::from_value(value).unwrap()
    }

    fn state(events: &[Value]) -> SessionState {
        let envelopes: Vec<_> = events
            .iter()
            .enumerate()
            .map(|(i, e)| ev(i as u64 + 1, e.clone()))
            .collect();
        SessionState::from_events(&envelopes)
    }

    fn text_of(item: &Item) -> &str {
        match &item.body {
            Body::Message { text, .. } | Body::Reasoning(text) => text,
            _ => "",
        }
    }

    #[test]
    fn follow_ups_show_for_the_last_turn_until_the_next_starts() {
        let mut s = state(&[
            json!({"type":"turn_started","turn":1}),
            json!({"type":"turn_ended","turn":1,"reason":{"kind":"completed"}}),
            json!({"type":"follow_ups","turn":1,"questions":["Why?","How?"]}),
        ]);
        assert_eq!(s.follow_ups, ["Why?", "How?"]);
        s.apply(&ev(
            4,
            json!({"type":"follow_ups","turn":0,"questions":["Old?"]}),
        ));
        assert_eq!(s.follow_ups, ["Why?", "How?"]);
        s.sent();
        assert!(s.follow_ups.is_empty());
    }

    #[test]
    fn typed_messages_keep_their_log_numbers_until_undone() {
        let s = state(&[
            json!({"type":"user_message","text":"first"}),
            json!({"type":"tool_call","call_id":"c1","name":"bash","args":{}}),
            json!({"type":"tool_call","call_id":"c2","name":"bash","args":{}}),
            json!({"type":"user_message","text":"nudge","source":"steering"}),
            json!({"type":"user_message","text":"second"}),
            json!({"type":"tool_call","call_id":"c3","name":"read_file","args":{}}),
        ]);
        assert_eq!(s.user_seqs.values().copied().collect::<Vec<_>>(), [1, 5]);
        assert_eq!(s.last_prompt().as_deref(), Some("second"));
        assert_eq!(
            s.tool_counts(),
            [("bash".to_string(), 2), ("read_file".to_string(), 1)]
        );

        let mut s = s;
        s.apply(&ev(7, json!({"type":"message_undone"})));
        assert_eq!(s.user_seqs.values().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(s.last_prompt().as_deref(), Some("first"));
    }

    #[test]
    fn a_compaction_notice_keeps_the_saving() {
        let s = state(&[json!({
            "type":"compacted","trigger":"manual","summary":"notes",
            "tokens_before":12000,"tokens_after":900
        })]);
        assert_eq!(
            s.items[0].body,
            Body::Notice(Notice::Compacted {
                near_limit: false,
                saved: Some((12_000, 900))
            })
        );
    }

    #[test]
    fn streamed_text_joins_until_a_tool_call_and_reasoning_is_its_own_item() {
        let s = state(&[
            json!({"type":"user_message","text":"hi"}),
            json!({"type":"turn_started","turn":1}),
            json!({"type":"reasoning_delta","turn":1,"step":1,"chunk":"think"}),
            json!({"type":"output","chunk":"Hel"}),
            json!({"type":"output","chunk":"lo"}),
            json!({"type":"tool_call","call_id":"c1","name":"bash","args":{}}),
            json!({"type":"output","chunk":"after"}),
        ]);
        let texts: Vec<_> = s.items.iter().map(text_of).collect();
        assert_eq!(texts, ["hi", "think", "Hello", "", "after"]);
        assert!(s.running);
        assert_eq!(s.turns[0].start, 1);
    }

    #[test]
    fn a_tool_call_takes_its_output_result_and_approval() {
        let mut events = vec![
            json!({"type":"tool_call","call_id":"c1","name":"bash","args":{"command":"ls"}}),
            json!({"type":"approval_requested","call_id":"c1","kind":"command","command":"ls","path":null,"diff":null}),
            json!({"type":"approval_resolved","call_id":"c1","decision":"approve"}),
        ];
        for i in 0..(MAX_SHELL_LINES + 2) {
            events.push(json!({"type":"tool_output","call_id":"c1","stream":"stdout","text":format!("{i}")}));
        }
        events.push(json!({"type":"tool_result","call_id":"c1","output":"ok","is_error":false,"exit_code":0}));
        let s = state(&events);
        let Body::Tool(tool) = &s.items[0].body else {
            panic!()
        };
        assert_eq!(tool.status, ToolStatus::Done);
        assert_eq!(tool.exit_code, Some(0));
        assert_eq!(tool.lines.len(), MAX_SHELL_LINES);
        assert_eq!(tool.hidden_lines, 2);
        assert_eq!(tool.lines[0].text, "2");
        assert_eq!(
            tool.approval.as_ref().and_then(|a| a.decision),
            Some(ApprovalDecision::Approve)
        );
    }

    #[test]
    fn turns_record_steps_usage_and_how_they_ended() {
        let s = state(&[
            json!({"type":"user_message","text":"a"}),
            json!({"type":"turn_started","turn":1,"agent":"reviewer"}),
            json!({"type":"step_ended","turn":1,"step":1,"usage":{"input":10,"output":2,"cache_read":0,"cache_write":0}}),
            json!({"type":"step_ended","turn":1,"step":2,"usage":{"input":5,"output":1,"cache_read":3,"cache_write":0}}),
            json!({"type":"turn_ended","turn":1,"reason":{"kind":"error","code":"PROVIDER_ERROR","message":"boom"}}),
        ]);
        let turn = &s.turns[0];
        assert_eq!(turn.steps, 2);
        assert_eq!(
            turn.usage.as_ref().map(|u| (u.input, u.cache_read)),
            Some((15, 3))
        );
        assert_eq!(turn.agent.as_deref(), Some("reviewer"));
        assert_eq!(
            turn.status,
            TurnStatus::Failed {
                code: Some("PROVIDER_ERROR".into()),
                message: "boom".into()
            }
        );
        assert_eq!(s.error.as_deref(), Some("boom"));
        assert!(!s.running);
    }

    #[test]
    fn the_context_use_is_the_latest_prompt_size_against_the_window() {
        let s = state(&[
            json!({"type":"request_context","provider":"p","model":"m","context_window":200000}),
            json!({"type":"turn_started","turn":1}),
            json!({"type":"step_ended","turn":1,"step":1,"usage":{"input":10,"output":2,"cache_read":0,"cache_write":0}}),
            json!({"type":"step_ended","turn":1,"step":2,"usage":{"input":5,"output":1,"cache_read":300,"cache_write":7}}),
        ]);
        assert_eq!(
            s.context,
            ContextUse {
                tokens: 312,
                window: Some(200_000)
            }
        );
    }

    #[test]
    fn stopping_a_turn_ends_running_tools_and_cancels_its_questions() {
        let s = state(&[
            json!({"type":"user_message","text":"a"}),
            json!({"type":"turn_started","turn":1}),
            json!({"type":"tool_call","call_id":"c1","name":"ask_user_question","args":{}}),
            json!({"type":"question_asked","call_id":"c1","questions":[]}),
            json!({"type":"turn_ended","turn":1,"reason":{"kind":"interrupted"}}),
        ]);
        let Body::Tool(tool) = &s.items[1].body else {
            panic!()
        };
        assert_eq!(tool.status, ToolStatus::Stopped);
        assert_eq!(
            tool.question.as_ref().map(|q| q.status),
            Some(QuestionStatus::Cancelled)
        );
        assert_eq!(s.items[2].body, Body::Notice(Notice::TurnInterrupted));
        assert_eq!(s.turns[0].status, TurnStatus::Stopped);
    }

    #[test]
    fn a_turn_shows_its_place_in_line_for_a_local_model_until_it_starts() {
        let waiting = state(&[
            json!({"type":"user_message","text":"a"}),
            json!({"type":"turn_started","turn":1}),
            json!({"type":"model_queued","position":2}),
        ]);
        assert_eq!(waiting.queued, Some(2));
        let started = state(&[
            json!({"type":"user_message","text":"a"}),
            json!({"type":"turn_started","turn":1}),
            json!({"type":"model_queued","position":1}),
            json!({"type":"model_queued","position":null}),
        ]);
        assert_eq!(started.queued, None);
        let stopped = state(&[
            json!({"type":"user_message","text":"a"}),
            json!({"type":"turn_started","turn":1}),
            json!({"type":"model_queued","position":1}),
            json!({"type":"turn_ended","turn":1,"reason":{"kind":"interrupted"}}),
        ]);
        assert_eq!(stopped.queued, None);
    }

    #[test]
    fn undo_removes_the_last_typed_message_and_what_followed() {
        let s = state(&[
            json!({"type":"user_message","text":"one"}),
            json!({"type":"turn_started","turn":1}),
            json!({"type":"output","chunk":"r1"}),
            json!({"type":"turn_ended","turn":1,"reason":{"kind":"completed"}}),
            json!({"type":"user_message","text":"two"}),
            json!({"type":"turn_started","turn":2}),
            json!({"type":"user_message","text":"steer","source":"steering"}),
            json!({"type":"output","chunk":"r2"}),
            json!({"type":"message_undone"}),
        ]);
        let texts: Vec<_> = s.items.iter().map(text_of).collect();
        assert_eq!(texts, ["one", "r1"]);
        assert_eq!(s.turns.len(), 1);
    }

    #[test]
    fn changed_files_are_kept_in_first_edit_order_and_dropped_when_restored() {
        let s = state(&[
            json!({"type":"file_changed","path":"a","diff":"d1","additions":1,"deletions":0}),
            json!({"type":"file_changed","path":"b","diff":"d2","additions":1,"deletions":0}),
            json!({"type":"file_changed","path":"a","diff":"d3","additions":2,"deletions":0}),
            json!({"type":"file_changed","path":"b","diff":"","additions":0,"deletions":0}),
        ]);
        assert_eq!(s.changed_files.len(), 1);
        assert_eq!(s.changed_files[0].diff, "d3");
    }

    #[test]
    fn the_system_prompt_names_its_instruction_files() {
        let s = state(&[json!({"type":"system_prompt","text":
            "x <project_instructions path=\"AGENTS.md\">..</project_instructions> <available_skills>"})]);
        assert_eq!(
            s.items[0].body,
            Body::Context {
                kind: ContextKind::SystemPrompt {
                    files: vec!["AGENTS.md".into()],
                    skills: true
                },
                text: "x <project_instructions path=\"AGENTS.md\">..</project_instructions> <available_skills>".into()
            }
        );
    }

    #[test]
    fn helpers_collect_their_calls_under_the_subagent_call() {
        let s = state(&[
            json!({"type":"tool_call","call_id":"c1","name":"subagent","args":{}}),
            json!({"type":"helper_tool_call","helper_call_id":"c1","helper":"Helper 1","call_id":"h1","name":"read","args":{},"turn":1,"step":1,"helper_step":1}),
            json!({"type":"helper_tool_result","helper_call_id":"c1","helper":"Helper 1","call_id":"h1","output":"x","is_error":false,"exit_code":null,"started_at":0,"ended_at":0}),
            json!({"type":"tool_result","call_id":"c1","output":"done","is_error":false,"meta":{"helper":"Helper 1"}}),
        ]);
        let Body::Tool(tool) = &s.items[0].body else {
            panic!()
        };
        let helper = tool.helper.as_ref().unwrap();
        assert_eq!(helper.name, "Helper 1");
        assert_eq!(helper.calls[0].status, ToolStatus::Done);
    }

    #[test]
    fn a_work_mode_change_shows_a_notice_and_is_remembered() {
        let state = state(&[json!({"type":"work_mode_changed","mode":"plan"})]);
        assert_eq!(state.work_mode, Some(WorkMode::Plan));
        assert!(matches!(
            state.items.last().map(|i| &i.body),
            Some(Body::Notice(Notice::WorkMode(WorkMode::Plan)))
        ));
    }

    #[test]
    fn a_checkpoint_shows_in_the_timeline() {
        let state = state(&[json!({"type":"checkpoint_created","checkpoint":{
            "number":2,"ref_name":"refs/ingenious/checkpoints/s1/2","commit":"abc",
            "label":"Before refactor","created_at":0}})]);
        assert_eq!(
            state.items.last().map(|i| &i.body),
            Some(&Body::Notice(Notice::Checkpoint {
                number: 2,
                label: "Before refactor".into()
            }))
        );
    }

    #[test]
    fn a_restore_shows_which_checkpoint_keeps_the_files_before_it() {
        let state = state(&[json!({"type":"checkpoint_restored","number":1,"saved":4})]);
        assert_eq!(
            state.items.last().map(|i| &i.body),
            Some(&Body::Notice(Notice::CheckpointRestored {
                number: 1,
                saved: 4
            }))
        );
    }
}
