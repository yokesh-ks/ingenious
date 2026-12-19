//! The Statistics tab: one row per turn expanding to its steps, with
//! context, output, cache hit, timing and an SVG time bar for each; the
//! total row comes from the host's fold of the whole log.

use std::collections::HashSet;

use dioxus::prelude::*;
use protocol::types::{SessionEvent, SessionStats, Usage};

use super::{
    Basis, CodeLine, EventStat, StepStat, TEXT_LIMIT, Timing, ToolStat, TurnRow, TurnStat,
    TurnState, answer_preview, build, cache_hit, cache_miss, call_groups, context_tokens,
    diff_lines, file_of, format_chars, format_clock, format_clock_ms, format_k_tokens, format_ms,
    plain_lines, step_timing, turn_totals,
};
use crate::host::use_host;
use crate::i18n::{count, number, percent, t, tf};
use crate::markdown::view::Markdown;
use crate::settings::{GHOST, Toggle};
use crate::shell::encode;
use crate::trajectory::view::use_session_log;
use crate::views::copy_button::CopyButton;

const COLUMNS: [(&str, &str, &str); 11] = [
    ("stats.column.turnStep", "stats.column.turnStepHint", "13%"),
    ("stats.column.trigger", "stats.column.triggerHint", "15%"),
    (
        "stats.column.execution",
        "stats.column.executionHint",
        "13.5%",
    ),
    ("stats.column.context", "stats.column.contextHint", "5.5%"),
    ("stats.column.output", "stats.column.outputHint", "5.5%"),
    ("stats.column.cacheHit", "stats.column.cacheHitHint", "6.5%"),
    (
        "stats.column.firstToken",
        "stats.column.firstTokenHint",
        "6%",
    ),
    ("stats.column.modelTime", "stats.column.modelTimeHint", "6%"),
    (
        "stats.column.outputSpeed",
        "stats.column.outputSpeedHint",
        "7.5%",
    ),
    ("stats.column.toolTime", "stats.column.toolTimeHint", "6%"),
    (
        "stats.column.totalTime",
        "stats.column.totalTimeHint",
        "15.5%",
    ),
];

/// SVG fills and text colours, one per tool by a hash of its name.
const TOOL_FILLS: [&str; 6] = [
    "fill-blue-500",
    "fill-green-500",
    "fill-violet-500",
    "fill-amber-500",
    "fill-pink-500",
    "fill-teal-500",
];
const TOOL_TEXT: [&str; 6] = [
    "font-medium text-blue-600 dark:text-blue-400",
    "font-medium text-green-600 dark:text-green-400",
    "font-medium text-violet-600 dark:text-violet-400",
    "font-medium text-amber-600 dark:text-amber-400",
    "font-medium text-pink-600 dark:text-pink-400",
    "font-medium text-teal-600 dark:text-teal-400",
];

/// The time bar's parts: first token, generation, tools and the rest.
const BAR_FILLS: [&str; 4] = [
    "fill-sky-300",
    "fill-blue-600",
    "fill-orange-400",
    "fill-muted-foreground/30",
];
/// The bar's width in px at the longest time of its level.
const BAR_WIDTH: f64 = 64.0;
/// Gaps between steps below this are scheduler noise and stay hidden.
const STEP_GAP_MIN_MS: u64 = 1_000;
/// Calls listed in a step's details.
const CALL_LIMIT: usize = 12;
/// Lines shown in one code block.
const CODE_LINE_LIMIT: usize = 400;

const TABLE: &str = "w-full table-fixed border-collapse text-left text-xs tabular-nums [&_td]:overflow-hidden [&_td]:px-2 [&_td]:text-ellipsis [&_td]:whitespace-nowrap [&_th]:sticky [&_th]:top-0 [&_th]:z-10 [&_th]:border-b [&_th]:bg-background [&_th]:px-2 [&_th]:py-1 [&_th]:align-bottom [&_th]:leading-tight [&_th]:font-medium";
const INSET: &str = "shadow-[inset_2px_0_0_var(--color-border)]";
const MUTED: &str = "text-muted-foreground";
const WARN: &str = "ml-1.5 font-normal text-amber-600 dark:text-amber-400";
const PILL: &str = "inline-flex h-[19px] items-center gap-1 rounded-[2px] border-[0.5px] bg-muted px-1.5 text-[10px]";
const FAILED_PILL: &str = "mr-1.5 inline-flex h-[19px] items-center rounded-[2px] bg-destructive px-1.5 text-[10px] font-semibold text-background";
const CLIP: &str = "inline-block max-w-[380px] truncate align-bottom";
const CHIP: &str = "mr-2 inline-flex h-[19px] items-center rounded-[2px] border-[0.5px] bg-muted px-1.5 text-[10px] aria-pressed:border-blue-600";
const SUB: &str = "px-2 pt-1 text-[11px] text-muted-foreground";
const ADDED: &str = "text-green-700 dark:text-green-400";
const REMOVED: &str = "text-red-700 dark:text-red-400";
const RUNNING: &str = "ml-1.5 font-normal text-blue-600";
const FAILED_MARK: &str = "ml-1.5 font-normal text-muted-foreground";
const NOTE: &str = "py-2 text-center text-xs text-muted-foreground";

fn tool_tone(name: &str) -> usize {
    let hash = name
        .chars()
        .fold(0u32, |hash, c| hash.wrapping_mul(31).wrapping_add(c as u32));
    hash as usize % TOOL_FILLS.len()
}

fn dash() -> Element {
    rsx! { span { title: t("stats.statisticsView.notRecorded"), "—" } }
}

fn ms_cell(value: Option<u64>) -> Element {
    match value {
        None => dash(),
        Some(_) => rsx! { {format_ms(value)} },
    }
}

fn tps_cell(value: Option<f64>) -> Element {
    match value {
        None => dash(),
        Some(tps) => rsx! { {tf("chat.sessionMetrics.speed", &[("tps", &number(tps, 1))])} },
    }
}

fn tokens_cell(value: Option<u64>) -> Element {
    match value {
        None => dash(),
        Some(tokens) => rsx! { {format_k_tokens(tokens)} },
    }
}

/// The widths of the time bar's parts, in px: its length on a square-root
/// scale against the longest at its level, split by share of the total.
pub fn bar_parts(timing: &Timing, longest: u64) -> Vec<f64> {
    let Some(total) = timing.total_ms else {
        return Vec::new();
    };
    let width = if longest > 0 {
        ((total as f64).sqrt() / (longest as f64).sqrt()).min(1.0) * BAR_WIDTH
    } else {
        0.0
    };
    [
        timing.first_token_ms,
        timing.generation_ms,
        timing.tool_ms,
        timing.other_ms,
    ]
    .iter()
    .map(|part| {
        if total == 0 {
            0.0
        } else {
            part.unwrap_or(0) as f64 / total as f64 * width
        }
    })
    .collect()
}

#[component]
fn TimeBar(timing: Timing, longest: u64, started_at: Option<u64>, gap_ms: Option<u64>) -> Element {
    if timing.total_ms.is_none() {
        return dash();
    }
    let mut title = Vec::new();
    if let Some(at) = started_at {
        title.push(tf("stats.timeBar.started", &[("time", &format_clock(at))]));
    }
    title.push(tf(
        "stats.timeBar.firstToken",
        &[("time", &format_ms(timing.first_token_ms))],
    ));
    title.push(tf(
        "stats.timeBar.generation",
        &[("time", &format_ms(timing.generation_ms))],
    ));
    title.push(tf(
        "stats.timeBar.toolCalls",
        &[("time", &format_ms(Some(timing.tool_ms.unwrap_or(0))))],
    ));
    title.push(tf(
        "stats.timeBar.other",
        &[("time", &format_ms(timing.other_ms))],
    ));
    title.push(tf(
        "stats.timeBar.total",
        &[("time", &format_ms(timing.total_ms))],
    ));
    if let Some(gap) = gap_ms.filter(|gap| *gap >= STEP_GAP_MIN_MS) {
        title.push(tf("stats.timeBar.gap", &[("time", &format_ms(Some(gap)))]));
    }
    let title = title.join(" · ");
    let mut x = 0.0;
    let rects: Vec<(f64, f64, &str)> = bar_parts(&timing, longest)
        .into_iter()
        .zip(BAR_FILLS)
        .map(|(width, fill)| {
            let at = x;
            x += width;
            (at, width, fill)
        })
        .collect();
    rsx! {
        span { class: "flex items-center gap-2", title: "{title}",
            svg {
                xmlns: "http://www.w3.org/2000/svg",
                "aria-hidden": "true",
                width: "64",
                height: "8",
                view_box: "0 0 64 8",
                class: "shrink-0 overflow-hidden rounded-sm",
                for (i , (at , width , fill)) in rects.into_iter().enumerate() {
                    rect { key: "{i}", x: "{at}", y: "0", width: "{width}", height: "8", class: fill }
                }
            }
            span { class: "tabular-nums", {format_ms(timing.total_ms)} }
        }
    }
}

fn cache_cell(usage: Option<Usage>) -> Element {
    let Some((usage, hit)) = usage.and_then(|u| cache_hit(&u).map(|hit| (u, hit))) else {
        return dash();
    };
    let title = tf(
        "stats.statisticsView.cacheReadInputCacheWrite",
        &[
            ("value", &count(usage.cache_read)),
            ("value2", &count(usage.input)),
            ("value3", &count(usage.cache_write)),
        ],
    );
    rsx! { span { title: "{title}", {percent(hit)} } }
}

/// A row's state beside its label, and a cache miss when less than half
/// the prompt came from cache.
fn markers(state: Option<TurnState>, usage: Option<&Usage>) -> Element {
    let miss = cache_miss(usage);
    rsx! {
        match state {
            Some(TurnState::Running) => rsx! { span { class: RUNNING, {t("stats.statisticsView.running")} } },
            Some(TurnState::Interrupted) => rsx! { span { class: WARN, {t("stats.statisticsView.interrupted")} } },
            Some(TurnState::Failed) => rsx! {
                span { class: FAILED_MARK, title: t("stats.statisticsView.theTurnClosedWithoutA"), {t("stats.statisticsView.failed")} }
            },
            _ => rsx! {},
        }
        if miss {
            span { class: WARN, title: t("stats.statisticsView.thePromptBarelyHitThe"), {t("stats.statisticsView.cacheMiss")} }
        }
    }
}

fn failed_pill(failed: usize) -> Element {
    let n = failed.to_string();
    rsx! {
        span { class: FAILED_PILL, title: tf("stats.statisticsView.failedCallsHint", &[("count", &n)]),
            {tf("stats.statisticsView.failed2", &[("count", &n)])}
        }
    }
}

/// What a group of calls produced: lines read, lines changed or characters.
fn output_stat(name: &str, calls: &[&ToolStat]) -> Element {
    match name {
        "read" => {
            let lines: usize = calls.iter().map(|c| c.lines).sum();
            if lines == 0 {
                return rsx! {};
            }
            rsx! { span { " " {tf("stats.statisticsView.lines", &[("value", &count(lines as u64))])} } }
        }
        "edit" | "write" => {
            let added: u64 = calls.iter().filter_map(|c| c.added).sum();
            let removed: u64 = calls.iter().filter_map(|c| c.removed).sum();
            if added == 0 && removed == 0 {
                return rsx! {};
            }
            let (plus, minus) = if added > 0 && removed > 0 {
                ("stats.statisticsView.added", "stats.statisticsView.removed")
            } else {
                (
                    "stats.statisticsView.addedLines",
                    "stats.statisticsView.removedLines",
                )
            };
            rsx! {
                span {
                    " "
                    if added > 0 {
                        span { class: ADDED, {tf(plus, &[("count", &count(added))])} }
                    }
                    if added > 0 && removed > 0 {
                        " "
                    }
                    if removed > 0 {
                        span { class: REMOVED, {tf(minus, &[("count", &count(removed))])} }
                    }
                }
            }
        }
        _ => {
            let chars: usize = calls.iter().map(|c| c.chars).sum();
            if chars == 0 {
                return rsx! {};
            }
            rsx! { span { " " {format_chars(chars)} } }
        }
    }
}

/// "answer", "no answer" or "generating", with the answer's first line.
fn answer_cell(answer: Option<&str>, going: bool) -> Element {
    let preview = answer_preview(answer);
    let word = if going {
        t("stats.statisticsView.generating")
    } else if answer.is_some() {
        t("stats.statisticsView.answerShort")
    } else {
        t("stats.statisticsView.noAnswer")
    };
    let title = answer.unwrap_or_default().to_owned();
    rsx! {
        span { class: CLIP, title: "{title}",
            "{word}"
            if let Some(line) = preview {
                span { class: MUTED, " · {line}" }
            }
        }
    }
}

/// A step's Execution cell: up to three call groups by tool and target,
/// or the answer's first line when it called none.
fn step_execution(step: &StepStat) -> Element {
    if step.tools.is_empty() {
        return answer_cell(step.answer.as_deref(), step.ended_at.is_none());
    }
    let failed = step.tools.iter().filter(|t| t.is_error).count();
    let groups = call_groups(&step.tools);
    let shown = &groups[..groups.len().min(3)];
    let hidden = step.tools.len() - shown.iter().map(|g| g.2.len()).sum::<usize>();
    rsx! {
        span { class: CLIP,
            if failed > 0 {
                {failed_pill(failed)}
            }
            for (i , (name , hint , calls)) in shown.iter().enumerate() {
                span { key: "{i}",
                    if i > 0 {
                        span { class: "mx-1 text-muted-foreground/60", "·" }
                    }
                    span { class: TOOL_TEXT[tool_tone(name)], "{name}" }
                    if calls.len() > 1 {
                        span { class: "{PILL} mx-[3px] px-[5px]", "×{calls.len()}" }
                    }
                    if let Some(hint) = hint {
                        span { class: MUTED, " {hint}" }
                    }
                    {output_stat(name, calls)}
                }
            }
            if hidden > 0 {
                span { class: MUTED,
                    " "
                    {tf("stats.statisticsView.moreCalls", &[("hidden", &hidden.to_string())])}
                }
            }
        }
    }
}

/// A turn's tool tally: up to three pills by call count, the output they
/// produced, and an SVG bar of the tool mix.
fn tally(turn: &TurnStat) -> Element {
    let tools: Vec<&ToolStat> = turn.steps.iter().flat_map(|s| s.tools.iter()).collect();
    if tools.is_empty() {
        let answer = turn.steps.iter().rev().find_map(|s| s.answer.as_deref());
        return answer_cell(answer, turn.state == TurnState::Running);
    }
    let mut counts: Vec<(String, usize)> = Vec::new();
    for tool in &tools {
        match counts.iter_mut().find(|(name, _)| *name == tool.name) {
            Some((_, n)) => *n += 1,
            None => counts.push((tool.name.clone(), 1)),
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    let chars: usize = tools.iter().map(|t| t.chars).sum();
    let failed = tools.iter().filter(|t| t.is_error).count();
    let summary = counts
        .iter()
        .map(|(name, n)| format!("{name} ×{n}"))
        .collect::<Vec<_>>()
        .join(" · ");
    let title = tf(
        "stats.statisticsView.calls",
        &[("count", &tools.len().to_string()), ("value", &summary)],
    );
    let total = tools.len() as f64;
    let mut x = 0.0;
    let mix: Vec<(f64, f64, &str)> = counts
        .iter()
        .map(|(name, n)| {
            let width = *n as f64 / total * 100.0;
            let at = x;
            x += width;
            (at, width, TOOL_FILLS[tool_tone(name)])
        })
        .collect();
    let more = counts.len().saturating_sub(3);
    rsx! {
        span { class: "block max-w-[380px]", title: "{title}",
            span { class: "flex flex-wrap items-center gap-1.5",
                if failed > 0 {
                    {failed_pill(failed)}
                }
                for (name , n) in counts.iter().take(3) {
                    span { key: "{name}", class: PILL,
                        svg { "aria-hidden": "true", width: "6", height: "6", view_box: "0 0 6 6",
                            circle { cx: "3", cy: "3", r: "3", class: TOOL_FILLS[tool_tone(name)] }
                        }
                        "{name} ×{n}"
                    }
                }
                if more > 0 {
                    span { class: "{PILL} text-muted-foreground",
                        {tf("stats.statisticsView.more", &[("value", &more.to_string())])}
                    }
                }
                if chars > 0 {
                    span {
                        class: "{PILL} text-muted-foreground",
                        title: tf("stats.statisticsView.charactersOfToolOutputIn", &[("value", &count(chars as u64))]),
                        "→ {format_chars(chars)}"
                    }
                }
            }
            svg {
                "aria-hidden": "true",
                class: "mt-[5px] block h-1 w-full overflow-hidden rounded-sm",
                view_box: "0 0 100 4",
                preserve_aspect_ratio: "none",
                for (i , (at , width , fill)) in mix.into_iter().enumerate() {
                    rect { key: "{i}", x: "{at}", y: "0", width: "{width}", height: "4", class: fill }
                }
            }
        }
    }
}

#[component]
fn CodeBlock(lines: Vec<CodeLine>, wrap: bool) -> Element {
    let shown = lines.len().min(CODE_LINE_LIMIT);
    let class = if wrap {
        "m-0 max-h-80 overflow-auto px-2 py-1.5 font-mono text-[11px] leading-4 whitespace-pre-wrap break-words"
    } else {
        "m-0 max-h-80 overflow-auto px-2 py-1.5 font-mono text-[11px] leading-4 whitespace-pre"
    };
    rsx! {
        pre { class,
            for (i , line) in lines.iter().take(shown).enumerate() {
                span {
                    key: "{i}",
                    class: match line.sign {
                        '+' => "block bg-green-500/10 text-green-800 dark:text-green-300",
                        '−' => "block bg-red-500/10 text-red-800 dark:text-red-300",
                        _ => "block",
                    },
                    if line.sign == ' ' {
                        "{line.text}"
                    } else {
                        "{line.sign} {line.text}"
                    }
                }
            }
            if shown < lines.len() {
                span { class: "block py-1.5 text-muted-foreground",
                    {tf("stats.statisticsView.showingTheFirstOfLines", &[("value", &count(shown as u64)), ("value2", &count(lines.len() as u64))])}
                }
            }
        }
    }
}

/// One call's body: its raw arguments, its diff, its file or its result.
fn call_body(tool: &ToolStat, wrap: bool, raw: bool) -> Element {
    if raw {
        let pretty = serde_json::to_string_pretty(&tool.args).unwrap_or_default();
        return rsx! {
            div { class: SUB, {t("stats.statisticsView.rawArguments")} }
            CodeBlock { lines: plain_lines(&pretty), wrap: true }
        };
    }
    if matches!(tool.name.as_str(), "edit" | "write")
        && let Some(diff) = &tool.diff
    {
        let lines = diff_lines(diff);
        if !lines.is_empty() {
            return rsx! {
                div { class: SUB, {t("stats.statisticsView.change")} }
                CodeBlock { lines, wrap }
            };
        }
    }
    if tool.name == "read"
        && let Some((path, lines)) = tool.output.as_deref().and_then(file_of)
    {
        let file = path.unwrap_or_else(|| t("stats.statisticsView.file"));
        let n = count(lines.len() as u64);
        return rsx! {
            div { class: SUB, {tf("stats.statisticsView.fileLines", &[("file", &file), ("count", &n)])} }
            CodeBlock { lines, wrap }
        };
    }
    match tool.output.as_deref().filter(|o| !o.is_empty()) {
        None => rsx! {
            span { class: "block px-2 py-1.5 text-[11px] text-muted-foreground", {t("stats.statisticsView.thisCallLeftNoText")} }
        },
        Some(output) => rsx! {
            if tool.truncated {
                div { class: SUB,
                    {tf("stats.statisticsView.tooLongOnlyTheFirst", &[("value", &count(output.chars().count() as u64))])}
                }
            }
            CodeBlock { lines: plain_lines(output), wrap }
        },
    }
}

#[component]
fn CallBlock(tool: ToolStat, wrap: bool) -> Element {
    let mut raw = use_signal(|| false);
    let copy_text = if raw() {
        serde_json::to_string_pretty(&tool.args).unwrap_or_default()
    } else {
        tool.output.clone().unwrap_or_default()
    };
    let mut meta = vec![
        tf(
            "stats.statisticsView.charsCount",
            &[("count", &count(tool.chars as u64))],
        ),
        tf(
            "stats.statisticsView.linesCount",
            &[("count", &count(tool.lines as u64))],
        ),
    ];
    if tool.ms.is_some() {
        meta.push(format_ms(tool.ms));
    }
    let meta = meta.join(" · ");
    rsx! {
        div { class: "overflow-hidden rounded-lg border bg-muted/40 text-xs",
            div { class: "flex items-center gap-1 border-b px-2 py-1.5",
                span { class: TOOL_TEXT[tool_tone(&tool.name)], "{tool.name}" }
                if let Some(hint) = &tool.hint {
                    span { class: "truncate", "{hint}" }
                }
                span { class: "shrink-0 text-muted-foreground tabular-nums", "· {meta}" }
                if tool.is_error {
                    {failed_pill(1)}
                }
                button {
                    r#type: "button",
                    class: "{CHIP} ml-1 shrink-0",
                    title: t("stats.statisticsView.showTheRawJsonArguments"),
                    "aria-pressed": "{raw}",
                    onclick: move |_| raw.toggle(),
                    "{{}}"
                }
                span { class: "ml-auto shrink-0",
                    CopyButton { text: copy_text, label: t("stats.statisticsView.copyThisText") }
                }
            }
            {call_body(&tool, wrap, raw())}
        }
    }
}

#[component]
fn StepDetails(step: StepStat) -> Element {
    let mut wrap = use_signal(|| false);
    let total: usize = step.tools.iter().map(|t| t.chars).sum();
    let answer: Option<String> = step
        .answer
        .as_ref()
        .map(|a| a.chars().take(TEXT_LIMIT).collect());
    let long = step
        .answer
        .as_ref()
        .is_some_and(|a| a.chars().count() > TEXT_LIMIT);
    let listed = step.tools.len().min(CALL_LIMIT);
    rsx! {
        section {
            "aria-label": tf("stats.statisticsView.stepDetails", &[("step", &step.step.to_string())]),
            class: "flex flex-col gap-3 py-2 pl-6",
            if let Some(answer) = answer {
                div { class: "flex flex-col gap-1",
                    p { class: "text-xs font-medium",
                        {t("stats.statisticsView.answer")}
                        " "
                        span { class: "font-normal text-muted-foreground",
                            {tf("stats.statisticsView.chars", &[("value", &count(answer.chars().count() as u64))])}
                        }
                    }
                    Markdown { text: answer.clone(), class: "text-xs leading-5" }
                    if long {
                        p { class: "text-[11px] text-muted-foreground", {t("stats.statisticsView.answerIsLongOnlyThe")} }
                    }
                }
            }
            if !step.tools.is_empty() {
                div { class: "flex flex-col gap-2",
                    div { class: "flex items-center justify-between",
                        p { class: "text-xs font-medium",
                            {tf("stats.statisticsView.toolCallsCount", &[("count", &step.tools.len().to_string())])}
                            if total > 0 {
                                span { class: "font-normal text-muted-foreground",
                                    " "
                                    {tf("stats.statisticsView.chars", &[("value", &count(total as u64))])}
                                }
                            }
                        }
                        button {
                            r#type: "button",
                            class: CHIP,
                            title: t("stats.statisticsView.wrapLongLinesInsteadOf"),
                            "aria-pressed": "{wrap}",
                            onclick: move |_| wrap.toggle(),
                            {t("stats.statisticsView.wrap")}
                        }
                    }
                    for tool in step.tools.iter().take(listed) {
                        CallBlock { key: "{tool.call_id}", tool: tool.clone(), wrap: wrap() }
                    }
                    if step.tools.len() > listed {
                        p { class: "text-[11px] text-muted-foreground",
                            {tf("stats.statisticsView.moreCallsAreNotListed", &[("value", &(step.tools.len() - listed).to_string()), ("CALL_LIMIT", &CALL_LIMIT.to_string())])}
                        }
                    }
                }
            }
        }
    }
}

fn event_row(event: &EventStat) -> Element {
    rsx! {
        tr {
            class: "text-xs text-muted-foreground",
            title: t("stats.statisticsView.nonStepEventRowsRequest"),
            td { class: "py-1 pl-[22px]! {INSET}",
                "{event.label}"
                if let Some(at) = event.at {
                    span { class: "block", {format_clock(at)} }
                }
            }
            td { "{event.subject}" }
            td { "{event.detail}" }
            for i in 0..8 {
                td { key: "{i}", {dash()} }
            }
        }
    }
}

/// What the table's switches show.
#[derive(Clone, Copy, PartialEq)]
struct Switches {
    basis: Basis,
    events: bool,
    delta: bool,
}

#[component]
fn StepRows(
    step: StepStat,
    timing: Timing,
    context: Option<u64>,
    delta: Option<i64>,
    longest: u64,
    gap_ms: Option<u64>,
    open: bool,
    ontoggle: EventHandler<()>,
) -> Element {
    let place = if open {
        t("stats.statisticsView.hide")
    } else {
        t("stats.statisticsView.details")
    };
    rsx! {
        tr {
            class: "cursor-pointer align-top text-xs hover:bg-muted/40",
            "aria-expanded": "{open}",
            tabindex: 0,
            onclick: move |_| ontoggle.call(()),
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Enter || e.key() == Key::Character(" ".into()) {
                    e.prevent_default();
                    ontoggle.call(());
                }
            },
            td {
                class: "h-[30px] pl-[22px]! text-muted-foreground {INSET}",
                title: t("stats.statisticsView.clickThisRowToExpand"),
                {tf("stats.statisticsView.stepNumber", &[("step", &step.step.to_string())])}
                " "
                span { class: MUTED, "{place}" }
                {markers(None, step.usage.as_ref())}
            }
            td { class: "tabular-nums text-muted-foreground",
                match step.started_at {
                    None => dash(),
                    Some(at) => rsx! { {format_clock_ms(at, true)} },
                }
            }
            td { {step_execution(&step)} }
            td { class: "tabular-nums",
                match context {
                    None => dash(),
                    Some(tokens) => rsx! {
                        {format_k_tokens(tokens)}
                        if let Some(delta) = delta {
                            span { class: MUTED,
                                if delta >= 0 { "+" } else { "−" }
                                {format_k_tokens(delta.unsigned_abs())}
                            }
                        }
                    },
                }
            }
            td { {tokens_cell(step.usage.map(|u| u.output))} }
            td { {cache_cell(step.usage)} }
            td { {ms_cell(timing.first_token_ms)} }
            td { {ms_cell(timing.model_ms)} }
            td { {tps_cell(timing.tps)} }
            td { {ms_cell(timing.tool_ms)} }
            td {
                TimeBar { timing, longest, started_at: step.started_at, gap_ms }
            }
        }
        if open {
            tr {
                td {
                    colspan: "{COLUMNS.len()}",
                    class: "pt-1.5 pr-2 pb-3 pl-[22px]! whitespace-normal! {INSET}",
                    StepDetails { step: step.clone() }
                }
            }
        }
    }
}

#[component]
fn TurnRows(
    turn: TurnStat,
    longest_turn: u64,
    folded: bool,
    ontoggle: EventHandler<()>,
    open_steps: HashSet<(u32, u32)>,
    ontogglestep: EventHandler<(u32, u32)>,
    switches: Switches,
) -> Element {
    let totals = turn_totals(&turn, switches.basis);
    let timings: Vec<Timing> = turn.steps.iter().map(step_timing).collect();
    let longest_step = timings.iter().filter_map(|t| t.total_ms).max().unwrap_or(0);
    let mut rows: Vec<Element> = Vec::new();
    if !folded {
        let mut previous_context: Option<u64> = None;
        let mut previous_end: Option<u64> = None;
        for row in &turn.rows {
            match row {
                TurnRow::Event(event) => {
                    if switches.events {
                        rows.push(event_row(event));
                    }
                }
                TurnRow::Step(index) => {
                    let step = &turn.steps[*index];
                    let context = step.usage.as_ref().map(context_tokens);
                    let delta = match (switches.delta, context, previous_context) {
                        (true, Some(now), Some(before)) => Some(now as i64 - before as i64),
                        _ => None,
                    };
                    if context.is_some() {
                        previous_context = context;
                    }
                    let gap_ms = match (previous_end, step.started_at) {
                        (Some(end), Some(start)) if start > end => Some(start - end),
                        _ => None,
                    };
                    if step.ended_at.is_some() {
                        previous_end = step.ended_at;
                    }
                    let key = (turn.turn, step.step);
                    rows.push(rsx! {
                        StepRows {
                            key: "{turn.turn}-{step.step}",
                            step: step.clone(),
                            timing: timings[*index],
                            context,
                            delta,
                            longest: longest_step,
                            gap_ms,
                            open: open_steps.contains(&key),
                            ontoggle: move |_| ontogglestep.call(key),
                        }
                    });
                }
            }
        }
    }
    rsx! {
        tr {
            class: "cursor-pointer border-t align-top hover:bg-muted/40",
            "aria-expanded": "{!folded}",
            tabindex: 0,
            onclick: move |_| ontoggle.call(()),
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Enter || e.key() == Key::Character(" ".into()) {
                    e.prevent_default();
                    ontoggle.call(());
                }
            },
            td { class: "py-1.5 font-semibold whitespace-normal!",
                {tf("stats.statisticsView.turnNumber", &[("turn", &turn.turn.to_string())])}
                if let Some(at) = turn.started_at {
                    span {
                        class: "font-normal text-muted-foreground",
                        title: tf("stats.statisticsView.thisTurnStartedAt", &[("value", &format_clock_ms(at, true))]),
                        " · {format_clock_ms(at, false)}"
                    }
                }
                {markers(Some(turn.state), totals.usage.as_ref())}
            }
            td { class: "py-1.5", title: turn.trigger.clone().unwrap_or_default(),
                match &turn.trigger {
                    None => dash(),
                    Some(trigger) => rsx! { "{trigger}" },
                }
            }
            td { class: "py-2", {tally(&turn)} }
            td { {tokens_cell(totals.context)} }
            td { {tokens_cell(totals.output)} }
            td { {cache_cell(totals.usage)} }
            td { {ms_cell(totals.timing.first_token_ms)} }
            td { {ms_cell(totals.timing.model_ms)} }
            td { {tps_cell(totals.timing.tps)} }
            td { {ms_cell(totals.timing.tool_ms)} }
            td {
                TimeBar { timing: totals.timing, longest: longest_turn, started_at: turn.started_at, gap_ms: None }
            }
        }
        {rows.iter().cloned()}
    }
}

/// The whole session's figures from its full log. No whole-session wall
/// time exists, so its total time is model time plus tool time.
fn total_row(stats: &SessionStats) -> Element {
    let total = stats.model_ms + stats.tool_ms;
    let first = (stats.ttft_steps > 0).then_some(stats.ttft_ms);
    let timing = Timing {
        first_token_ms: first,
        generation_ms: Some(stats.decode_ms),
        model_ms: Some(stats.model_ms),
        tool_ms: Some(stats.tool_ms),
        total_ms: Some(total),
        other_ms: Some(0),
        tps: (stats.decode_ms > 0)
            .then(|| stats.decode_tokens as f64 / (stats.decode_ms as f64 / 1000.0)),
    };
    rsx! {
        tr { class: "border-t text-xs font-medium", title: t("stats.statisticsView.totalsForTheCompleteSession"),
            td { colspan: "2", class: "py-2",
                {t("stats.statisticsView.wholeSessionTotal")}
                span { class: "font-normal text-muted-foreground",
                    " "
                    {tf("stats.statisticsView.turnsSteps", &[("turns", &stats.turns.to_string()), ("steps", &stats.steps.to_string())])}
                }
            }
            td {}
            td { {format_k_tokens(context_tokens(&stats.usage))} }
            td { {format_k_tokens(stats.usage.output)} }
            td { {cache_cell(Some(stats.usage))} }
            td { {ms_cell(first)} }
            td { {format_ms(Some(stats.model_ms))} }
            td { {tps_cell(timing.tps)} }
            td { {format_ms(Some(stats.tool_ms))} }
            td { TimeBar { timing, longest: total, started_at: None, gap_ms: None } }
        }
    }
}

/// Whether an event settles figures the host's totals count.
fn settles(event: &SessionEvent) -> bool {
    matches!(
        event,
        SessionEvent::StepEnded { .. }
            | SessionEvent::TurnEnded { .. }
            | SessionEvent::Done { .. }
            | SessionEvent::Interrupted { .. }
    )
}

#[component]
pub fn StatisticsView(session_id: ReadSignal<String>) -> Element {
    let host = use_host();
    let (events, loaded) = use_session_log(session_id);
    let turns = use_memo(move || build(&events.read()));
    let settled = use_memo(move || events.read().iter().filter(|e| settles(&e.event)).count());
    let mut stats = use_signal(|| None::<SessionStats>);
    let _stats = use_resource(move || {
        let _ = settled();
        let host = host.clone();
        let path = format!("/api/sessions/{}/stats", encode(&session_id()));
        async move {
            // Keep the last reading when a reload fails.
            if let Ok(found) = host.get::<SessionStats>(&path).await {
                stats.set(Some(found));
            }
        }
    });
    let mut folded = use_signal(HashSet::<u32>::new);
    let mut open_steps = use_signal(HashSet::<(u32, u32)>::new);
    let mut basis = use_signal(|| Basis::Latest);
    let mut show_total = use_signal(|| false);
    let mut show_events = use_signal(|| false);
    let mut show_delta = use_signal(|| false);

    let all = turns.read().clone();
    let switches = Switches {
        basis: basis(),
        events: show_events(),
        delta: show_delta(),
    };
    let longest_turn = all
        .iter()
        .filter_map(|turn| turn_totals(turn, switches.basis).timing.total_ms)
        .max()
        .unwrap_or(0);
    let steps: usize = all.iter().map(|turn| turn.steps.len()).sum();
    let any_folded = !folded.read().is_empty();
    let numbers: Vec<u32> = all.iter().map(|turn| turn.turn).collect();
    let open_now = open_steps();
    let folded_now = folded();
    let basis_class = |on: bool| {
        if on {
            "inline-flex h-7 items-center border bg-accent px-2.5 text-xs font-medium first:rounded-l-md last:rounded-r-md"
        } else {
            "inline-flex h-7 items-center border px-2.5 text-xs text-muted-foreground first:rounded-l-md last:rounded-r-md hover:bg-accent/60"
        }
    };

    rsx! {
        section {
            "aria-label": t("stats.statisticsView.statistics"),
            class: "flex min-h-0 w-full min-w-0 flex-1 flex-col gap-3 px-3 pb-3",
            div { class: "min-h-0 flex-1 overflow-auto",
                if loaded() {
                    p { class: NOTE, {t("stats.statisticsView.beginningOfHistoryReached")} }
                }
                if all.is_empty() {
                    p { class: "py-8 text-center text-sm text-muted-foreground",
                        {t("stats.statisticsView.noTurnsYetStatisticsAppear")}
                    }
                } else {
                    table { "aria-label": t("stats.statisticsView.statistics"), class: TABLE,
                        colgroup {
                            for (label , _ , width) in COLUMNS {
                                col { key: "{label}", style: "width: {width}" }
                            }
                        }
                        thead { class: MUTED,
                            tr {
                                for (label , hint , _) in COLUMNS {
                                    th { key: "{label}", title: t(hint), {t(label)} }
                                }
                            }
                        }
                        tbody {
                            for turn in all.iter() {
                                TurnRows {
                                    key: "{turn.turn}",
                                    turn: turn.clone(),
                                    longest_turn,
                                    folded: folded_now.contains(&turn.turn),
                                    ontoggle: {
                                        let number = turn.turn;
                                        move |_| {
                                            let mut set = folded.write();
                                            if !set.remove(&number) {
                                                set.insert(number);
                                            }
                                        }
                                    },
                                    open_steps: open_now.clone(),
                                    ontogglestep: move |key: (u32, u32)| {
                                        let mut set = open_steps.write();
                                        if !set.remove(&key) {
                                            set.insert(key);
                                        }
                                    },
                                    switches,
                                }
                            }
                        }
                        if show_total() {
                            if let Some(found) = stats() {
                                tfoot { {total_row(&found)} }
                            }
                        }
                    }
                }
            }
            div { class: "flex flex-wrap items-center gap-x-5 gap-y-2 border-t pt-3 text-xs",
                span { class: MUTED,
                    {tf("stats.statisticsView.turnsSteps2", &[("count", &all.len().to_string()), ("steps", &steps.to_string())])}
                }
                span { class: "flex items-center gap-2",
                    {t("stats.statisticsView.showTotalRow")}
                    Toggle { checked: show_total(), label: t("stats.statisticsView.showTotalRow"), onchange: move |on| show_total.set(on) }
                }
                span { class: "flex items-center gap-2",
                    {t("stats.statisticsView.showEventRows")}
                    Toggle { checked: show_events(), label: t("stats.statisticsView.showEventRows"), onchange: move |on| show_events.set(on) }
                }
                span { class: "flex items-center gap-2",
                    {t("stats.statisticsView.showContextDelta")}
                    Toggle { checked: show_delta(), label: t("stats.statisticsView.showContextDelta"), onchange: move |on| show_delta.set(on) }
                }
                span { class: "flex items-center gap-2",
                    span { class: MUTED, {t("stats.statisticsView.contextBasis")} }
                    span { class: "inline-flex", role: "group",
                        button {
                            r#type: "button",
                            class: basis_class(basis() == Basis::Latest),
                            "aria-pressed": "{basis() == Basis::Latest}",
                            onclick: move |_| basis.set(Basis::Latest),
                            {t("stats.statisticsView.latest")}
                        }
                        button {
                            r#type: "button",
                            class: basis_class(basis() == Basis::Cumulative),
                            "aria-pressed": "{basis() == Basis::Cumulative}",
                            onclick: move |_| basis.set(Basis::Cumulative),
                            {t("stats.statisticsView.cumulative")}
                        }
                    }
                }
                button {
                    r#type: "button",
                    class: "{GHOST} ml-auto",
                    onclick: move |_| {
                        if any_folded {
                            folded.set(HashSet::new());
                        } else {
                            folded.set(numbers.iter().copied().collect());
                        }
                    },
                    if any_folded {
                        {t("stats.statisticsView.expandAll")}
                    } else {
                        {t("stats.statisticsView.collapseAll")}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_bar_scales_by_square_root_and_splits_by_share() {
        let timing = Timing {
            first_token_ms: Some(100),
            generation_ms: Some(300),
            tool_ms: Some(400),
            other_ms: Some(200),
            total_ms: Some(1000),
            ..Timing::default()
        };
        let parts = bar_parts(&timing, 4000);
        let whole: f64 = parts.iter().sum();
        assert!((whole - 32.0).abs() < 1e-9);
        assert!((parts[2] - 12.8).abs() < 1e-9);
        assert!(bar_parts(&Timing::default(), 10).is_empty());
        let full: f64 = bar_parts(&timing, 1000).iter().sum();
        assert!((full - BAR_WIDTH).abs() < 1e-9);
    }

    #[test]
    fn tools_keep_one_colour() {
        assert_eq!(tool_tone("read"), tool_tone("read"));
        assert!(tool_tone("bash") < TOOL_FILLS.len());
    }
}
