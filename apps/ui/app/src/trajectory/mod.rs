//! The Trajectory view's model (Issue #629): a session's log folded into
//! one record per thing that happened, in log order. Pure, so the view
//! rebuilds it as events arrive.

pub mod view;

use std::collections::HashMap;

use protocol::types::{MessageSource, SessionEnvelope, SessionEvent, ToolSchema, Usage};
use serde_json::Value;

use crate::i18n::t;

/// What a record is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    System,
    User,
    Context,
    Assistant,
    Tool,
}

impl Kind {
    pub fn label(self) -> String {
        t(match self {
            Kind::System => "trajectory.kind.system",
            Kind::User => "trajectory.kind.user",
            Kind::Context => "trajectory.kind.context",
            Kind::Assistant => "trajectory.kind.assistant",
            Kind::Tool => "trajectory.kind.tool",
        })
    }

    pub fn tone(self) -> &'static str {
        match self {
            Kind::System => "bg-muted text-muted-foreground",
            Kind::User => "bg-blue-500/10 text-blue-700 dark:text-blue-300",
            Kind::Context => "bg-green-500/10 text-green-700 dark:text-green-300",
            Kind::Assistant => "bg-violet-500/10 text-violet-700 dark:text-violet-300",
            Kind::Tool => "bg-orange-500/10 text-orange-700 dark:text-orange-300",
        }
    }
}

/// One block of a reply.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Thinking(String),
    Text(String),
    ToolCall { name: String, input: String },
}

/// A tool call's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStatus {
    Pending,
    Completed,
    Failed,
}

/// What a record holds beyond the common fields.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    System {
        text: String,
        tools: Vec<ToolSchema>,
    },
    User {
        text: String,
        source: MessageSource,
    },
    Context {
        source: String,
        text: String,
    },
    Assistant {
        request: u32,
        blocks: Vec<Block>,
        provider: String,
        model: String,
        usage: Option<Usage>,
        first_token_ms: Option<u64>,
        generation_ms: Option<u64>,
        started_at: Option<u64>,
        ended_at: Option<u64>,
    },
    Tool {
        name: String,
        args: Value,
        output: Option<String>,
        meta: Option<Value>,
        status: ToolStatus,
        started_at: Option<u64>,
        ended_at: Option<u64>,
    },
}

/// One thing that happened.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// Stable, so a selection survives new events.
    pub id: String,
    pub turn: Option<u32>,
    pub step: Option<u32>,
    /// Logged time in ms since the epoch.
    pub at: Option<u64>,
    /// One line for the ledger.
    pub preview: String,
    pub body: Body,
}

impl Record {
    pub fn kind(&self) -> Kind {
        match self.body {
            Body::System { .. } => Kind::System,
            Body::User { .. } => Kind::User,
            Body::Context { .. } => Kind::Context,
            Body::Assistant { .. } => Kind::Assistant,
            Body::Tool { .. } => Kind::Tool,
        }
    }

    /// How long it took, when both ends were logged or the model timed it.
    pub fn duration_ms(&self) -> Option<u64> {
        match &self.body {
            Body::Assistant {
                first_token_ms,
                generation_ms,
                started_at,
                ended_at,
                ..
            } => {
                if first_token_ms.is_some() || generation_ms.is_some() {
                    Some(first_token_ms.unwrap_or(0) + generation_ms.unwrap_or(0))
                } else {
                    Some(ended_at.as_ref()?.saturating_sub(*started_at.as_ref()?))
                }
            }
            Body::Tool {
                started_at,
                ended_at,
                ..
            } => Some(ended_at.as_ref()?.saturating_sub(*started_at.as_ref()?)),
            _ => None,
        }
    }

    /// All of its text, for search.
    fn search_text(&self) -> String {
        match &self.body {
            Body::System { text, .. } => format!("{}\n{text}", self.preview),
            Body::User { text, .. } | Body::Context { text, .. } => text.clone(),
            Body::Assistant { blocks, .. } => blocks
                .iter()
                .map(|b| match b {
                    Block::Thinking(text) | Block::Text(text) => text.clone(),
                    Block::ToolCall { name, input } => format!("{name} {input}"),
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Body::Tool {
                name, args, output, ..
            } => {
                format!("{name} {args}\n{}", output.as_deref().unwrap_or(""))
            }
        }
    }

    /// Whether its text holds `query`, ignoring case.
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty() || self.search_text().to_lowercase().contains(&query)
    }
}

const PREVIEW_SOURCE: usize = 2_048;
const PREVIEW_OUTPUT: usize = 512;

/// `[text](link)` becomes `text`, and `![alt](src)` becomes `alt`.
fn drop_links(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let (before, after) = rest.split_at(open);
        let before = before.strip_suffix('!').unwrap_or(before);
        out.push_str(before);
        let link = after[1..]
            .find("](")
            .and_then(|close| Some((close, after[close + 3..].find(')')?)));
        match link {
            Some((close, end)) => {
                out.push_str(&after[1..close + 1]);
                rest = &after[close + 3 + end + 1..];
            }
            None => {
                out.push('[');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A line's list, heading or quote marker dropped.
fn drop_marker(line: &str) -> &str {
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix('>') {
        return rest.trim_start();
    }
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(marker) {
            return rest;
        }
    }
    let hashes = trimmed.chars().take_while(|&c| c == '#').count();
    if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
        return trimmed[hashes..].trim_start();
    }
    let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0
        && let Some(rest) = trimmed[digits..]
            .strip_prefix(". ")
            .or_else(|| trimmed[digits..].strip_prefix(") "))
    {
        return rest;
    }
    trimmed
}

/// Markdown as one plain line for the ledger: marks, links and list
/// markers dropped, at most 512 characters, "…" when cut. Reads only the
/// first 2,048 characters, so a long record costs no more than a short
/// one.
pub fn preview_text(text: &str) -> String {
    let source: String = text.chars().take(PREVIEW_SOURCE).collect();
    let cut_source = source.chars().count() < text.chars().count();
    let plain = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("```"))
        .map(|line| {
            drop_links(drop_marker(line))
                .replace("**", "")
                .replace("__", "")
                .replace('`', "")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let compact = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let preview: String = compact.chars().take(PREVIEW_OUTPUT).collect();
    let preview = preview.trim_end().to_string();
    if cut_source || preview.chars().count() < compact.chars().count() {
        format!("{preview}…")
    } else {
        preview
    }
}

/// An assistant message's content as typed blocks.
fn blocks_of(content: &[Value]) -> Vec<Block> {
    content
        .iter()
        .filter_map(|raw| {
            let text = |key: &str| raw.get(key).and_then(Value::as_str).unwrap_or("");
            match raw.get("type")?.as_str()? {
                "thinking" | "reasoning" => {
                    let body = if text("thinking").is_empty() {
                        text("text")
                    } else {
                        text("thinking")
                    };
                    Some(Block::Thinking(body.to_string()))
                }
                "text" => Some(Block::Text(text("text").to_string())),
                "tool_use" => Some(Block::ToolCall {
                    name: text("name").to_string(),
                    input: raw
                        .get("input")
                        .map(Value::to_string)
                        .unwrap_or_else(|| "{}".into()),
                }),
                _ => None,
            }
        })
        .collect()
}

/// The instruction files a system prompt carries, with their text.
fn instructions_of(text: &str) -> Vec<(String, String)> {
    const OPEN: &str = "<project_instructions path=\"";
    const CLOSE: &str = "</project_instructions>";
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        let after = &rest[start + OPEN.len()..];
        let Some(quote) = after.find("\">") else {
            break;
        };
        let path = &after[..quote];
        let body_start = &after[quote + 2..];
        let Some(end) = body_start.find(CLOSE) else {
            break;
        };
        let body = body_start[..end]
            .strip_prefix('\n')
            .unwrap_or(&body_start[..end]);
        let body = body.strip_suffix('\n').unwrap_or(body);
        out.push((path.to_string(), body.to_string()));
        rest = &body_start[end + CLOSE.len()..];
    }
    out
}

/// Where the turn's opening message sits, or `None` once the turn has a
/// reply.
fn opening_of(records: &[Record], turn: Option<u32>) -> Option<usize> {
    for (i, record) in records.iter().enumerate().rev() {
        match &record.body {
            Body::Assistant { .. } => return None,
            Body::User {
                source: MessageSource::Human,
                ..
            } => return (record.turn == turn).then_some(i),
            _ => {}
        }
    }
    None
}

fn known(ts: u64) -> Option<u64> {
    (ts > 0).then_some(ts)
}

/// Folds a session's events into records.
pub fn build(events: &[SessionEnvelope]) -> Vec<Record> {
    let mut records: Vec<Record> = Vec::new();
    let mut tools: HashMap<String, usize> = HashMap::new();
    let mut schemas: Vec<ToolSchema> = Vec::new();
    let (mut provider, mut model) = (String::new(), String::new());
    let (mut turn, mut step) = (None::<u32>, None::<u32>);
    let mut request = 0u32;
    let mut step_start = None::<u64>;
    let mut reply = None::<usize>;
    let mut systems = 0;
    // Messages logged before their turn started belong to that turn.
    let mut waiting: Vec<usize> = Vec::new();

    for envelope in events {
        let at = known(envelope.ts);
        match &envelope.event {
            SessionEvent::SessionStarted {
                provider: p,
                model: m,
                ..
            } => {
                provider = p.clone();
                model = m.clone();
            }
            SessionEvent::UserMessage { text, source, .. } => {
                waiting.push(records.len());
                records.push(Record {
                    id: format!("user:{}", envelope.seq),
                    turn,
                    step: None,
                    at,
                    preview: preview_text(text),
                    body: Body::User {
                        text: text.clone(),
                        source: *source,
                    },
                });
            }
            SessionEvent::TurnStarted { turn: started, .. } => {
                turn = Some(*started);
                step = None;
                for &i in &waiting {
                    if matches!(
                        records[i].body,
                        Body::User {
                            source: MessageSource::Human,
                            ..
                        }
                    ) {
                        records[i].turn = Some(*started);
                    }
                }
            }
            SessionEvent::StepStarted { step: started, .. } => {
                step = Some(*started);
                step_start = at;
                reply = None;
                for &i in &waiting {
                    records[i].turn = records[i].turn.or(turn);
                    records[i].step = Some(*started);
                }
                waiting.clear();
            }
            SessionEvent::RequestHeader {
                provider: p,
                model: m,
                tools: offered,
                ..
            } => {
                provider = p.clone();
                model = m.clone();
                schemas = offered.clone();
                for record in &mut records {
                    if let Body::System { tools, .. } = &mut record.body
                        && tools.is_empty()
                    {
                        *tools = schemas.clone();
                    }
                }
            }
            SessionEvent::ModelChanged { to, .. } => {
                provider = to.provider.clone();
                model = to.model.clone();
            }
            SessionEvent::SystemPrompt { text, .. } => {
                systems += 1;
                let system = Record {
                    id: format!("system:{}", envelope.seq),
                    turn,
                    step,
                    at,
                    preview: t(if systems == 1 {
                        "trajectory.buildTrajectory.initialSystemPrompt"
                    } else {
                        "trajectory.buildTrajectory.systemPromptUpdated"
                    }),
                    body: Body::System {
                        text: text.clone(),
                        tools: schemas.clone(),
                    },
                };
                // A prompt set before the turn's first reply heads the
                // turn; one that changes during the turn stays where it
                // happened.
                match opening_of(&records, turn) {
                    Some(at) => {
                        records.insert(at, system);
                        for i in waiting.iter_mut().chain(tools.values_mut()) {
                            if *i >= at {
                                *i += 1;
                            }
                        }
                    }
                    None => records.push(system),
                }
                for (path, file) in instructions_of(text) {
                    records.push(Record {
                        id: format!("context:{}:{path}", envelope.seq),
                        turn,
                        step,
                        at,
                        preview: preview_text(&file),
                        body: Body::Context {
                            source: path,
                            text: file,
                        },
                    });
                }
            }
            SessionEvent::AssistantMessage {
                turn: of_turn,
                step: of_step,
                content,
                provider: p,
                model: m,
                usage,
                ..
            } => {
                request += 1;
                let blocks = blocks_of(content);
                let text = blocks
                    .iter()
                    .filter_map(|b| match b {
                        Block::Text(text) => Some(text.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let preview = match preview_text(&text) {
                    p if p.is_empty() => t("trajectory.buildTrajectory.toolCallOnly"),
                    p => p,
                };
                reply = Some(records.len());
                records.push(Record {
                    // Turn and step, not the running count, so loading
                    // more history keeps what an id points to.
                    id: format!("reply:{of_turn}.{of_step}"),
                    turn: Some(*of_turn),
                    step: Some(*of_step),
                    at,
                    preview,
                    body: Body::Assistant {
                        request,
                        blocks,
                        provider: if p.is_empty() {
                            provider.clone()
                        } else {
                            p.clone()
                        },
                        model: if m.is_empty() {
                            model.clone()
                        } else {
                            m.clone()
                        },
                        usage: *usage,
                        first_token_ms: None,
                        generation_ms: None,
                        started_at: step_start,
                        ended_at: None,
                    },
                });
            }
            SessionEvent::ToolCall {
                call_id,
                name,
                args,
                turn: of_turn,
                step: of_step,
                ..
            } => {
                tools.insert(call_id.clone(), records.len());
                records.push(Record {
                    id: format!("tool:{call_id}"),
                    turn: Some(*of_turn),
                    step: Some(*of_step),
                    at,
                    preview: format!("{name} {args}"),
                    body: Body::Tool {
                        name: name.clone(),
                        args: args.clone(),
                        output: None,
                        meta: None,
                        status: ToolStatus::Pending,
                        started_at: at,
                        ended_at: None,
                    },
                });
            }
            SessionEvent::ToolResult {
                call_id,
                output: result,
                is_error,
                meta: result_meta,
                started_at: began,
                ended_at: ended,
                ..
            } => {
                let Some(&i) = tools.get(call_id) else {
                    continue;
                };
                let record = &mut records[i];
                if let Body::Tool {
                    name,
                    args,
                    output,
                    meta,
                    status,
                    started_at,
                    ended_at,
                } = &mut record.body
                {
                    *output = Some(result.clone());
                    *meta = result_meta.clone();
                    *status = if *is_error {
                        ToolStatus::Failed
                    } else {
                        ToolStatus::Completed
                    };
                    if *began > 0 {
                        *started_at = Some(*began);
                    }
                    *ended_at = known(*ended).or(at);
                    record.preview = format!("{name} {args} → {}", preview_text(result));
                }
            }
            SessionEvent::StepEnded {
                turn: of_turn,
                step: of_step,
                usage: logged,
                first_token_ms: first,
                generation_ms: generation,
                ..
            } => {
                let Some(i) = reply else { continue };
                let record = &mut records[i];
                if record.turn == Some(*of_turn)
                    && record.step == Some(*of_step)
                    && let Body::Assistant {
                        usage,
                        first_token_ms,
                        generation_ms,
                        ended_at,
                        ..
                    } = &mut record.body
                {
                    *ended_at = at;
                    *first_token_ms = *first;
                    *generation_ms = *generation;
                    if logged.is_some() {
                        *usage = *logged;
                    }
                }
            }
            _ => {}
        }
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn log(events: Vec<Value>) -> Vec<SessionEnvelope> {
        events
            .into_iter()
            .enumerate()
            .map(|(i, mut e)| {
                e["seq"] = json!(i as u64 + 1);
                e["ts"] = json!(1_000 + i as u64 * 100);
                e["session_id"] = json!("s");
                serde_json::from_value(e).unwrap()
            })
            .collect()
    }

    fn sample() -> Vec<SessionEnvelope> {
        log(vec![
            json!({"type":"session_started","cwd":"/p","provider":"anthropic","model":"m1","approval_mode":"ask","sandbox":null}),
            json!({"type":"user_message","text":"Fix the **bug** in `main.rs`","source":"human"}),
            json!({"type":"turn_started","turn":1,"quick_answer":false}),
            json!({"type":"system_prompt","text":"You help.\n<project_instructions path=\"AGENTS.md\">\nBe brief.\n</project_instructions>"}),
            json!({"type":"request_header","provider":"anthropic","model":"m1","max_tokens":100,"tools":[{"name":"read","description":"Reads","parameters":{}}],"reason":"first"}),
            json!({"type":"step_started","turn":1,"step":1}),
            json!({"type":"assistant_message","turn":1,"step":1,"content":[{"type":"thinking","thinking":"Look first"},{"type":"tool_use","name":"read","input":{"path":"main.rs"}}],"provider":"","model":"","usage":null}),
            json!({"type":"tool_call","call_id":"c1","name":"read","args":{"path":"main.rs"},"turn":1,"step":1}),
            json!({"type":"tool_result","call_id":"c1","output":"fn main() {}","is_error":false,"started_at":1700,"ended_at":1750}),
            json!({"type":"step_ended","turn":1,"step":1,"usage":{"input":10,"output":5,"cache_read":0,"cache_write":0},"first_token_ms":30,"generation_ms":70}),
        ])
    }

    #[test]
    fn a_turn_folds_into_ordered_records() {
        let records = build(&sample());
        let kinds: Vec<Kind> = records.iter().map(Record::kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::System,
                Kind::User,
                Kind::Context,
                Kind::Assistant,
                Kind::Tool
            ]
        );
        assert_eq!(records[1].preview, "Fix the bug in main.rs");
        assert_eq!(records[1].turn, Some(1));
        assert_eq!(records[1].step, Some(1));
        let Body::System { tools, .. } = &records[0].body else {
            panic!()
        };
        assert_eq!(tools.len(), 1, "the prompt gets the request's tools");
        assert_eq!(records[2].preview, "Be brief.");
        assert_eq!(records[3].preview, "(tool call only)");
        assert_eq!(records[3].duration_ms(), Some(100));
        let Body::Assistant { model, usage, .. } = &records[3].body else {
            panic!()
        };
        assert_eq!(model, "m1");
        assert_eq!(usage.as_ref().map(|u| u.input), Some(10));
        let Body::Tool { status, .. } = &records[4].body else {
            panic!()
        };
        assert_eq!(*status, ToolStatus::Completed);
        assert_eq!(records[4].duration_ms(), Some(50));
        assert!(records[4].preview.ends_with("→ fn main() {}"));
    }

    #[test]
    fn search_reads_every_kind_of_text() {
        let records = build(&sample());
        let hits: Vec<Kind> = records
            .iter()
            .filter(|r| r.matches("MAIN.rs"))
            .map(Record::kind)
            .collect();
        assert_eq!(hits, [Kind::User, Kind::Assistant, Kind::Tool]);
        assert!(records.iter().all(|r| r.matches("  ")));
    }

    #[test]
    fn previews_drop_marks_and_cut_long_text() {
        assert_eq!(
            preview_text("# Title\n- one [link](http://x)\n```rs\ncode\n```"),
            "Title one link code"
        );
        assert_eq!(
            preview_text("![alt](a.png) and 1. first"),
            "alt and 1. first"
        );
        let long = "word ".repeat(200);
        let cut = preview_text(&long);
        assert!(cut.ends_with('…'));
        assert!(cut.chars().count() <= PREVIEW_OUTPUT + 1);
    }
}
