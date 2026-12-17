//! A session's statistics: its turns, their steps and tool calls, with the
//! tokens and time each took (Issue #632).

pub mod view;

use std::collections::HashMap;

use protocol::types::{
    ApprovalDecision, HeaderReason, MessageSource, SessionEnvelope, SessionEvent, TurnEndReason,
    Usage,
};
use serde_json::Value;

use crate::i18n::{moment, number, t, tf};

/// Text kept for an answer or a tool result in a step's details.
pub const TEXT_LIMIT: usize = 16_000;

/// One tool call a step made.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolStat {
    pub call_id: String,
    pub name: String,
    /// Its target, cut to fit a table cell.
    pub hint: Option<String>,
    pub args: Value,
    /// The result's first [`TEXT_LIMIT`] characters.
    pub output: Option<String>,
    pub truncated: bool,
    /// Characters of its result, which the next request carries.
    pub chars: usize,
    pub lines: usize,
    /// Call to result; `None` without a result or recorded times.
    pub ms: Option<u64>,
    pub is_error: bool,
    pub added: Option<u64>,
    pub removed: Option<u64>,
    pub diff: Option<String>,
}

/// One model request and the tools it called.
#[derive(Clone, Debug, PartialEq)]
pub struct StepStat {
    pub turn: u32,
    pub step: u32,
    pub started_at: Option<u64>,
    pub ended_at: Option<u64>,
    pub first_token_ms: Option<u64>,
    pub generation_ms: Option<u64>,
    pub usage: Option<Usage>,
    pub tools: Vec<ToolStat>,
    pub answer: Option<String>,
}

/// A record that is not a step: a prompt, request or setting change.
#[derive(Clone, Debug, PartialEq)]
pub struct EventStat {
    pub label: String,
    pub subject: String,
    pub detail: String,
    pub at: Option<u64>,
}

/// A turn's rows in log order: a step (by its index in the turn's steps)
/// or an event logged around it.
#[derive(Clone, Debug, PartialEq)]
pub enum TurnRow {
    Step(usize),
    Event(EventStat),
}

/// How a turn ended, or that it has not yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnState {
    Running,
    Completed,
    Interrupted,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TurnStat {
    pub turn: u32,
    pub state: TurnState,
    /// The user's message that started it.
    pub trigger: Option<String>,
    pub started_at: Option<u64>,
    pub ended_at: Option<u64>,
    pub steps: Vec<StepStat>,
    pub rows: Vec<TurnRow>,
}

fn known(ts: u64) -> Option<u64> {
    (ts > 0).then_some(ts)
}

/// Text cut to one line of at most `max` characters, ending in "…".
fn clip(text: Option<&str>, max: usize) -> Option<String> {
    let value = text?.split_whitespace().collect::<Vec<_>>().join(" ");
    if value.is_empty() {
        return None;
    }
    if value.chars().count() <= max {
        return Some(value);
    }
    let kept: String = value.chars().take(max - 1).collect();
    Some(format!("{kept}…"))
}

/// A path's last two segments; a full path adds nothing to a table cell.
fn short_path(value: &str) -> String {
    let parts: Vec<_> = value.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    if parts.len() <= 2 {
        value.to_owned()
    } else {
        parts[parts.len() - 2..].join("/")
    }
}

/// A call's target as the Execution cell shows it.
pub fn tool_hint(name: &str, args: &Value) -> Option<String> {
    let pick = |keys: &[&str]| -> Option<String> {
        keys.iter().find_map(|key| {
            args.get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        })
    };
    match name {
        "read" | "write" | "edit" => clip(
            pick(&["file_path", "path", "file"])
                .map(|p| short_path(&p))
                .as_deref(),
            34,
        ),
        "grep" | "glob" => {
            let pattern = pick(&["pattern"])?;
            let text = match pick(&["include"]) {
                Some(include) => format!("{pattern} ({include})"),
                None => pattern,
            };
            clip(Some(&text), 34)
        }
        "bash" => {
            let text = pick(&["description"])
                .or_else(|| pick(&["command"]))
                .unwrap_or_default();
            clip(text.lines().next(), 30)
        }
        "browser_open" | "web_fetch" => {
            let url = pick(&["url"])?;
            let bare = url
                .strip_prefix("https://")
                .or_else(|| url.strip_prefix("http://"))
                .unwrap_or(&url);
            clip(Some(bare), 34)
        }
        _ => clip(
            pick(&["description", "query", "path", "file_path", "name"]).as_deref(),
            30,
        ),
    }
}

/// Line count; an empty string has none and a final newline adds none.
pub fn count_lines(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let lines = text.split('\n').count();
    if text.ends_with('\n') {
        lines - 1
    } else {
        lines
    }
}

/// Calls grouped by tool and target, in first-call order.
pub fn call_groups(tools: &[ToolStat]) -> Vec<(String, Option<String>, Vec<&ToolStat>)> {
    let mut groups: Vec<(String, Option<String>, Vec<&ToolStat>)> = Vec::new();
    for tool in tools {
        match groups
            .iter_mut()
            .find(|(name, hint, _)| *name == tool.name && *hint == tool.hint)
        {
            Some((_, _, calls)) => calls.push(tool),
            None => groups.push((tool.name.clone(), tool.hint.clone(), vec![tool])),
        }
    }
    groups
}

/// An answer's first non-empty line, for a one-line preview.
pub fn answer_preview(answer: Option<&str>) -> Option<String> {
    answer?
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

/// One line of a code block, with its diff sign.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeLine {
    /// ' ', '+' or '−'.
    pub sign: char,
    pub text: String,
}

/// A unified diff's changed and context lines, without its headers.
pub fn diff_lines(diff: &str) -> Vec<CodeLine> {
    diff.split('\n')
        .filter_map(|line| {
            if ["---", "+++", "@@", "diff ", "index "]
                .iter()
                .any(|head| line.starts_with(head))
            {
                return None;
            }
            let (sign, rest) = match line.chars().next()? {
                '+' => ('+', &line[1..]),
                '-' => ('−', &line[1..]),
                ' ' => (' ', &line[1..]),
                _ => return None,
            };
            Some(CodeLine {
                sign,
                text: rest.to_owned(),
            })
        })
        .collect()
}

/// Plain text as code lines.
pub fn plain_lines(text: &str) -> Vec<CodeLine> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split('\n')
        .map(|line| CodeLine {
            sign: ' ',
            text: line.to_owned(),
        })
        .collect()
}

/// A read's file: its path and content without the line numbers.
pub fn file_of(text: &str) -> Option<(Option<String>, Vec<CodeLine>)> {
    let start = text.find("<content>")? + "<content>".len();
    let end = start + text[start..].find("</content>")?;
    let body = text[start..end]
        .strip_prefix('\n')
        .unwrap_or(&text[start..end]);
    let body = body.strip_suffix('\n').unwrap_or(body);
    let path = text.find("<path>").and_then(|at| {
        let from = at + "<path>".len();
        text[from..]
            .find("</path>")
            .map(|len| text[from..from + len].trim().to_owned())
    });
    let lines = body
        .split('\n')
        .map(|line| {
            let trimmed = line.trim_start();
            let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
            let text = if digits > 0 && trimmed[digits..].starts_with(':') {
                let rest = &trimmed[digits + 1..];
                rest.strip_prefix(' ').unwrap_or(rest)
            } else {
                line
            };
            CodeLine {
                sign: ' ',
                text: text.to_owned(),
            }
        })
        .collect();
    Some((path, lines))
}

/// A character count: "943 chars", "6.1K chars".
pub fn format_chars(count: usize) -> String {
    let value = if count < 1000 {
        number(count as f64, 0)
    } else {
        format!("{}K", number(count as f64 / 1000.0, 1))
    };
    tf("stats.statisticsView.charsCount", &[("count", &value)])
}

fn text_of(content: &[Value]) -> Option<String> {
    let text: String = content
        .iter()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect();
    (!text.trim().is_empty()).then_some(text)
}

fn snake<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The event row an event makes, or `None` for events that are not rows.
fn event_row(
    envelope: &SessionEnvelope,
    asked: &mut HashMap<String, (String, String)>,
) -> Option<EventStat> {
    let at = known(envelope.ts);
    let row = |label: &str, subject: String, detail: String| EventStat {
        label: t(label),
        subject,
        detail,
        at,
    };
    Some(match &envelope.event {
        SessionEvent::SystemPrompt { text, .. } => row(
            "stats.event.systemPrompt",
            t("stats.event.set"),
            tf(
                "stats.event.setDetail",
                &[("size", &format_chars(text.chars().count()))],
            ),
        ),
        SessionEvent::RequestHeader {
            provider,
            model,
            tools,
            reason,
            ..
        } => {
            let reason = t(match reason {
                HeaderReason::First => "stats.reason.initial",
                HeaderReason::ModelChanged => "stats.reason.modelChanged",
                HeaderReason::ToolsChanged => "stats.reason.toolsChanged",
            });
            row(
                "stats.event.requestHeader",
                format!("{provider} / {model}"),
                tf(
                    "stats.event.requestHeaderDetail",
                    &[("reason", &reason), ("count", &tools.len().to_string())],
                ),
            )
        }
        SessionEvent::RequestContext {
            provider,
            model,
            context_window,
            ..
        } => {
            let model = format!("{provider} / {model}");
            let detail = match context_window {
                None => tf("stats.event.contextWindowUnknown", &[("model", &model)]),
                Some(size) => tf(
                    "stats.event.contextWindow",
                    &[("model", &model), ("size", &format_k_tokens(*size))],
                ),
            };
            row("stats.event.requestContext", model, detail)
        }
        SessionEvent::ApprovalRequested {
            call_id,
            kind,
            command,
            path,
            ..
        } => {
            let kind = snake(kind);
            let target = command
                .clone()
                .or_else(|| path.clone())
                .unwrap_or_else(|| kind.clone());
            asked.insert(call_id.clone(), (kind.clone(), target.clone()));
            row(
                "stats.event.approval",
                kind,
                tf("stats.event.waiting", &[("target", &target)]),
            )
        }
        SessionEvent::ApprovalResolved {
            call_id, decision, ..
        } => {
            let (kind, target) = asked
                .get(call_id)
                .cloned()
                .unwrap_or_else(|| (String::new(), call_id.clone()));
            let decision = t(match decision {
                ApprovalDecision::Approve => "stats.decision.allowedOnce",
                ApprovalDecision::AlwaysAllow => "stats.decision.alwaysAllowed",
                ApprovalDecision::Deny => "stats.decision.rejected",
            });
            row(
                "stats.event.approval",
                kind,
                tf(
                    "stats.event.decided",
                    &[("target", &target), ("decision", &decision)],
                ),
            )
        }
        SessionEvent::AssistantAttempt { error, .. } => row(
            "stats.event.modelAttempt",
            error.clone(),
            t("stats.event.modelAttemptDetail"),
        ),
        SessionEvent::ModelChanged { from, to, .. } => row(
            "stats.event.modelChanged",
            format!("{} / {}", to.provider, to.model),
            from.as_ref().map_or_else(String::new, |from| {
                tf(
                    "stats.event.modelChangedFrom",
                    &[("model", &format!("{} / {}", from.provider, from.model))],
                )
            }),
        ),
        SessionEvent::ApprovalModeChanged { mode, .. } => row(
            "stats.event.approvalMode",
            mode.as_str().replacen('_', "-", 1),
            String::new(),
        ),
        SessionEvent::SandboxChanged { sandbox, .. } => row(
            "stats.event.sandbox",
            sandbox.name.clone(),
            tf(
                if sandbox.network {
                    "stats.event.sandboxNetworkOn"
                } else {
                    "stats.event.sandboxNetworkOff"
                },
                &[("count", &sandbox.writable.len().to_string())],
            ),
        ),
        _ => return None,
    })
}

/// The session's turns with their steps, tools and event rows, from its
/// logged events in order.
pub fn build(events: &[SessionEnvelope]) -> Vec<TurnStat> {
    let mut turns: Vec<TurnStat> = Vec::new();
    let mut calls: HashMap<String, (usize, usize, usize)> = HashMap::new();
    let mut asked = HashMap::new();
    let mut last_human: Option<String> = None;
    let mut turn: Option<usize> = None;
    let mut step: Option<usize> = None;
    // Event rows logged during a step wait until the step's row is placed.
    let mut pending: Vec<EventStat> = Vec::new();

    fn flush(
        turns: &mut [TurnStat],
        turn: Option<usize>,
        step: &mut Option<usize>,
        pending: &mut Vec<EventStat>,
    ) {
        if let (Some(t), Some(s)) = (turn, *step) {
            turns[t].rows.push(TurnRow::Step(s));
            turns[t].rows.extend(pending.drain(..).map(TurnRow::Event));
        }
        *step = None;
        pending.clear();
    }

    for envelope in events {
        match &envelope.event {
            SessionEvent::UserMessage { text, source, .. } => {
                if *source != MessageSource::Steering {
                    last_human = Some(text.clone());
                }
            }
            SessionEvent::TurnStarted { turn: number, .. } => {
                flush(&mut turns, turn, &mut step, &mut pending);
                turns.push(TurnStat {
                    turn: *number,
                    state: TurnState::Running,
                    trigger: last_human.clone(),
                    started_at: known(envelope.ts),
                    ended_at: None,
                    steps: Vec::new(),
                    rows: Vec::new(),
                });
                turn = Some(turns.len() - 1);
            }
            SessionEvent::StepStarted {
                turn: in_turn,
                step: number,
                ..
            } => {
                flush(&mut turns, turn, &mut step, &mut pending);
                let Some(t) = turn else { continue };
                turns[t].steps.push(StepStat {
                    turn: *in_turn,
                    step: *number,
                    started_at: known(envelope.ts),
                    ended_at: None,
                    first_token_ms: None,
                    generation_ms: None,
                    usage: None,
                    tools: Vec::new(),
                    answer: None,
                });
                step = Some(turns[t].steps.len() - 1);
            }
            SessionEvent::AssistantMessage { content, .. } => {
                if let (Some(t), Some(s)) = (turn, step)
                    && let Some(text) = text_of(content)
                {
                    turns[t].steps[s].answer = Some(text);
                }
            }
            SessionEvent::ToolCall {
                call_id,
                name,
                args,
                ..
            } => {
                let (Some(t), Some(s)) = (turn, step) else {
                    continue;
                };
                let tools = &mut turns[t].steps[s].tools;
                tools.push(ToolStat {
                    call_id: call_id.clone(),
                    name: name.clone(),
                    hint: tool_hint(name, args),
                    args: args.clone(),
                    output: None,
                    truncated: false,
                    chars: 0,
                    lines: 0,
                    ms: None,
                    is_error: false,
                    added: None,
                    removed: None,
                    diff: None,
                });
                calls.insert(call_id.clone(), (t, s, tools.len() - 1));
            }
            SessionEvent::ToolResult {
                call_id,
                output,
                is_error,
                meta,
                started_at,
                ended_at,
                ..
            } => {
                let Some(&(t, s, i)) = calls.get(call_id) else {
                    continue;
                };
                let call = &mut turns[t].steps[s].tools[i];
                let chars = output.chars().count();
                call.output = Some(output.chars().take(TEXT_LIMIT).collect());
                call.truncated = chars > TEXT_LIMIT;
                call.chars = chars;
                call.lines = count_lines(output);
                call.is_error = *is_error;
                let field = |key: &str| meta.as_ref().and_then(|m| m.get(key));
                call.added = field("additions").and_then(Value::as_u64);
                call.removed = field("deletions").and_then(Value::as_u64);
                call.diff = field("diff").and_then(Value::as_str).map(str::to_owned);
                call.ms = (*started_at > 0).then(|| ended_at.saturating_sub(*started_at));
            }
            SessionEvent::StepEnded {
                usage,
                first_token_ms,
                generation_ms,
                ..
            } => {
                if let (Some(t), Some(s)) = (turn, step) {
                    let found = &mut turns[t].steps[s];
                    found.ended_at = known(envelope.ts);
                    found.first_token_ms = *first_token_ms;
                    found.generation_ms = *generation_ms;
                    found.usage = *usage;
                }
                flush(&mut turns, turn, &mut step, &mut pending);
            }
            SessionEvent::TurnEnded { reason, .. } => {
                flush(&mut turns, turn, &mut step, &mut pending);
                if let Some(t) = turn.take() {
                    turns[t].ended_at = known(envelope.ts);
                    turns[t].state = match reason {
                        TurnEndReason::Completed => TurnState::Completed,
                        TurnEndReason::Interrupted => TurnState::Interrupted,
                        TurnEndReason::Error { .. } => TurnState::Failed,
                    };
                }
            }
            SessionEvent::Done { .. } | SessionEvent::Interrupted { .. } => {
                flush(&mut turns, turn, &mut step, &mut pending);
                if let Some(t) = turn.take() {
                    turns[t].ended_at = known(envelope.ts);
                    turns[t].state = if matches!(envelope.event, SessionEvent::Done { .. }) {
                        TurnState::Completed
                    } else {
                        TurnState::Interrupted
                    };
                }
            }
            _ => {
                let Some(row) = event_row(envelope, &mut asked) else {
                    continue;
                };
                let Some(t) = turn else { continue };
                if step.is_some() {
                    pending.push(row);
                } else {
                    turns[t].rows.push(TurnRow::Event(row));
                }
            }
        }
    }
    flush(&mut turns, turn, &mut step, &mut pending);
    turns
}

/// Prompt size: fresh input, cache reads and cache writes.
pub fn context_tokens(usage: &Usage) -> u64 {
    usage.input + usage.cache_read + usage.cache_write
}

/// Cache reads as a share of the prompt; `None` without prompt tokens.
pub fn cache_hit(usage: &Usage) -> Option<f64> {
    let prompt = context_tokens(usage);
    (prompt > 0).then(|| usage.cache_read as f64 / prompt as f64)
}

/// Less than half the prompt came from the cache.
pub fn cache_miss(usage: Option<&Usage>) -> bool {
    usage.and_then(cache_hit).is_some_and(|hit| hit < 0.5)
}

/// A step's or a turn's time split and output speed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timing {
    pub first_token_ms: Option<u64>,
    pub generation_ms: Option<u64>,
    pub model_ms: Option<u64>,
    pub tool_ms: Option<u64>,
    pub total_ms: Option<u64>,
    /// The part of the total that is neither model nor tool time.
    pub other_ms: Option<u64>,
    /// Output tokens per second of generation.
    pub tps: Option<f64>,
}

fn sum(values: impl IntoIterator<Item = Option<u64>>) -> Option<u64> {
    values.into_iter().fold(None, |acc, v| match (acc, v) {
        (acc, None) => acc,
        (None, Some(v)) => Some(v),
        (Some(a), Some(v)) => Some(a + v),
    })
}

fn other(total: Option<u64>, model: Option<u64>, tool: Option<u64>) -> Option<u64> {
    total.map(|t| t.saturating_sub(model.unwrap_or(0) + tool.unwrap_or(0)))
}

/// A step's time split and output speed.
pub fn step_timing(step: &StepStat) -> Timing {
    let model_ms = sum([step.first_token_ms, step.generation_ms]);
    let tool_ms = sum(step.tools.iter().map(|t| t.ms));
    let total_ms = match (step.started_at, step.ended_at) {
        (Some(start), Some(end)) => Some(end.saturating_sub(start)),
        _ => None,
    };
    let tps = match (&step.usage, step.generation_ms) {
        (Some(usage), Some(ms)) if ms > 0 && usage.output > 0 => {
            Some(usage.output as f64 / (ms as f64 / 1000.0))
        }
        _ => None,
    };
    Timing {
        first_token_ms: step.first_token_ms,
        generation_ms: step.generation_ms,
        model_ms,
        tool_ms,
        total_ms,
        other_ms: other(total_ms, model_ms, tool_ms),
        tps,
    }
}

/// Whether context reads as the latest step's prompt or every prompt
/// added up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    Latest,
    Cumulative,
}

/// A turn's figures.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TurnTotals {
    pub timing: Timing,
    pub usage: Option<Usage>,
    pub context: Option<u64>,
    pub output: Option<u64>,
}

/// A turn's figures: sums over its steps, speed over all generation, and
/// its context as the latest step's or the sum of all.
pub fn turn_totals(turn: &TurnStat, basis: Basis) -> TurnTotals {
    let timings: Vec<Timing> = turn.steps.iter().map(step_timing).collect();
    let used: Vec<&Usage> = turn.steps.iter().filter_map(|s| s.usage.as_ref()).collect();
    let usage = (!used.is_empty()).then(|| {
        used.iter().fold(Usage::default(), |a, u| Usage {
            input: a.input + u.input,
            output: a.output + u.output,
            cache_read: a.cache_read + u.cache_read,
            cache_write: a.cache_write + u.cache_write,
        })
    });
    let generation_ms = sum(timings.iter().map(|t| t.generation_ms));
    let decode_tokens: u64 = turn
        .steps
        .iter()
        .filter(|s| s.generation_ms.is_some_and(|ms| ms > 0))
        .filter_map(|s| s.usage.map(|u| u.output))
        .sum();
    let first_token_ms = sum(timings.iter().map(|t| t.first_token_ms));
    let model_ms = sum(timings.iter().map(|t| t.model_ms));
    let tool_ms = sum(timings.iter().map(|t| t.tool_ms));
    let total_ms = match (turn.started_at, turn.ended_at) {
        (Some(start), Some(end)) => Some(end.saturating_sub(start)),
        _ => sum(timings.iter().map(|t| t.total_ms)),
    };
    let context = match basis {
        Basis::Latest => used.last().map(|u| context_tokens(u)),
        Basis::Cumulative => {
            (!used.is_empty()).then(|| used.iter().map(|u| context_tokens(u)).sum())
        }
    };
    let tps = match generation_ms {
        Some(ms) if ms > 0 && decode_tokens > 0 => {
            Some(decode_tokens as f64 / (ms as f64 / 1000.0))
        }
        _ => None,
    };
    TurnTotals {
        timing: Timing {
            first_token_ms,
            generation_ms,
            model_ms,
            tool_ms,
            total_ms,
            other_ms: other(total_ms, model_ms, tool_ms),
            tps,
        },
        usage,
        context,
        output: usage.map(|u| u.output),
    }
}

/// A duration: "864 ms", "2.27 s", "1.2 min"; a dash when unknown.
pub fn format_ms(ms: Option<u64>) -> String {
    let Some(ms) = ms else {
        return "—".into();
    };
    if ms < 1000 {
        tf("common.unitMs", &[("value", &number(ms as f64, 0))])
    } else if ms < 60_000 {
        tf("common.unitS", &[("value", &number(ms as f64 / 1000.0, 2))])
    } else {
        tf(
            "common.unitMin",
            &[("value", &number(ms as f64 / 60_000.0, 1))],
        )
    }
}

/// Tokens in thousands: two decimals below 1K, else one; millions from
/// ten million.
pub fn format_k_tokens(tokens: u64) -> String {
    if tokens >= 10_000_000 {
        return format!("{}M", number(tokens as f64 / 1_000_000.0, 1));
    }
    let k = tokens as f64 / 1000.0;
    format!("{}K", number(k, if k < 1.0 { 2 } else { 1 }))
}

/// Days since 1970-01-01 as (month, day), by Howard Hinnant's civil date
/// algorithm.
fn month_day(days: i64) -> (u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (month, day)
}

/// A logged time in this device's zone: (month, day, hour, minute, second,
/// millisecond).
fn local_parts(ts: u64) -> (u32, u32, u32, u32, u32, u32) {
    let at = moment(ts as i64);
    let local = at.seconds + i64::from(at.offset) * 60;
    let (month, day) = month_day(local.div_euclid(86_400));
    let of_day = local.rem_euclid(86_400) as u32;
    (
        month,
        day,
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60,
        (ts % 1000) as u32,
    )
}

/// A logged time of day as "HH:MM:SS", which lines up with logs.
pub fn format_clock(ts: u64) -> String {
    let (_, _, h, m, s, _) = local_parts(ts);
    format!("{h:02}:{m:02}:{s:02}")
}

/// A logged time as "MM-DD HH:MM", with seconds and ms when `precise`.
pub fn format_clock_ms(ts: u64, precise: bool) -> String {
    let (month, day, h, m, s, ms) = local_parts(ts);
    if precise {
        format!("{month:02}-{day:02} {h:02}:{m:02}:{s:02}.{ms:03}")
    } else {
        format!("{month:02}-{day:02} {h:02}:{m:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn envelope(seq: u64, ts: u64, event: Value) -> SessionEnvelope {
        let mut value = event;
        value["seq"] = json!(seq);
        value["ts"] = json!(ts);
        if value.get("session_id").is_none() {
            value["session_id"] = json!("s");
        }
        serde_json::from_value(value).expect("an envelope")
    }

    fn log() -> Vec<SessionEnvelope> {
        vec![
            envelope(
                1,
                1000,
                json!({"type": "user_message", "text": "Fix the bug", "source": "human", "images": []}),
            ),
            envelope(
                2,
                1000,
                json!({"type": "turn_started", "turn": 1, "quick_answer": false, "agent": null}),
            ),
            envelope(
                3,
                1000,
                json!({"type": "step_started", "turn": 1, "step": 1}),
            ),
            envelope(
                4,
                1100,
                json!({"type": "tool_call", "call_id": "c1", "name": "read", "args": {"file_path": "/a/b/c/main.rs"}, "turn": 1, "step": 1}),
            ),
            envelope(
                5,
                1300,
                json!({"type": "tool_result", "call_id": "c1", "output": "one\ntwo\n", "is_error": false, "exit_code": null, "meta": null, "started_at": 1100, "ended_at": 1300}),
            ),
            envelope(
                6,
                1350,
                json!({"type": "approval_mode_changed", "mode": "full_auto"}),
            ),
            envelope(
                7,
                2000,
                json!({"type": "step_ended", "turn": 1, "step": 1, "usage": {"input": 100, "output": 50, "cache_read": 300, "cache_write": 0}, "first_token_ms": 200, "generation_ms": 500}),
            ),
            envelope(
                8,
                2000,
                json!({"type": "step_started", "turn": 1, "step": 2}),
            ),
            envelope(
                9,
                2100,
                json!({"type": "assistant_message", "turn": 1, "step": 2, "content": [{"type": "text", "text": "\nDone.\nAll fixed."}], "provider": "p", "model": "m", "usage": null}),
            ),
            envelope(
                10,
                3000,
                json!({"type": "step_ended", "turn": 1, "step": 2, "usage": {"input": 10, "output": 20, "cache_read": 0, "cache_write": 0}, "first_token_ms": 100, "generation_ms": 400}),
            ),
            envelope(
                11,
                3000,
                json!({"type": "turn_ended", "turn": 1, "reason": {"kind": "completed"}}),
            ),
        ]
    }

    #[test]
    fn a_log_folds_into_turns_steps_and_rows() {
        let turns = build(&log());
        assert_eq!(turns.len(), 1);
        let turn = &turns[0];
        assert_eq!(turn.state, TurnState::Completed);
        assert_eq!(turn.trigger.as_deref(), Some("Fix the bug"));
        assert_eq!(turn.steps.len(), 2);
        let read = &turn.steps[0].tools[0];
        assert_eq!(read.hint.as_deref(), Some("c/main.rs"));
        assert_eq!((read.lines, read.chars, read.ms), (2, 8, Some(200)));
        assert_eq!(
            answer_preview(turn.steps[1].answer.as_deref()).as_deref(),
            Some("Done.")
        );
        // The mode change logged during step 1 follows its row.
        assert!(matches!(turn.rows[0], TurnRow::Step(0)));
        assert!(matches!(&turn.rows[1], TurnRow::Event(e) if e.subject == "full-auto"));
        assert!(matches!(turn.rows[2], TurnRow::Step(1)));
    }

    #[test]
    fn timings_split_model_tool_and_other_time() {
        let turns = build(&log());
        let first = step_timing(&turns[0].steps[0]);
        assert_eq!(first.model_ms, Some(700));
        assert_eq!(first.tool_ms, Some(200));
        assert_eq!(first.total_ms, Some(1000));
        assert_eq!(first.other_ms, Some(100));
        assert_eq!(first.tps, Some(100.0));
        let latest = turn_totals(&turns[0], Basis::Latest);
        assert_eq!(latest.context, Some(10));
        assert_eq!(latest.timing.total_ms, Some(2000));
        assert_eq!(latest.output, Some(70));
        let all = turn_totals(&turns[0], Basis::Cumulative);
        assert_eq!(all.context, Some(410));
        assert!(!cache_miss(turns[0].steps[0].usage.as_ref()));
        assert!(cache_miss(turns[0].steps[1].usage.as_ref()));
    }

    #[test]
    fn hints_name_the_target_briefly() {
        assert_eq!(
            tool_hint("grep", &json!({"pattern": "foo", "include": "*.rs"})).as_deref(),
            Some("foo (*.rs)")
        );
        assert_eq!(
            tool_hint("web_fetch", &json!({"url": "https://example.com/a"})).as_deref(),
            Some("example.com/a")
        );
        assert_eq!(
            tool_hint("bash", &json!({"command": "cargo test\necho"})).as_deref(),
            Some("cargo test")
        );
        let long = "x".repeat(50);
        assert_eq!(
            tool_hint("other", &json!({ "query": long })).map(|h| h.chars().count()),
            Some(30)
        );
        assert_eq!(tool_hint("bash", &json!({})), None);
    }

    #[test]
    fn diffs_and_files_become_code_lines() {
        let lines = diff_lines("--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n same");
        let signs: Vec<char> = lines.iter().map(|l| l.sign).collect();
        assert_eq!(signs, vec!['−', '+', ' ']);
        let (path, lines) =
            file_of("<path>/x/y.rs</path>\n<content>\n1: fn a() {}\n2: }\n</content>").unwrap();
        assert_eq!(path.as_deref(), Some("/x/y.rs"));
        assert_eq!(lines[0].text, "fn a() {}");
        assert_eq!(lines.len(), 2);
        assert_eq!(count_lines(""), 0);
        assert_eq!(count_lines("a\nb"), 2);
    }

    #[test]
    fn figures_read_in_short_units() {
        assert_eq!(format_ms(None), "—");
        assert_eq!(format_ms(Some(864)), "864 ms");
        assert_eq!(format_ms(Some(2270)), "2.27 s");
        assert_eq!(format_ms(Some(72_000)), "1.2 min");
        assert_eq!(format_k_tokens(500), "0.5K");
        assert_eq!(format_k_tokens(12_345), "12.3K");
        assert_eq!(format_k_tokens(12_000_000), "12M");
        assert_eq!(format_chars(943), "943 chars");
        assert_eq!(format_chars(6100), "6.1K chars");
        assert_eq!(month_day(0), (1, 1));
        assert_eq!(month_day(19_723), (1, 1));
        assert_eq!(month_day(19_782), (2, 29));
    }
}
