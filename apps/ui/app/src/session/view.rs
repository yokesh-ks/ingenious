//! A session's transcript: user messages, then each turn with its
//! process rows and replies, in a virtualized list that follows new
//! output (Issue #624). Approval, question and tool cards get their full
//! bodies in Issue #625; until then a tool row opens to its output.

use std::collections::HashMap;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use transport::{Connector, DefaultConnector};

use super::branches::{EditBranch, EditMessage};
use super::cards::ToolBody;
use super::chat::{
    self, Category, ChatNode, ChatTurn, Group, TurnNode, context_summary, first_line,
    format_duration, row_detail, tool_display_name,
};
use super::live::LiveSession;
use super::state::{Body, Notice, Role, SessionState, ToolStatus, Turn, TurnStatus};
use crate::ai_elements::trace::{self, StepKind, StepState, Trace, TraceStep};
use crate::host::use_host;
use crate::i18n::{t, tf, time};
use crate::markdown::Markdown;
use crate::views::CopyButton;
use crate::views::virtual_list::VirtualList;

/// The words for a notice.
pub fn notice_text(notice: &Notice) -> String {
    match notice {
        Notice::Reverted(1) => tf("session.reducer.revertedOneFile", &[("count", "1")]),
        Notice::Reverted(n) => tf(
            "session.reducer.revertedFiles",
            &[("count", &n.to_string())],
        ),
        Notice::Compacted { near_limit, saved } => {
            let what = t(if *near_limit {
                "session.reducer.compactedNearLimit"
            } else {
                "session.reducer.compacted"
            });
            match saved {
                Some((before, after)) => tf(
                    "session.reducer.compactedSaving",
                    &[
                        ("what", &what),
                        ("before", &crate::i18n::count(*before)),
                        ("after", &crate::i18n::count(*after)),
                    ],
                ),
                None => what,
            }
        }
        Notice::TurnInterrupted => t("session.reducer.turnInterrupted"),
        Notice::ApprovalMode(mode) => {
            let mode = t(match mode {
                protocol::types::ApprovalMode::Ask => "lib.approvalMode.ask",
                protocol::types::ApprovalMode::AutoEdit => "lib.approvalMode.autoEdit",
                protocol::types::ApprovalMode::FullAuto => "lib.approvalMode.fullAuto",
            });
            tf("session.reducer.approvalMode", &[("mode", &mode)])
        }
        Notice::WorkMode(protocol::types::WorkMode::Plan) => t("session.reducer.planMode"),
        Notice::WorkMode(protocol::types::WorkMode::Build) => t("session.reducer.buildMode"),
        Notice::Checkpoint { number, label } => tf(
            "session.reducer.checkpoint",
            &[("number", &number.to_string()), ("label", label)],
        ),
        Notice::CheckpointRestored { number, saved } => tf(
            "session.reducer.checkpointRestored",
            &[
                ("number", &number.to_string()),
                ("saved", &saved.to_string()),
            ],
        ),
    }
}

/// The transcript of `live`, with the earlier-messages row on top.
#[component]
pub fn Transcript(live: LiveSession) -> Element {
    use_context_provider(|| live);
    let state = live.state;
    let nodes = use_memo(move || chat::build(&state.read()));
    let folds = use_signal(HashMap::<u32, bool>::new);
    let count = use_memo(move || nodes.read().len());
    let host = use_host();

    let read = state.read();
    if read.items.is_empty() {
        return rsx! {
            section {
                class: "flex flex-1 flex-col items-center justify-center gap-4",
                aria_label: t("session.sessionView.session"),
                if (live.loaded)() {
                    p { class: "text-sm text-muted-foreground", {t("session.sessionView.noMessagesYetSendA")} }
                }
                if let Some(error) = read.error.clone() {
                    ErrorAlert { message: error }
                }
            }
        };
    }
    let waiting = waiting_for_reply(&read);
    let follow_ups = if read.running {
        Vec::new()
    } else {
        read.follow_ups.clone()
    };
    let footer_error = read.error.clone().filter(|error| {
        // A failed turn already says why in its own last row.
        !matches!(
            read.turns.last().map(|turn| &turn.status),
            Some(TurnStatus::Failed { message, .. }) if message == error
        )
    });
    drop(read);

    let header = (live.has_older)().then(|| {
        let host = host.clone();
        rsx! {
            div { class: "flex justify-center pb-6",
                button {
                    r#type: "button",
                    class: "rounded-md px-3 py-1 text-sm text-muted-foreground hover:bg-muted disabled:opacity-50",
                    disabled: (live.loading_older)(),
                    onclick: move |_| {
                        let host = host.clone();
                        async move { live.load_older(host).await }
                    },
                    if (live.loading_older)() {
                        {t("session.sessionView.loadingEarlierMessages")}
                    } else {
                        {t("session.sessionView.loadEarlierMessages")}
                    }
                }
            }
        }
    });

    rsx! {
        VirtualList {
            class: "flex-1",
            content_class: "mx-auto w-full max-w-3xl px-4 py-6",
            row_class: "pb-6",
            label: t("session.sessionView.session"),
            follow: true,
            count,
            key_of: move |i: usize| {
                nodes.read().get(i).map(|node| node.key(&state.read())).unwrap_or_default()
            },
            row: move |i: usize| {
                let node = nodes.read().get(i).cloned();
                match node {
                    Some(node) => rsx! { NodeView { node, state, folds } },
                    None => rsx! {},
                }
            },
            header,
            footer: rsx! {
                if !follow_ups.is_empty() {
                    FollowUps {
                        questions: follow_ups,
                        onpick: {
                            let host = host.clone();
                            move |question: String| live.send(&host, question, true)
                        },
                    }
                }
                if waiting {
                    p { role: "status", class: "text-sm text-muted-foreground",
                        {t("session.sessionView.ingeniousIsThinking")}
                    }
                }
                if let Some(error) = footer_error {
                    ErrorAlert { message: error }
                }
            },
        }
    }
}

/// Between sending and the turn starting, and in sessions logged without
/// turns, the session is running with nothing yet to show for it.
fn waiting_for_reply(state: &SessionState) -> bool {
    let running_turn = state
        .turns
        .last()
        .is_some_and(|turn| turn.status == TurnStatus::Running);
    state.running
        && !running_turn
        && match state.items.last().map(|item| &item.body) {
            Some(Body::Message { role, .. }) => *role == super::state::Role::User,
            Some(Body::Tool(tool)) => tool.status != ToolStatus::Running,
            _ => false,
        }
}

/// Up to three questions the user might ask next; a click sends one
/// (issue #471).
#[component]
pub fn FollowUps(questions: Vec<String>, onpick: EventHandler<String>) -> Element {
    rsx! {
        div { class: "flex flex-wrap gap-2", aria_label: t("session.followUps.label"), role: "group",
            for question in questions {
                button {
                    key: "{question}",
                    r#type: "button",
                    class: "rounded-full border px-3 py-1 text-left text-xs text-muted-foreground hover:bg-muted hover:text-foreground",
                    onclick: {
                        let question = question.clone();
                        move |_| onpick.call(question.clone())
                    },
                    "{question}"
                }
            }
        }
    }
}

#[component]
fn ErrorAlert(message: String) -> Element {
    rsx! {
        p {
            role: "alert",
            class: "mx-auto w-full max-w-3xl rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-sm text-destructive",
            "{message}"
        }
    }
}

#[component]
fn NodeView(
    node: ChatNode,
    state: Signal<SessionState>,
    folds: Signal<HashMap<u32, bool>>,
) -> Element {
    match node {
        ChatNode::Turn(turn) => rsx! { TurnView { turn, state, folds } },
        ChatNode::Group(group) => rsx! { GroupView { group, state, live: false } },
        ChatNode::Reply(index) => rsx! { Reply { index, state } },
        ChatNode::Notice(index) => rsx! { NoticeLine { index, state } },
        ChatNode::Message(index) => rsx! { UserMessage { index, state } },
    }
}

/// A user message: its bubble, then its time and Copy under it.
#[component]
fn UserMessage(index: usize, state: Signal<SessionState>) -> Element {
    let read = state.read();
    let Some(Body::Message {
        text, images, at, ..
    }) = read.items.get(index).map(|i| &i.body)
    else {
        return rsx! {};
    };
    let (text, images, at) = (text.clone(), images.clone(), *at);
    let seq = read
        .items
        .get(index)
        .and_then(|item| read.user_seqs.get(&item.id))
        .copied();
    drop(read);
    let branch = try_use_context::<BranchFrom>().and_then(|b| b.0).zip(seq);
    let edit = try_use_context::<EditBranch>().map(|e| e.0).zip(seq);
    let mut editing = use_signal(|| false);
    if let Some((edit, seq)) = edit.filter(|_| editing()) {
        return rsx! {
            div { class: "flex flex-col items-end gap-1",
                EditMessage {
                    text: text.clone(),
                    onsave: move |edited: String| {
                        editing.set(false);
                        edit.call((seq, Some(edited)));
                    },
                    oncancel: move |_| editing.set(false),
                }
            }
        };
    }
    let names = images
        .into_iter()
        .map(|image| image.name)
        .collect::<Vec<_>>();
    rsx! {
        agent_ui::UserBubble {
            text: text.clone(),
            images: names,
            footer: rsx! {
                div { class: "flex items-center gap-2 text-xs text-muted-foreground",
                    if let Some(at) = at {
                        span { class: "tabular-nums", {time(at as i64)} }
                    }
                    CopyButton { text, label: t("session.sessionView.copyMessage") }
                    if let Some((edit, seq)) = edit {
                        button {
                            r#type: "button",
                            class: "inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:bg-muted hover:text-foreground",
                            title: t("session.branches.editHint"),
                            "data-action": "edit-message",
                            onclick: move |_| editing.set(true),
                            Icon { icon: IconType::Pencil, class: "size-3.5" }
                            {t("session.branches.edit")}
                        }
                        button {
                            r#type: "button",
                            class: "inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:bg-muted hover:text-foreground",
                            title: t("session.branches.regenerateHint"),
                            "data-action": "regenerate-reply",
                            onclick: move |_| edit.call((seq, None)),
                            Icon { icon: IconType::RefreshCw, class: "size-3.5" }
                            {t("session.branches.regenerate")}
                        }
                    }
                    if let Some((branch, seq)) = branch {
                        button {
                            r#type: "button",
                            class: "inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:bg-muted hover:text-foreground",
                            title: t("session.runPanel.branchHint"),
                            onclick: move |_| branch.call(seq),
                            Icon { icon: IconType::GitBranch, class: "size-3.5" }
                            {t("session.runPanel.branch")}
                        }
                    }
                }
            },
        }
    }
}

/// Starts a new session from the conversation up to a message and its
/// reply, given the message's log number; `None` where branching does not
/// work, as in a chat.
#[derive(Clone, Copy)]
pub struct BranchFrom(pub Option<Callback<u64>>);

/// A reply: the assistant's text as Markdown, outside any bubble.
#[component]
fn Reply(index: usize, state: Signal<SessionState>) -> Element {
    let text = use_memo(
        move || match state.read().items.get(index).map(|i| &i.body) {
            Some(Body::Message { text, .. }) => text.clone(),
            _ => String::new(),
        },
    );
    let sources = use_memo(move || {
        let read = state.read();
        crate::ai_elements::sources::collect(&text.read(), &fetched_before(&read.items, index))
    });
    let citations = sources();
    rsx! {
        div { "data-testid": "message-text",
            Markdown { text, citations: citations.clone() }
            if !citations.is_empty() {
                crate::ai_elements::Sources { sources: citations }
            }
        }
    }
}

/// The pages the agent fetched in the turn that ends with the reply at
/// `index`, back to the user's message before it: each address and the
/// page's title, when the fetch found one.
fn fetched_before(items: &[super::state::Item], index: usize) -> Vec<(String, String)> {
    let mut urls = Vec::new();
    for item in items[..index.min(items.len())].iter().rev() {
        match &item.body {
            Body::Message {
                role: Role::User, ..
            } => break,
            Body::Tool(tool) if tool.name == "web_fetch" && tool.status == ToolStatus::Done => {
                if let Some(url) = tool.args.get("url").and_then(|u| u.as_str()) {
                    let title = tool
                        .meta
                        .as_ref()
                        .and_then(|m| m.get("title"))
                        .and_then(|t| t.as_str())
                        .unwrap_or_default();
                    urls.push((url.to_owned(), title.to_owned()));
                }
            }
            _ => {}
        }
    }
    urls.reverse();
    urls
}

#[component]
fn NoticeLine(index: usize, state: Signal<SessionState>) -> Element {
    let (text, checkpoint) = match state.read().items.get(index).map(|i| &i.body) {
        Some(Body::Notice(notice)) => (
            notice_text(notice),
            match notice {
                Notice::Checkpoint { number, .. } => Some(*number),
                _ => None,
            },
        ),
        _ => (String::new(), None),
    };
    // A shared link only reads, so it gets no checkpoint controls.
    let live = try_use_context::<LiveSession>().filter(|live| !live.shared);
    rsx! {
        p { class: "text-center text-xs text-muted-foreground", "{text}" }
        if let (Some(number), Some(live)) = (checkpoint, live) {
            super::checkpoints::CheckpointActions { session_id: live.id, number }
        }
    }
}

/// One turn: once finished, its control line first; then its rows
/// (unless folded), replies, steering messages and notices; while it
/// runs, its status last.
#[component]
fn TurnView(
    turn: ChatTurn,
    state: Signal<SessionState>,
    mut folds: Signal<HashMap<u32, bool>>,
) -> Element {
    let Some(record) = state.read().turns.get(turn.record).cloned() else {
        return rsx! {};
    };
    let number = record.turn;
    let folded = folds
        .read()
        .get(&number)
        .copied()
        .unwrap_or(turn.collapsible);
    let live = record.status == TurnStatus::Running;
    let last_reply = turn.last_reply(&record);
    let failure = match &record.status {
        TurnStatus::Failed { message, .. } => Some(message.clone()),
        _ => None,
    };
    let toggle = move |_| {
        let mut all = folds.write();
        all.insert(number, !folded);
    };
    rsx! {
        div { "data-chat-turn": "{number}", class: "flex flex-col gap-3",
            if !live {
                div { class: "mb-1",
                    TurnControl { turn: turn.clone(), record: record.clone(), folded, ontoggle: toggle }
                }
            }
            for node in turn.nodes.clone() {
                match node {
                    TurnNode::Group(group) => rsx! {
                        if !folded {
                            GroupView { key: "g{group.key(&state.read())}", group, state, live: true }
                        }
                    },
                    TurnNode::Reply(index) => rsx! {
                        div { key: "r{index}", class: "flex flex-col gap-1",
                            Reply { index, state }
                            if Some(index) == last_reply {
                                ReplyFooter { record: record.clone() }
                            }
                        }
                    },
                    TurnNode::Steer(index) => rsx! {
                        UserMessage { key: "s{index}", index, state }
                    },
                    TurnNode::Notice(index) => rsx! {
                        NoticeLine { key: "n{index}", index, state }
                    },
                }
            }
            if live {
                RunningStatus { started_at: record.started_at, agent: record.agent.clone(), queued: state.read().queued }
            }
            if let Some(message) = failure {
                FailureRow { message }
            }
        }
    }
}

/// The line above a finished turn: the kinds of work it did and how it
/// went. A completed turn folds its work under it.
#[component]
fn TurnControl(turn: ChatTurn, record: Turn, folded: bool, ontoggle: EventHandler<()>) -> Element {
    let text = "font-mono text-xs tabular-nums text-muted-foreground";
    let title = turn.title();
    let icon = turn.activity.map_or(IconType::Brain, Category::icon);
    let agent = record
        .agent
        .clone()
        .map(|agent| tf("chat.turnControl.agent", &[("agent", &agent)]));
    let search = record.search_mode.map(|mode| {
        tf(
            "chat.turnControl.searchMode",
            &[("mode", &super::search_mode::mode_label(mode))],
        )
    });
    let (state_label, failed) = match &record.status {
        TurnStatus::Failed { .. } => (t("chat.turnControl.failed"), true),
        TurnStatus::Stopped => (t("chat.turnControl.stopped"), false),
        _ => (
            match (record.started_at, record.ended_at) {
                (Some(start), Some(end)) => tf(
                    "chat.turnControl.completedIn",
                    &[("duration", &format_duration(end.saturating_sub(start)))],
                ),
                _ => t("chat.turnControl.completed"),
            },
            false,
        ),
    };
    let line = rsx! {
        if let Some(title) = title.clone() {
            span { "data-testid": "turn-title", class: "flex min-w-0 items-center gap-1.5 text-sm",
                Icon { icon, class: "size-3.5 shrink-0" }
                span { class: "truncate", "{title}" }
            }
            span { "aria-hidden": "true", {separator()} }
        }
        if let Some(agent) = agent.clone() {
            span { "data-testid": "turn-agent", class: "shrink-0", "{agent}" }
            span { "aria-hidden": "true", {separator()} }
        }
        if let Some(search) = search.clone() {
            span { "data-testid": "turn-search-mode", class: "shrink-0", "{search}" }
            span { "aria-hidden": "true", {separator()} }
        }
        span { class: if failed { "shrink-0 text-destructive" } else { "shrink-0" }, "{state_label}" }
    };
    if !turn.collapsible {
        return rsx! {
            p { class: "{text} flex items-center gap-1.5", {line} }
        };
    }
    let label = match &title {
        Some(title) => tf(
            "chat.turnControl.titledLabel",
            &[("title", title), ("label", &state_label)],
        ),
        None => state_label.clone(),
    };
    rsx! {
        button {
            r#type: "button",
            aria_expanded: if folded { "false" } else { "true" },
            aria_label: "{label}",
            class: "{text} flex w-fit max-w-full items-center gap-1.5 rounded hover:text-foreground",
            onclick: move |_| ontoggle.call(()),
            {line}
            Icon {
                icon: if folded { IconType::ChevronDown } else { IconType::ChevronUp },
                class: "size-3.5 shrink-0",
            }
        }
    }
}

/// The dot between the parts of a turn's line.
pub(crate) fn separator() -> String {
    // i18n: not translatable (a separator dot).
    "·".to_string()
}

/// The line under a running turn's rows: how long it has been working.
#[component]
fn RunningStatus(started_at: Option<u64>, agent: Option<String>, queued: Option<u32>) -> Element {
    let mut now = use_signal(crate::i18n::now_millis);
    use_future(move || async move {
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(std::time::Duration::from_secs(1)).await;
            now.set(crate::i18n::now_millis());
        }
    });
    let lead = match (queued, &agent) {
        // Waiting behind another local model (issue #478).
        (Some(position), _) => tf(
            "chat.turnControl.waitingForLocalModel",
            &[("position", &crate::i18n::count(u64::from(position)))],
        ),
        (None, Some(agent)) => tf("chat.turnControl.agentDeepDiving", &[("agent", agent)]),
        (None, None) => t("chat.turnControl.deepDiving"),
    };
    let since = started_at
        .map(|start| {
            let elapsed = (now() as u64).saturating_sub(start);
            tf(
                "chat.turnControl.forDuration",
                &[("duration", &format_duration(elapsed))],
            )
        })
        .unwrap_or_default();
    rsx! {
        p { role: "status", class: "flex items-center gap-1 text-sm text-blue-600 dark:text-blue-400",
            Icon { icon: IconType::Sparkles, class: "size-3.5" }
            "{lead}{since}"
        }
    }
}

#[component]
fn FailureRow(message: String) -> Element {
    rsx! {
        div { role: "alert", class: "flex items-start gap-1.5 text-sm text-destructive",
            Icon { icon: IconType::CircleAlert, class: "mt-0.5 size-3.5 shrink-0" }
            div {
                p { class: "font-medium", {t("chat.failureRow.thisTurnFailed")} }
                p { class: "text-xs whitespace-pre-wrap", "{message}" }
            }
        }
    }
}

/// The tokens a finished turn used, under its last reply.
#[component]
fn ReplyFooter(record: Turn) -> Element {
    let at = record.ended_at.map(|at| time(at as i64));
    let usage = record.usage.map(|usage| {
        tf(
            "chat.replyFooter.usageTok",
            &[(
                "value",
                &crate::i18n::count(
                    usage.input + usage.output + usage.cache_read + usage.cache_write,
                ),
            )],
        )
    });
    rsx! {
        div { class: "flex items-center gap-3 font-mono text-xs tabular-nums text-muted-foreground",
            if let Some(at) = at {
                span { "{at}" }
            }
            if let Some(usage) = usage {
                span { "{usage}" }
            }
        }
    }
}

/// A run of reasoning and tool calls. Inside a turn (`live`) the rows
/// show directly; outside any turn, in sessions logged before turns, the
/// group starts closed under its own header unless it waits for the user.
#[component]
fn GroupView(group: Group, state: Signal<SessionState>, live: bool) -> Element {
    let mut toggled = use_signal(|| None::<bool>);
    let open = toggled().unwrap_or(group.running || group.waiting);
    let rows = rsx! {
        Trace {
            for index in group.items.iter().copied() {
                ChatRow { key: "{index}", index, state }
            }
        }
    };
    if live {
        return rows;
    }
    let icon = group.activity.map_or(IconType::Brain, Category::icon);
    rsx! {
        section { class: "flex flex-col gap-2",
            button {
                r#type: "button",
                aria_expanded: if open { "true" } else { "false" },
                class: "flex w-fit items-center gap-1.5 rounded text-sm text-muted-foreground/80 hover:text-muted-foreground",
                onclick: move |_| toggled.set(Some(!open)),
                Icon {
                    icon: if open { IconType::ChevronUp } else { icon },
                    class: "size-3.5",
                }
                {group.title()}
            }
            if open {
                {rows}
            }
        }
    }
}

/// One reasoning block, context item or tool call: `[icon] Name ·
/// detail` on one line, opening to its body.
#[component]
fn ChatRow(index: usize, state: Signal<SessionState>) -> Element {
    let mut toggled = use_signal(|| None::<bool>);
    let read = state.read();
    let Some(item) = read.items.get(index) else {
        return rsx! {};
    };
    let row = match &item.body {
        Body::Tool(tool) => {
            let waiting = tool.approval.as_ref().is_some_and(|a| a.decision.is_none())
                || tool
                    .question
                    .as_ref()
                    .is_some_and(|q| q.status == super::state::QuestionStatus::Pending);
            let (detail, _) = row_detail(&tool.args);
            let status = match tool.status {
                ToolStatus::Running => trace::ToolStatus::Running,
                ToolStatus::Done => trace::ToolStatus::Done,
                ToolStatus::Error | ToolStatus::Stopped => trace::ToolStatus::Error,
            };
            let kind = if tool.helper.is_some() {
                StepKind::Subagent
            } else if tool.todos.is_some() {
                StepKind::Plan
            } else {
                StepKind::Tool
            };
            Row {
                kind,
                state: StepState::of_tool(status, waiting),
                icon: Category::of(&tool.name).icon(),
                name: tool
                    .helper
                    .as_ref()
                    .map_or_else(|| tool_display_name(&tool.name), |h| h.name.clone()),
                detail,
                body: RowBody::Tool,
                // A widget shows open, as part of the answer.
                waiting: waiting || super::widgets::widget_of(tool.meta.as_ref()).is_some(),
            }
        }
        Body::Reasoning(text) => Row {
            kind: StepKind::Reasoning,
            state: StepState::Complete,
            icon: IconType::Brain,
            name: t("chat.chatRow.think"),
            detail: first_line(text).to_string(),
            body: RowBody::Markdown(text.clone()),
            waiting: false,
        },
        Body::Context { kind, text } => Row {
            kind: StepKind::Context,
            state: StepState::Complete,
            icon: IconType::FileText,
            name: t("chat.chatRow.contextInjection"),
            detail: context_summary(kind),
            body: RowBody::Plain(text.clone()),
            waiting: false,
        },
        _ => return rsx! {},
    };
    drop(read);
    let open = toggled().unwrap_or(row.waiting);
    let label = if row.detail.is_empty() {
        row.name.clone()
    } else {
        tf(
            "chat.turnControl.titledLabel",
            &[("title", &row.name), ("label", &row.detail)],
        )
    };
    rsx! {
        TraceStep {
            kind: row.kind,
            state: row.state,
            icon: row.icon,
            label,
            open,
            ontoggle: move |_| toggled.set(Some(!open)),
            header: rsx! {
                span { class: "shrink-0 font-medium", "{row.name}" }
                if !row.detail.is_empty() {
                    span { class: "min-w-0 truncate", "{separator()} {row.detail}" }
                }
            },
            match row.body {
                RowBody::Markdown(text) => rsx! {
                    div { class: "text-[13px] leading-5 text-muted-foreground",
                        Markdown { text }
                    }
                },
                RowBody::Tool => rsx! {
                    ToolBody { index, state }
                },
                RowBody::Plain(text) => rsx! {
                    if !text.is_empty() {
                        pre { class: "max-h-56 overflow-auto rounded-2xl bg-muted/50 px-4 py-3 font-mono text-[11px] leading-4 whitespace-pre-wrap",
                            "{text}"
                        }
                    }
                },
            }
        }
    }
}

struct Row {
    kind: StepKind,
    state: StepState,
    icon: IconType,
    name: String,
    detail: String,
    body: RowBody,
    waiting: bool,
}

enum RowBody {
    Markdown(String),
    Plain(String),
    /// A tool call's card, read from the state as it streams.
    Tool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user_message(branch: bool) -> String {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            branch: bool,
        }
        fn app(p: P) -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            let state = use_signal(|| {
                SessionState::from_events(&[super::super::state::tests::ev(
                    4,
                    serde_json::json!({"type":"user_message","text":"hi"}),
                )])
            });
            let callback = use_callback(|_: u64| {});
            use_context_provider(|| BranchFrom(p.branch.then_some(callback)));
            rsx! { UserMessage { index: 0, state } }
        }
        let mut dom = VirtualDom::new_with_props(app, P { branch });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_message_offers_a_branch_only_where_branching_works() {
        let branch = t("session.runPanel.branch");
        assert!(user_message(true).contains(&branch));
        assert!(!user_message(false).contains(&branch));
    }

    #[test]
    fn notices_read_in_words() {
        assert!(notice_text(&Notice::Reverted(1)).contains('1'));
        assert!(notice_text(&Notice::Reverted(3)).contains('3'));
        assert_ne!(
            notice_text(&Notice::Compacted {
                near_limit: true,
                saved: None
            }),
            notice_text(&Notice::Compacted {
                near_limit: false,
                saved: None
            })
        );
        let saving = notice_text(&Notice::Compacted {
            near_limit: false,
            saved: Some((12_000, 900)),
        });
        assert!(
            saving.contains("12,000") && saving.contains("900"),
            "{saving}"
        );
        assert!(!notice_text(&Notice::ApprovalMode(protocol::types::ApprovalMode::Ask)).is_empty());
    }

    #[test]
    fn a_finished_answer_names_the_search_mode_it_used() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            let ev = super::super::state::tests::ev;
            let state = SessionState::from_events(&[
                ev(1, serde_json::json!({"type":"user_message","text":"news?"})),
                ev(
                    2,
                    serde_json::json!({"type":"turn_started","turn":1,"search_mode":"speed"}),
                ),
                ev(
                    3,
                    serde_json::json!({"type":"assistant_message","turn":1,"step":1,"content":[{"type":"text","text":"Here."}],"provider":"p","model":"m"}),
                ),
                ev(
                    4,
                    serde_json::json!({"type":"turn_ended","turn":1,"reason":{"kind":"completed"}}),
                ),
            ]);
            assert_eq!(
                state.turns[0].search_mode,
                Some(protocol::types::SearchMode::Speed)
            );
            let turn = super::super::chat::build(&state)
                .into_iter()
                .find_map(|node| match node {
                    ChatNode::Turn(turn) => Some(turn),
                    _ => None,
                })
                .unwrap();
            let record = state.turns[0].clone();
            rsx! { TurnControl { turn, record, folded: false, ontoggle: |_| {} } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("turn-search-mode"), "{html}");
        assert!(html.contains("Speed search"), "{html}");
    }

    #[test]
    fn a_session_waits_for_a_reply_between_send_and_turn_start() {
        let mut state = SessionState::default();
        assert!(!waiting_for_reply(&state));
        let events = [super::super::state::tests::ev(
            1,
            serde_json::json!({"type": "user_message", "text": "hi"}),
        )];
        state = SessionState::from_events(&events);
        state.sent();
        assert!(waiting_for_reply(&state));
    }
}
