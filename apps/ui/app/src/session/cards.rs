//! What an opened tool row shows (Issue #625): the approval card while one
//! waits, the question card, or the call's own card (terminal, file, diff,
//! plan, screenshot or text). Answers go to the host; the cards change
//! when the host reports them.

use std::collections::{BTreeMap, BTreeSet};

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    ApprovalDecision, ApprovalKind, OutputStream, Question, QuestionAnswer, SkillSource, TodoItem,
    TodoStatus,
};
use serde_json::Value;
use transport::Host;
use tw_merge::tw_merge;

use super::chat::{row_detail, tool_display_name};
use super::live::LiveSession;
use super::state::{
    Approval, HelperRun, QuestionCard, QuestionStatus, SessionState, ToolItem, ToolStatus,
};
use crate::i18n::{t, tf};
use crate::views::CopyButton;
use crate::views::diff::DiffView;
use crate::views::modal::Modal;

/// The rounded grey box tool cards share.
pub const CARD: &str =
    "overflow-hidden rounded-2xl border border-black/5 bg-muted/50 dark:border-white/5";

/// What a tool does, by its name. Sessions logged before the tools were
/// renamed map to the same kinds, so old sessions keep their cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Read,
    Write,
    Edit,
    List,
    Search,
    Fetch,
    Bash,
    Plan,
    Question,
    Skill,
    Other,
}

impl ToolKind {
    pub fn of(name: &str) -> Self {
        match name {
            "read" | "read_file" => Self::Read,
            "write" => Self::Write,
            "edit" | "edit_file" => Self::Edit,
            "list_directory" => Self::List,
            "glob" | "grep" => Self::Search,
            "web_fetch" | "browser_open" | "browser_state" | "browser_close"
            | "browser_screenshot" => Self::Fetch,
            "bash" | "run_shell" => Self::Bash,
            "todo_write" => Self::Plan,
            "ask_user_question" => Self::Question,
            "skill_load" => Self::Skill,
            _ => Self::Other,
        }
    }
}

/// A string field of a JSON object, when it is a non-empty string.
pub fn field<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a str> {
    value?.get(key)?.as_str().filter(|text| !text.is_empty())
}

/// The last part of a path.
pub fn base_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rsplit('/').next() {
        Some(name) if !name.is_empty() => name,
        _ => path,
    }
}

/// The body of an opened tool row. Reads the tool from `state` so a
/// streaming call redraws in place.
#[component]
pub fn ToolBody(index: usize, state: Signal<SessionState>) -> Element {
    let read = state.read();
    let Some(super::state::Item {
        body: super::state::Body::Tool(tool),
        ..
    }) = read.items.get(index)
    else {
        return rsx! {};
    };
    let tool: ToolItem = (**tool).clone();
    drop(read);
    // A share link's viewer only watches.
    let live = try_consume_context::<LiveSession>().filter(|live| !live.shared);
    let host = try_consume_context::<Host>();
    let answerable = live.zip(host);
    let waiting = tool
        .approval
        .as_ref()
        .is_some_and(|approval| approval.decision.is_none());
    let call_id = tool.call_id.clone();
    rsx! {
        div { class: "flex flex-col gap-1",
            if let Some(card) = tool.question.clone() {
                QuestionPanel {
                    card,
                    onsubmit: answerable.clone().map(|(live, host)| {
                        let call_id = call_id.clone();
                        EventHandler::new(move |answers: Vec<QuestionAnswer>| {
                            live.answer_question(&host, call_id.clone(), answers)
                        })
                    }),
                }
            } else {
                if let Some(approval) = tool.approval.clone() {
                    ApprovalPanel {
                        approval,
                        onanswer: answerable.clone().map(|(live, host)| {
                            let call_id = call_id.clone();
                            EventHandler::new(move |(decision, folder): (ApprovalDecision, Option<SkillSource>)| {
                                live.answer_approval(&host, call_id.clone(), decision, folder)
                            })
                        }),
                    }
                }
                if let Some(helper) = tool.helper.clone() {
                    HelperCalls { helper }
                }
                if !waiting {
                    ToolCard { tool: tool.clone() }
                }
            }
        }
    }
}

#[component]
fn ToolCard(tool: ToolItem) -> Element {
    let kind = ToolKind::of(&tool.name);
    if kind == ToolKind::Bash {
        return rsx! { BashCard { tool } };
    }
    let Some(output) = tool
        .output
        .clone()
        .filter(|_| tool.status != ToolStatus::Running)
    else {
        return rsx! {
            p { role: "status", class: "text-xs text-muted-foreground", {t("chat.toolBody.running")} }
        };
    };
    if tool.status == ToolStatus::Error {
        return rsx! {
            p { "data-testid": "tool-output", class: "text-xs whitespace-pre-wrap text-destructive",
                "{output}"
            }
        };
    }
    match kind {
        ToolKind::Read => return rsx! { ReadCard { tool } },
        ToolKind::Edit | ToolKind::Write => return rsx! { EditCard { tool } },
        ToolKind::Plan => {
            if let Some(todos) = tool.todos.clone() {
                return rsx! { TodoList { todos } };
            }
        }
        _ => {}
    }
    if let Some(src) = screenshot_src(tool.meta.as_ref()) {
        return rsx! { ScreenshotCard { src } };
    }
    rsx! {
        pre {
            "data-testid": "tool-output",
            class: "{CARD} max-h-56 overflow-auto px-4 py-3 font-mono text-[11px] leading-4 whitespace-pre-wrap",
            "{output}"
        }
    }
}

/// The approval card: the exact command or diff, and the answer buttons.
/// A drafted skill offers one save button per folder it may go to and no
/// "Always allow"; a tab in the user's own browser has no "Always allow"
/// either, since it is asked about each time.
#[component]
pub fn ApprovalPanel(
    approval: Approval,
    onanswer: Option<EventHandler<(ApprovalDecision, Option<SkillSource>)>>,
) -> Element {
    if let Some(decision) = approval.decision {
        let (key, class) = match decision {
            ApprovalDecision::Approve => ("chat.approvalPanel.approved", "text-muted-foreground"),
            ApprovalDecision::Deny => ("chat.approvalPanel.denied", "text-destructive"),
            ApprovalDecision::AlwaysAllow => {
                ("chat.approvalPanel.alwaysAllowed", "text-muted-foreground")
            }
        };
        return rsx! {
            p { class: "mb-1.5 text-xs font-medium {class}", {t(key)} }
        };
    }
    let title = if approval.skill_update {
        tf(
            "chat.approvalPanel.updateSkillName",
            &[("name", approval.path.as_deref().unwrap_or_default())],
        )
    } else {
        t(match approval.kind {
            ApprovalKind::Command => "chat.approvalPanel.runThisCommand",
            ApprovalKind::Edit => "chat.approvalPanel.applyThisEdit",
            ApprovalKind::Skill => "chat.approvalPanel.saveThisSkill",
            ApprovalKind::BrowserTab => "chat.approvalPanel.openATabInYourBrowser",
        })
    };
    let browser = approval.kind == ApprovalKind::BrowserTab;
    let skill = approval.kind == ApprovalKind::Skill;
    let deny_label = if approval.skill_update {
        t("chat.approvalPanel.donTUpdate")
    } else if skill {
        t("chat.approvalPanel.donTSave")
    } else {
        t("chat.approvalPanel.deny")
    };
    rsx! {
        section {
            role: "region",
            aria_label: t("chat.approvalPanel.approvalNeeded"),
            class: "mb-1.5 flex flex-col gap-4 overflow-hidden rounded-sm border border-[#e5ad1c] bg-card",
            header { class: "bg-[#e5ad1c] px-4 py-2 text-xs font-medium text-black", "{title}" }
            div { class: "flex flex-col gap-2 px-4",
                if let Some(command) = approval.command.clone() {
                    if browser {
                        div { class: "space-y-1 text-xs",
                            p { class: "font-medium", "{command}." }
                            p { class: "text-muted-foreground", {t("chat.approvalPanel.theAgentWillActThere")} }
                        }
                    } else {
                        pre { class: "overflow-x-auto rounded bg-muted px-2 py-1 font-mono text-xs",
                            "{command}"
                        }
                    }
                }
                if let Some(path) = approval.path.clone() {
                    code { class: "block font-mono text-xs text-muted-foreground", "{path}" }
                }
                if let Some(diff) = approval.diff.clone() {
                    DiffView { diff }
                }
            }
            if let Some(onanswer) = onanswer {
                div { class: "mb-4 flex flex-wrap gap-2 px-4",
                    if skill {
                        for (i, folder) in approval.skill_folders.iter().copied().enumerate() {
                            button {
                                key: "{i}",
                                r#type: "button",
                                class: if i == 0 { PRIMARY } else { SECONDARY },
                                onclick: move |_| onanswer.call((ApprovalDecision::Approve, Some(folder))),
                                {save_label(&approval, folder)}
                            }
                        }
                    } else {
                        button {
                            r#type: "button",
                            class: PRIMARY,
                            onclick: move |_| onanswer.call((ApprovalDecision::Approve, None)),
                            {t("chat.approvalPanel.approve")}
                        }
                    }
                    button {
                        r#type: "button",
                        class: OUTLINE,
                        onclick: move |_| onanswer.call((ApprovalDecision::Deny, None)),
                        "{deny_label}"
                    }
                    if !skill && !browser {
                        button {
                            r#type: "button",
                            class: GHOST,
                            onclick: move |_| onanswer.call((ApprovalDecision::AlwaysAllow, None)),
                            {t("chat.approvalPanel.alwaysAllow")}
                        }
                    }
                }
            }
        }
    }
}

const PRIMARY: &str = "inline-flex h-8 items-center rounded-md bg-primary px-3 text-sm font-medium text-primary-foreground hover:bg-primary/90";
const SECONDARY: &str = "inline-flex h-8 items-center rounded-md bg-secondary px-3 text-sm font-medium text-secondary-foreground hover:bg-secondary/80";
const OUTLINE: &str = "inline-flex h-8 items-center rounded-md border bg-background px-3 text-sm font-medium hover:bg-accent";
const GHOST: &str =
    "inline-flex h-8 items-center rounded-md px-3 text-sm font-medium hover:bg-accent";

fn save_label(approval: &Approval, folder: SkillSource) -> String {
    if approval.skill_update {
        return t("chat.approvalPanel.updateSkill");
    }
    match folder {
        SkillSource::User => t("chat.approvalPanel.saveToMySkills"),
        SkillSource::Project => t("chat.approvalPanel.saveToThisProject"),
        _ => t("common.save"),
    }
}

/// A question's heading and text, as one line.
fn question_title(question: &Question) -> String {
    match &question.header {
        Some(header) if !header.is_empty() => format!("{header} {}", question.question),
        _ => question.question.clone(),
    }
}

/// The answers a form holds, one per question, picks in the order the
/// options are listed.
pub fn collect_answers(
    questions: &[Question],
    selected: &BTreeMap<String, BTreeSet<String>>,
    custom: &BTreeMap<String, String>,
) -> Vec<QuestionAnswer> {
    questions
        .iter()
        .map(|q| {
            let picked = selected.get(&q.id);
            QuestionAnswer {
                id: q.id.clone(),
                selected: q
                    .options
                    .iter()
                    .map(|o| o.label.clone())
                    .filter(|label| picked.is_some_and(|p| p.contains(label)))
                    .collect(),
                custom: custom
                    .get(&q.id)
                    .map(|text| text.trim().to_string())
                    .filter(|text| !text.is_empty()),
            }
        })
        .collect()
}

/// A question card: the form while it waits, then what was answered.
#[component]
pub fn QuestionPanel(
    card: QuestionCard,
    onsubmit: Option<EventHandler<Vec<QuestionAnswer>>>,
) -> Element {
    match card.status {
        QuestionStatus::Pending => match onsubmit {
            Some(onsubmit) => rsx! { QuestionForm { questions: card.questions, onsubmit } },
            None => rsx! {
                p { class: "text-xs text-muted-foreground", {t("chat.questionPanel.waitingForYourAnswer")} }
            },
        },
        QuestionStatus::Cancelled => rsx! {
            div { class: "flex flex-col gap-1 text-xs",
                p { class: "text-muted-foreground", {t("chat.questionPanel.thisQuestionSetWasCancelled")} }
                ul { class: "list-disc pl-4",
                    for q in card.questions.iter() {
                        li { key: "{q.id}", "{q.question}" }
                    }
                }
            }
        },
        QuestionStatus::Answered => {
            let answers = card.answers.clone().unwrap_or_default();
            rsx! {
                fieldset { aria_label: t("chat.questionPanel.questionsAndAnswers"), class: "min-w-0",
                    dl { class: "flex flex-col gap-1.5 text-xs",
                        for q in card.questions.iter() {
                            div { key: "{q.id}",
                                dt { class: "text-muted-foreground", {question_title(q)} }
                                dd { class: "font-medium", {answer_text(answers.iter().find(|a| a.id == q.id))} }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// What was answered to one question, or "Skipped".
pub fn answer_text(answer: Option<&QuestionAnswer>) -> String {
    let parts: Vec<String> = answer
        .map(|a| a.selected.iter().cloned().chain(a.custom.clone()).collect())
        .unwrap_or_default();
    if parts.is_empty() {
        t("chat.questionPanel.skipped")
    } else {
        parts.join(", ")
    }
}

#[component]
fn QuestionForm(questions: Vec<Question>, onsubmit: EventHandler<Vec<QuestionAnswer>>) -> Element {
    let mut selected = use_signal(BTreeMap::<String, BTreeSet<String>>::new);
    let mut custom = use_signal(BTreeMap::<String, String>::new);
    let all = questions.clone();
    let skip = questions.clone();
    rsx! {
        section {
            aria_label: t("chat.questionPanel.questions"),
            class: "flex flex-col gap-3 rounded-md border border-amber-500/40 bg-amber-500/5 p-2",
            for q in questions.iter().cloned() {
                fieldset { key: "{q.id}", aria_label: question_title(&q), class: "flex flex-col gap-2",
                    legend { class: "text-xs",
                        if let Some(header) = q.header.clone().filter(|h| !h.is_empty()) {
                            span { class: "mr-1 font-semibold", "{header}" }
                        }
                        span { class: "font-medium", "{q.question}" }
                    }
                    for option in q.options.iter().cloned() {
                        label { key: "{option.label}", class: "flex items-start gap-2 text-xs",
                            input {
                                r#type: if q.multi_select { "checkbox" } else { "radio" },
                                name: "{q.id}",
                                class: "mt-0.5",
                                checked: selected.read().get(&q.id).is_some_and(|s| s.contains(&option.label)),
                                onchange: {
                                    let id = q.id.clone();
                                    let label = option.label.clone();
                                    let multi = q.multi_select;
                                    move |event: FormEvent| {
                                        let on = event.checked();
                                        let mut all = selected.write();
                                        let picks = all.entry(id.clone()).or_default();
                                        if !multi {
                                            picks.clear();
                                        }
                                        if on {
                                            picks.insert(label.clone());
                                        } else {
                                            picks.remove(&label);
                                        }
                                    }
                                },
                            }
                            span { class: "flex flex-col",
                                span { class: "font-medium", "{option.label}" }
                                if let Some(description) = option.description.clone() {
                                    span { class: "text-muted-foreground", "{description}" }
                                }
                            }
                        }
                    }
                    textarea {
                        aria_label: t("chat.questionPanel.otherAnswer"),
                        placeholder: t("chat.questionPanel.otherAnswer"),
                        rows: 1,
                        class: "min-h-8 rounded-md border bg-background px-2 py-1 text-xs",
                        value: custom.read().get(&q.id).cloned().unwrap_or_default(),
                        oninput: {
                            let id = q.id.clone();
                            move |event: FormEvent| {
                                custom.write().insert(id.clone(), event.value());
                            }
                        },
                    }
                }
            }
            div { class: "flex flex-wrap gap-2",
                button {
                    r#type: "button",
                    class: PRIMARY,
                    onclick: move |_| onsubmit.call(collect_answers(&all, &selected.peek(), &custom.peek())),
                    {t("chat.questionPanel.submitAnswers")}
                }
                button {
                    r#type: "button",
                    class: GHOST,
                    onclick: move |_| {
                        onsubmit
                            .call(
                                skip
                                    .iter()
                                    .map(|q| QuestionAnswer {
                                        id: q.id.clone(),
                                        selected: Vec::new(),
                                        custom: None,
                                    })
                                    .collect(),
                            )
                    },
                    {t("chat.questionPanel.skip")}
                }
            }
        }
    }
}

/// A shell command as a terminal card: a status dot, the folder it ran in,
/// the command and Copy, then its output, streamed while it runs.
#[component]
pub fn BashCard(tool: ToolItem) -> Element {
    use crate::ai_elements::{
        RunState, StackTraceView, Terminal, TerminalLine, TestResults, stack_trace, test_results,
    };
    let command = field(Some(&tool.args), "command")
        .unwrap_or_default()
        .to_string();
    let cwd = field(tool.meta.as_ref(), "cwd").map(|c| base_name(c).to_string());
    let failed = tool.status == ToolStatus::Error || tool.exit_code.is_some_and(|code| code != 0);
    let running = tool.status == ToolStatus::Running;
    let state = if running {
        RunState::Running
    } else if failed {
        RunState::Failed
    } else {
        RunState::Done
    };
    let no_start = tool.status == ToolStatus::Error && tool.lines.is_empty();
    let lines: Vec<TerminalLine> = tool
        .lines
        .iter()
        .map(|line| TerminalLine {
            text: line.text.clone(),
            stderr: line.stream == OutputStream::Stderr,
        })
        .collect();
    // What the command printed, read once it has finished: a test run is
    // summed up and a stack trace drawn above the raw output.
    let printed = if running || no_start {
        None
    } else {
        Some(tool.output.clone().unwrap_or_else(|| {
            tool.lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        }))
    };
    let tests = printed.as_deref().and_then(test_results::parse);
    let trace = printed
        .as_deref()
        .filter(|_| failed && tests.is_none())
        .and_then(stack_trace::parse)
        .filter(|trace| !trace.frames.is_empty());
    rsx! {
        div { class: "flex flex-col gap-1.5",
            if let Some(summary) = tests {
                TestResults { summary }
            }
            if let Some(trace) = trace {
                StackTraceView { trace }
            }
            Terminal {
                command,
                cwd,
                lines,
                state,
                hidden_lines: tool.hidden_lines,
                exit_code: tool.exit_code,
                error: no_start.then(|| tool.output.clone().unwrap_or_default()),
            }
        }
    }
}

/// An edit or write: the file name, its line counts and the diff the call
/// made. Sessions logged before calls carried their diff show the summary.
#[component]
pub fn EditCard(tool: ToolItem) -> Element {
    let meta = tool.meta.as_ref();
    let Some(diff) = field(meta, "diff").map(str::to_string) else {
        return rsx! {
            p { "data-testid": "tool-output", class: "text-xs whitespace-pre-wrap",
                {tool.output.clone().unwrap_or_default()}
            }
        };
    };
    let path = field(meta, "path")
        .or_else(|| field(Some(&tool.args), "file_path"))
        .unwrap_or_default();
    let name = base_name(path).to_string();
    let number = |key: &str| {
        meta.and_then(|m| m.get(key))
            .and_then(Value::as_u64)
            .unwrap_or(0)
    };
    let (added, removed) = (number("additions"), number("deletions"));
    rsx! {
        figure { aria_label: "{name}", class: CARD,
            figcaption { class: "flex items-center gap-2 px-4 py-2 text-[11px] text-muted-foreground",
                span { class: "truncate", "{name}" }
                span { class: "text-green-700 dark:text-green-400", "+{added}" }
                span { class: "text-red-700 dark:text-red-400", "−{removed}" }
            }
            div { class: "max-h-72 overflow-auto px-2 pb-2",
                DiffView { diff }
            }
        }
    }
}

/// Files longer than this show their first and last few lines.
const MAX_LINES: usize = 8;
const EDGE: usize = MAX_LINES / 2;

/// One numbered line of a file a read returned.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadLine {
    pub number: u64,
    pub text: String,
}

/// A read's lines from its result details; older sessions only have the
/// result text, possibly wrapped in `<content>` with numbered lines.
pub fn read_lines(tool: &ToolItem) -> Vec<ReadLine> {
    if let Some(lines) = tool
        .meta
        .as_ref()
        .and_then(|m| m.get("lines"))
        .and_then(Value::as_array)
    {
        return lines
            .iter()
            .filter_map(|line| {
                Some(ReadLine {
                    number: line.get("number")?.as_u64()?,
                    text: line.get("text")?.as_str()?.to_string(),
                })
            })
            .collect();
    }
    let output = tool.output.as_deref().unwrap_or_default();
    if let Some(start) = output.find("<content>\n")
        && let Some(end) = output[start..].find("</content>")
    {
        return output[start + "<content>\n".len()..start + end]
            .lines()
            .filter_map(|raw| {
                let (number, text) = raw.split_once(':')?;
                Some(ReadLine {
                    number: number.trim().parse().ok()?,
                    text: text.strip_prefix(' ').unwrap_or(text).to_string(),
                })
            })
            .collect();
    }
    output
        .split('\n')
        .enumerate()
        .map(|(i, text)| ReadLine {
            number: i as u64 + 1,
            text: text.to_string(),
        })
        .collect()
}

/// A file a read returned: its extension and name with Wrap and Copy, then
/// numbered, coloured lines. A long file shows its first and last four
/// lines around a button that shows the rest in place.
#[component]
pub fn ReadCard(tool: ToolItem) -> Element {
    let lines = read_lines(&tool);
    let path = field(tool.meta.as_ref(), "path")
        .or_else(|| field(Some(&tool.args), "file_path"))
        .or_else(|| field(Some(&tool.args), "path"))
        .unwrap_or_default()
        .to_string();
    let name = base_name(&path).to_string();
    let ext = name
        .rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty())
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default();
    let text = lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let mut wrap = use_signal(|| false);
    let mut expanded = use_signal(|| false);
    let host = try_consume_context::<Host>();
    let tokens = use_resource({
        let text = text.clone();
        let ext = ext.clone();
        move || crate::markdown::view::colour(host.clone(), text.clone(), ext.clone())
    });
    let hidden = if expanded() || lines.len() <= MAX_LINES {
        0
    } else {
        lines.len() - MAX_LINES
    };
    let width = lines.last().map_or(1, |l| l.number.to_string().len());
    let coloured = tokens.read().clone().flatten();
    let row = |index: usize, line: &ReadLine| {
        let tokens = coloured.as_ref().and_then(|all| all.get(index)).cloned();
        rsx! {
            div { key: "{line.number}", "data-testid": "read-line", class: "flex gap-3",
                span { class: "shrink-0 select-none text-right text-muted-foreground", style: "width: {width}ch",
                    "{line.number}"
                }
                span { class: if wrap() { "min-w-0 whitespace-pre-wrap break-words" } else { "min-w-0 whitespace-pre" },
                    match tokens {
                        Some(tokens) => rsx! {
                            for (i, token) in tokens.into_iter().enumerate() {
                                span {
                                    key: "{i}",
                                    class: tw_merge!(
                                        "text-(--hl-light) dark:text-(--hl-dark)",
                                        if token.italic { "italic" } else { "" },
                                        if token.bold { "font-bold" } else { "" }
                                    ),
                                    style: "--hl-light:{token.light};--hl-dark:{token.dark}",
                                    "{token.content}"
                                }
                            }
                        },
                        None => rsx! { "{line.text}" },
                    }
                }
            }
        }
    };
    let wrap_tip = if wrap() {
        t("chat.readCard.donTWrapLines")
    } else {
        t("chat.readCard.wrapLines")
    };
    let count = lines.len();
    rsx! {
        figure { aria_label: "{name}", class: CARD,
            figcaption { class: "flex items-center justify-between gap-2 pt-2.5 pr-4 pb-2 pl-5 text-[11px] leading-[18px] text-muted-foreground",
                span { class: "flex min-w-0 items-baseline gap-2",
                    if !ext.is_empty() {
                        span { class: "font-mono", "{ext}" }
                    }
                    span { class: "truncate", "{name}" }
                }
                span { class: "flex items-center gap-1",
                    button {
                        r#type: "button",
                        class: "rounded-md p-1 hover:bg-accent aria-pressed:text-foreground",
                        aria_label: t("chat.readCard.wrapLines"),
                        aria_pressed: "{wrap}",
                        title: "{wrap_tip}",
                        onclick: move |_| wrap.toggle(),
                        Icon { icon: IconType::WrapText, class: "size-3.5" }
                    }
                    CopyButton { text: text.clone() }
                }
            }
            div { class: "overflow-x-auto px-5 pt-1.5 pb-5 font-mono text-[11px] leading-[19px]",
                if hidden == 0 {
                    for (i, line) in lines.iter().enumerate() {
                        {row(i, line)}
                    }
                } else {
                    for (i, line) in lines.iter().take(EDGE).enumerate() {
                        {row(i, line)}
                    }
                    button {
                        r#type: "button",
                        aria_label: tf("chat.readCard.expandMoreLines", &[("hidden", &hidden.to_string())]),
                        class: "block w-full text-left text-muted-foreground hover:text-foreground",
                        style: "padding-left: calc({width}ch + 0.75rem)",
                        onclick: move |_| expanded.set(true),
                        {tf("chat.readCard.moreLines", &[("hidden", &hidden.to_string())])}
                    }
                    for (i, line) in lines.iter().enumerate().skip(count - EDGE) {
                        {row(i, line)}
                    }
                }
            }
        }
    }
}

/// The plan a `todo_write` call wrote, each step with its status.
#[component]
pub fn TodoList(todos: Vec<TodoItem>) -> Element {
    let done = todos
        .iter()
        .filter(|todo| todo.status == TodoStatus::Completed)
        .count();
    rsx! {
        div { class: "flex flex-col gap-1 text-xs",
            ul { class: "flex flex-col gap-0.5",
                for (i, todo) in todos.iter().enumerate() {
                    li { key: "{i}", class: "flex items-center gap-1.5",
                        Icon {
                            icon: match todo.status {
                                TodoStatus::Completed => IconType::Check,
                                TodoStatus::InProgress => IconType::CircleDot,
                                TodoStatus::Pending => IconType::Circle,
                            },
                            class: if todo.status == TodoStatus::Completed { "size-3.5 shrink-0 text-muted-foreground" } else { "size-3.5 shrink-0 text-foreground" },
                        }
                        span { class: "sr-only",
                            {
                                tf(
                                    "chat.todoList.statusLabel",
                                    &[
                                        (
                                            "status",
                                            &t(
                                                match todo.status {
                                                    TodoStatus::Completed => "chat.todoList.completed",
                                                    TodoStatus::InProgress => "chat.todoList.inProgress",
                                                    TodoStatus::Pending => "chat.todoList.pending",
                                                },
                                            ),
                                        ),
                                    ],
                                )
                            }
                        }
                        span {
                            class: match todo.status {
                                TodoStatus::Completed => "text-muted-foreground line-through",
                                TodoStatus::InProgress => "font-medium",
                                TodoStatus::Pending => "",
                            },
                            "{todo.content}"
                        }
                    }
                }
            }
            p { class: "text-muted-foreground",
                {tf("chat.todoList.ofDone", &[("done", &done.to_string()), ("count", &todos.len().to_string())])}
            }
        }
    }
}

/// What a helper agent did: each of its calls, named with the helper that
/// made it, and the call's result.
#[component]
pub fn HelperCalls(helper: HelperRun) -> Element {
    if helper.calls.is_empty() {
        return rsx! {};
    }
    rsx! {
        ol {
            aria_label: tf("chat.helperCalls.calls", &[("name", &helper.name)]),
            class: "{CARD} flex flex-col gap-2 px-4 py-3",
            for call in helper.calls.iter() {
                li { key: "{call.call_id}", "data-helper-call": "{call.call_id}", class: "flex flex-col gap-1",
                    span { class: "text-xs text-muted-foreground",
                        span { class: "font-medium", "{helper.name}" }
                        {helper_line(&call.name, &call.args)}
                    }
                    if call.status == ToolStatus::Running {
                        span { role: "status", class: "text-[11px] text-muted-foreground", {t("chat.helperCalls.running")} }
                    } else {
                        pre {
                            class: if call.status == ToolStatus::Error { "max-h-32 overflow-auto font-mono text-[11px] leading-4 whitespace-pre-wrap text-destructive" } else { "max-h-32 overflow-auto font-mono text-[11px] leading-4 whitespace-pre-wrap" },
                            {call.output.clone().unwrap_or_default()}
                        }
                    }
                }
            }
        }
    }
}

/// ` · Read · src/main.rs`: a helper's call after the helper's name.
fn helper_line(name: &str, args: &Value) -> String {
    let (detail, _) = row_detail(args);
    let name = tool_display_name(name);
    let sep = super::view::separator();
    if detail.is_empty() {
        format!(" {sep} {name}")
    } else {
        format!(" {sep} {name} {sep} {detail}")
    }
}

/// The image a `browser_screenshot` result carries, as an image address.
pub fn screenshot_src(meta: Option<&Value>) -> Option<String> {
    let shot = meta?.get("screenshot")?;
    let kind = shot.get("media_type")?.as_str()?;
    let data = shot.get("data")?.as_str()?;
    kind.starts_with("image/")
        .then(|| format!("data:{kind};base64,{data}"))
}

/// A screenshot of the agent's browser page: a preview that opens full
/// size when clicked.
#[component]
pub fn ScreenshotCard(src: String) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        button {
            r#type: "button",
            aria_label: t("chat.screenshotCard.openTheScreenshotFullSize"),
            class: "{CARD} block w-fit max-w-full cursor-zoom-in p-1",
            onclick: move |_| open.set(true),
            img {
                src: "{src}",
                alt: t("chat.screenshotCard.screenshotOfTheAgentS"),
                class: "max-h-56 max-w-full rounded-xl object-contain",
            }
        }
        if open() {
            Modal {
                title: t("chat.screenshotCard.screenshotOfTheAgentS"),
                onclose: move |_| open.set(false),
                footer: rsx! {},
                div { class: "max-h-[80vh] max-w-[85vw] overflow-auto",
                    img {
                        src: "{src}",
                        alt: t("chat.screenshotCard.screenshotOfTheAgentS2"),
                        class: "max-w-none",
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::dioxus_core::VirtualDom;
    use protocol::types::QuestionOption;
    use serde_json::json;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn tool(name: &str) -> ToolItem {
        ToolItem {
            call_id: "c1".into(),
            name: name.into(),
            args: json!({}),
            status: ToolStatus::Done,
            output: Some(String::new()),
            lines: Vec::new(),
            hidden_lines: 0,
            exit_code: None,
            approval: None,
            meta: None,
            question: None,
            todos: None,
            helper: None,
        }
    }

    #[test]
    fn tool_kinds_cover_old_and_new_names() {
        assert_eq!(ToolKind::of("run_shell"), ToolKind::Bash);
        assert_eq!(ToolKind::of("read_file"), ToolKind::Read);
        assert_eq!(ToolKind::of("edit"), ToolKind::Edit);
        assert_eq!(ToolKind::of("mystery"), ToolKind::Other);
        assert_eq!(base_name("a/b/c.rs"), "c.rs");
        assert_eq!(base_name("dir/"), "dir");
    }

    #[test]
    fn read_lines_come_from_meta_or_numbered_content() {
        let mut read = tool("read");
        read.meta = Some(json!({"lines": [{"number": 3, "text": "x"}]}));
        assert_eq!(
            read_lines(&read),
            vec![ReadLine {
                number: 3,
                text: "x".into()
            }]
        );
        let mut old = tool("read_file");
        old.output = Some("<content>\n7: a\n8: b\n</content>".into());
        assert_eq!(
            read_lines(&old)
                .iter()
                .map(|l| l.number)
                .collect::<Vec<_>>(),
            vec![7, 8]
        );
        assert_eq!(read_lines(&old)[1].text, "b");
    }

    #[test]
    fn answers_keep_option_order_and_trimmed_text() {
        let q = Question {
            id: "q1".into(),
            question: "Which?".into(),
            header: None,
            options: vec![
                QuestionOption {
                    label: "A".into(),
                    description: None,
                },
                QuestionOption {
                    label: "B".into(),
                    description: None,
                },
            ],
            multi_select: true,
        };
        let selected = BTreeMap::from([(
            "q1".to_string(),
            BTreeSet::from(["B".to_string(), "A".to_string()]),
        )]);
        let custom = BTreeMap::from([("q1".to_string(), "  more ".to_string())]);
        let answers = collect_answers(&[q], &selected, &custom);
        assert_eq!(answers[0].selected, vec!["A", "B"]);
        assert_eq!(answers[0].custom.as_deref(), Some("more"));
        assert_eq!(answer_text(None), t("chat.questionPanel.skipped"));
    }

    #[test]
    fn a_waiting_approval_offers_its_answers_and_an_answered_one_says_which() {
        let html = render(|| {
            rsx! {
                ApprovalPanel {
                    approval: Approval {
                        kind: ApprovalKind::Command,
                        command: Some("rm -rf build".into()),
                        path: None,
                        diff: None,
                        skill_folders: Vec::new(),
                        skill_update: false,
                        decision: None,
                    },
                    onanswer: move |_| {},
                }
            }
        });
        assert!(html.contains("rm -rf build"), "{html}");
        assert!(html.contains(&t("chat.approvalPanel.approve")));
        assert!(html.contains(&t("chat.approvalPanel.alwaysAllow")));
        let html = render(|| {
            rsx! {
                ApprovalPanel {
                    approval: Approval {
                        kind: ApprovalKind::BrowserTab,
                        command: Some("Open example.com".into()),
                        path: None,
                        diff: None,
                        skill_folders: Vec::new(),
                        skill_update: false,
                        decision: Some(ApprovalDecision::Deny),
                    },
                }
            }
        });
        assert!(html.contains(&t("chat.approvalPanel.denied")), "{html}");
        assert!(!html.contains(&t("chat.approvalPanel.approve")));
    }

    #[test]
    fn a_bash_card_shows_its_command_output_and_exit_code() {
        let html = render(|| {
            let mut bash = tool("bash");
            bash.args = json!({"command": "cargo test"});
            bash.meta = Some(json!({"cwd": "/work/app"}));
            bash.lines = vec![super::super::state::OutputLine {
                stream: OutputStream::Stderr,
                text: "boom".into(),
            }];
            bash.exit_code = Some(2);
            bash.status = ToolStatus::Error;
            rsx! { BashCard { tool: bash } }
        });
        assert!(html.contains("cargo test"), "{html}");
        assert!(html.contains("boom"));
        assert!(html.contains("data-stream=\"stderr\""));
        assert!(html.contains(&tf("chat.bashCard.exitCode", &[("exitCode", "2")])));
        assert!(html.contains(">app<"));
    }

    #[test]
    fn a_test_run_is_summed_up_and_a_panic_drawn_as_a_stack_trace() {
        let html = render(|| {
            let mut bash = tool("bash");
            bash.args = json!({"command": "cargo test"});
            bash.output = Some("test a::one ... ok\ntest a::two ... FAILED\ntest result: FAILED. 1 passed; 1 failed; 0 ignored\n".into());
            bash.exit_code = Some(101);
            bash.status = ToolStatus::Done;
            rsx! { BashCard { tool: bash } }
        });
        assert!(html.contains("data-slot=\"test-results\""), "{html}");
        assert!(html.contains("1 test failed"), "{html}");
        assert!(html.contains("data-slot=\"terminal\""), "{html}");

        let html = render(|| {
            let mut bash = tool("bash");
            bash.args = json!({"command": "cargo run"});
            bash.output = Some("thread 'main' panicked at src/main.rs:4:5:\nboom\n".into());
            bash.exit_code = Some(101);
            bash.status = ToolStatus::Done;
            rsx! { BashCard { tool: bash } }
        });
        assert!(html.contains("data-slot=\"stack-trace\""), "{html}");
        assert!(!html.contains("data-slot=\"test-results\""), "{html}");

        let html = render(|| {
            let mut bash = tool("bash");
            bash.args = json!({"command": "ls"});
            bash.output = Some("a\nb\n".into());
            bash.exit_code = Some(0);
            bash.status = ToolStatus::Done;
            rsx! { BashCard { tool: bash } }
        });
        assert!(
            !html.contains("test-results") && !html.contains("stack-trace"),
            "{html}"
        );
    }

    #[test]
    fn an_edit_card_shows_its_diff_and_counts() {
        let html = render(|| {
            let mut edit = tool("edit");
            edit.meta = Some(
                json!({"path": "src/a.rs", "diff": "@@ -1 +1 @@\n-old\n+new\n", "additions": 1, "deletions": 1}),
            );
            rsx! { EditCard { tool: edit } }
        });
        assert!(html.contains("a.rs"), "{html}");
        assert!(html.contains("data-kind=\"added\""));
        assert!(html.contains("+new"));
        assert!(html.contains("+1"));
    }

    #[test]
    fn an_answered_question_shows_its_answers() {
        let html = render(|| {
            rsx! {
                QuestionPanel {
                    card: QuestionCard {
                        questions: vec![Question {
                            id: "q1".into(),
                            question: "Ship it?".into(),
                            header: Some("Confirm".into()),
                            options: Vec::new(),
                            multi_select: false,
                        }],
                        answers: Some(vec![QuestionAnswer { id: "q1".into(), selected: vec!["Yes".into()], custom: None }]),
                        status: QuestionStatus::Answered,
                    },
                }
            }
        });
        assert!(html.contains("Confirm Ship it?"), "{html}");
        assert!(html.contains("Yes"));
    }

    #[test]
    fn a_long_read_folds_its_middle() {
        let html = render(|| {
            let mut read = tool("read");
            read.args = json!({"file_path": "src/main.rs"});
            read.output = Some(
                (1..=20)
                    .map(|n| format!("line {n}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
            rsx! { ReadCard { tool: read } }
        });
        assert_eq!(
            html.matches("data-testid=\"read-line\"").count(),
            8,
            "{html}"
        );
        assert!(html.contains(&tf("chat.readCard.moreLines", &[("hidden", "12")])));
        assert!(html.contains(">rs<"));
    }

    #[test]
    fn screenshots_need_an_image_type() {
        let meta = json!({"screenshot": {"media_type": "image/png", "data": "AAA"}});
        assert_eq!(
            screenshot_src(Some(&meta)).as_deref(),
            Some("data:image/png;base64,AAA")
        );
        let bad = json!({"screenshot": {"media_type": "text/html", "data": "AAA"}});
        assert_eq!(screenshot_src(Some(&bad)), None);
    }
}
