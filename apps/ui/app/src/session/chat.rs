//! The chat view of a session: user messages, then each turn with its
//! process groups and replies (design §4.3). Ported from the web app's
//! `build-chat.ts`. Nodes point into [`SessionState::items`] by index, so
//! building them copies no text.

use components::icon::IconType;
use serde_json::Value;

use super::state::{Body, ContextKind, Role, SessionState, ToolStatus, Turn, TurnStatus};
use crate::i18n::{t, tf};

/// What a process group's tool calls did, for its title and icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Read,
    Search,
    Write,
    Edit,
    Commands,
    WebFetch,
    Plan,
    Questions,
    Skills,
    Tools,
}

impl Category {
    /// The category of a tool, by name; old names map like the new ones.
    pub fn of(name: &str) -> Self {
        match name {
            "read" | "read_file" => Self::Read,
            "glob" | "grep" | "list_directory" => Self::Search,
            "write" => Self::Write,
            "edit" | "edit_file" => Self::Edit,
            "bash" | "run_shell" => Self::Commands,
            "web_fetch" | "browser_open" | "browser_state" | "browser_close"
            | "browser_screenshot" => Self::WebFetch,
            "todo_write" => Self::Plan,
            "ask_user_question" => Self::Questions,
            "skill_load" => Self::Skills,
            _ => Self::Tools,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Search => "search",
            Self::Write => "write",
            Self::Edit => "edit",
            Self::Commands => "commands",
            Self::WebFetch => "webFetch",
            Self::Plan => "plan",
            Self::Questions => "questions",
            Self::Skills => "skills",
            Self::Tools => "tools",
        }
    }

    /// The words for calls of this kind still running.
    pub fn running_label(self) -> String {
        t(&format!("chat.category.{}Running", self.key()))
    }

    /// The words for finished calls of this kind.
    pub fn done_label(self) -> String {
        t(&format!("chat.category.{}Done", self.key()))
    }

    pub fn icon(self) -> IconType {
        match self {
            Self::Read => IconType::FileText,
            Self::Search => IconType::Search,
            Self::Write => IconType::FilePlus,
            Self::Edit => IconType::Pencil,
            Self::Commands => IconType::SquareTerminal,
            Self::WebFetch => IconType::Globe,
            Self::Plan => IconType::ListTodo,
            Self::Questions => IconType::CircleHelp,
            Self::Skills => IconType::Sparkles,
            Self::Tools => IconType::Wrench,
        }
    }
}

/// A run of reasoning, context and tool calls between replies.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// Indexes into the timeline, in order.
    pub items: Vec<usize>,
    /// The top-ranked category, for the header icon; none with no calls.
    pub activity: Option<Category>,
    pub running: bool,
    /// Whether an approval or question card in it waits for the user.
    pub waiting: bool,
    /// The category of the newest running call, if any.
    running_call: Option<Category>,
    /// Every call's category, in order, for the finished title.
    categories: Vec<Category>,
    only_context: bool,
}

impl Group {
    /// The key of its first item, stable while the group grows.
    pub fn key(&self, state: &SessionState) -> usize {
        state.items[self.items[0]].id
    }

    pub fn title(&self) -> String {
        if self.running {
            match self.running_call {
                Some(category) => category.running_label(),
                None => t("chat.buildChat.analyzingTheRequest"),
            }
        } else {
            finished_title(&self.categories, self.only_context)
        }
    }
}

/// An entry inside a turn.
#[derive(Clone, Debug, PartialEq)]
pub enum TurnNode {
    Group(Group),
    Reply(usize),
    Steer(usize),
    Notice(usize),
}

/// One turn of the chat.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatTurn {
    /// Index into [`SessionState::turns`].
    pub record: usize,
    /// Whether the turn can fold its process groups away.
    pub collapsible: bool,
    /// The top-ranked category, for the title's icon.
    pub activity: Option<Category>,
    categories: Vec<Category>,
    only_context: bool,
    has_process: bool,
    pub nodes: Vec<TurnNode>,
}

impl ChatTurn {
    /// The kinds of work its groups did, most frequent first, such as
    /// "Ran commands and read files"; none when it has no process items.
    pub fn title(&self) -> Option<String> {
        self.has_process
            .then(|| finished_title(&self.categories, self.only_context))
    }

    /// The last reply of a finished turn, which carries the turn's footer.
    pub fn last_reply(&self, record: &Turn) -> Option<usize> {
        if record.status == TurnStatus::Running {
            return None;
        }
        self.nodes.iter().rev().find_map(|node| match node {
            TurnNode::Reply(index) => Some(*index),
            _ => None,
        })
    }
}

/// A top-level entry of the chat.
#[derive(Clone, Debug, PartialEq)]
pub enum ChatNode {
    /// A message the user typed, outside any turn.
    Message(usize),
    Notice(usize),
    Group(Group),
    Reply(usize),
    Turn(ChatTurn),
}

impl ChatNode {
    /// A key that stays the same while the node grows.
    pub fn key(&self, state: &SessionState) -> String {
        match self {
            Self::Turn(turn) => format!("turn-{}", state.turns[turn.record].turn),
            Self::Group(group) => format!("g{}", group.key(state)),
            Self::Message(i) | Self::Notice(i) | Self::Reply(i) => {
                format!("i{}", state.items[*i].id)
            }
        }
    }
}

/// Builds the chat view of `state`.
pub fn build(state: &SessionState) -> Vec<ChatNode> {
    let items = &state.items;
    let mut out = Vec::new();
    let first = state.turns.first().map_or(items.len(), |turn| turn.start);
    loose(state, 0..first.min(items.len()), &mut out);
    for (index, record) in state.turns.iter().enumerate() {
        let end = state
            .turns
            .get(index + 1)
            .map_or(items.len(), |next| next.start)
            .min(items.len());
        let start = record.start.min(end);
        // A typed message that starts the next turn sits before it, outside.
        let mut tail = end;
        while tail > start && is_typed(state, tail - 1) {
            tail -= 1;
        }
        out.push(ChatNode::Turn(build_turn(state, index, start..tail)));
        out.extend((tail..end).map(ChatNode::Message));
    }
    out
}

fn is_typed(state: &SessionState, index: usize) -> bool {
    matches!(
        state.items[index].body,
        Body::Message {
            role: Role::User,
            steering: false,
            ..
        }
    )
}

fn loose(state: &SessionState, range: std::ops::Range<usize>, out: &mut Vec<ChatNode>) {
    for node in walk(state, range, false) {
        out.push(match node {
            TurnNode::Steer(i) => ChatNode::Message(i),
            TurnNode::Reply(i) => ChatNode::Reply(i),
            TurnNode::Notice(i) => ChatNode::Notice(i),
            TurnNode::Group(group) => ChatNode::Group(group),
        });
    }
}

fn build_turn(state: &SessionState, record: usize, range: std::ops::Range<usize>) -> ChatTurn {
    let status = &state.turns[record].status;
    let nodes = walk(state, range, *status == TurnStatus::Running);
    let first_group = nodes
        .iter()
        .position(|node| matches!(node, TurnNode::Group(_)));
    let steered_after = first_group.is_some_and(|first| {
        nodes[first..]
            .iter()
            .any(|node| matches!(node, TurnNode::Steer(_)))
    });
    let mut categories = Vec::new();
    let mut only_context = true;
    let mut has_process = false;
    for node in &nodes {
        if let TurnNode::Group(group) = node {
            has_process = true;
            categories.extend_from_slice(&group.categories);
            only_context &= group.only_context;
        }
    }
    ChatTurn {
        record,
        collapsible: *status == TurnStatus::Completed && first_group.is_some() && !steered_after,
        activity: rank(&categories).first().copied(),
        categories,
        only_context,
        has_process,
        nodes,
    }
}

/// Walks items in order, gathering reasoning and tool calls into groups
/// that replies, steering messages and notices close.
fn walk(state: &SessionState, range: std::ops::Range<usize>, running: bool) -> Vec<TurnNode> {
    let mut nodes = Vec::new();
    let mut group: Vec<usize> = Vec::new();
    let close = |group: &mut Vec<usize>, nodes: &mut Vec<TurnNode>| {
        if !group.is_empty() {
            nodes.push(TurnNode::Group(make_group(
                state,
                std::mem::take(group),
                false,
            )));
        }
    };
    for index in range {
        match &state.items[index].body {
            Body::Tool(_) | Body::Reasoning(_) | Body::Context { .. } => group.push(index),
            Body::Message {
                role: Role::Assistant,
                text,
                ..
            } => {
                // Whitespace between tool calls is not a reply.
                if text.trim().is_empty() {
                    continue;
                }
                close(&mut group, &mut nodes);
                nodes.push(TurnNode::Reply(index));
            }
            Body::Message {
                role: Role::User, ..
            } => {
                close(&mut group, &mut nodes);
                nodes.push(TurnNode::Steer(index));
            }
            Body::Notice(_) => {
                close(&mut group, &mut nodes);
                nodes.push(TurnNode::Notice(index));
            }
        }
    }
    if !group.is_empty() {
        nodes.push(TurnNode::Group(make_group(state, group, running)));
    }
    nodes
}

fn make_group(state: &SessionState, items: Vec<usize>, last: bool) -> Group {
    let mut categories = Vec::new();
    let mut running_call = None;
    let mut waiting = false;
    let mut only_context = true;
    for &index in &items {
        match &state.items[index].body {
            Body::Tool(tool) => {
                only_context = false;
                let category = Category::of(&tool.name);
                categories.push(category);
                if tool.status == ToolStatus::Running {
                    running_call = Some(category);
                }
                waiting |= tool
                    .approval
                    .as_ref()
                    .is_some_and(|approval| approval.decision.is_none())
                    || tool.question.as_ref().is_some_and(|question| {
                        question.status == super::state::QuestionStatus::Pending
                    });
            }
            Body::Context { .. } => {}
            _ => only_context = false,
        }
    }
    Group {
        activity: rank(&categories).first().copied(),
        running: last || running_call.is_some(),
        waiting,
        running_call,
        categories,
        only_context,
        items,
    }
}

/// Categories by call count, ties in first-seen order.
fn rank(categories: &[Category]) -> Vec<Category> {
    let mut counts: Vec<(Category, usize)> = Vec::new();
    for &category in categories {
        match counts.iter_mut().find(|(seen, _)| *seen == category) {
            Some((_, count)) => *count += 1,
            None => counts.push((category, 1)),
        }
    }
    // A stable sort keeps first-seen order among ties.
    counts.sort_by_key(|b| std::cmp::Reverse(b.1));
    counts.into_iter().map(|(category, _)| category).collect()
}

fn finished_title(categories: &[Category], only_context: bool) -> String {
    if categories.is_empty() && only_context {
        t("chat.buildChat.injectedContext")
    } else {
        group_title(categories)
    }
}

/// A finished group's title from its calls' categories.
pub fn group_title(categories: &[Category]) -> String {
    let labels: Vec<String> = rank(categories)
        .into_iter()
        .enumerate()
        .map(|(i, category)| {
            let label = category.done_label();
            if i == 0 { label } else { label.to_lowercase() }
        })
        .collect();
    match labels.as_slice() {
        [] => t("chat.buildChat.analysisCompleted"),
        [first] => first.clone(),
        [first, second] => tf(
            "chat.buildChat.titleTwo",
            &[("first", first), ("second", second)],
        ),
        [first, second, third] => tf(
            "chat.buildChat.titleThree",
            &[("first", first), ("second", second), ("third", third)],
        ),
        [first, second, third, ..] => tf(
            "chat.buildChat.titleMore",
            &[("first", first), ("second", second), ("third", third)],
        ),
    }
}

const DETAIL_KEYS: [&str; 18] = [
    "title",
    "description",
    "objective",
    "task",
    "name",
    "question",
    "prompt",
    "message",
    "command",
    "cmd",
    "query",
    "pattern",
    "url",
    "file_path",
    "path",
    "target",
    "action",
    "status",
];

/// The detail a row shows after the tool's name: the first non-empty
/// argument in a fixed order. A file path shows its base name and keeps
/// the full path, so the row can link to the file.
pub fn row_detail(args: &Value) -> (String, Option<String>) {
    if let Value::Object(map) = args {
        for key in DETAIL_KEYS {
            let Some(Value::String(value)) = map.get(key) else {
                continue;
            };
            if value.trim().is_empty() {
                continue;
            }
            if key == "file_path" || key == "path" {
                let name = value
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(value);
                return (name.to_string(), Some(value.clone()));
            }
            return (value.clone(), None);
        }
    }
    (String::new(), None)
}

/// A finished turn's length: "17s", then "1m 5s" from a minute.
pub fn format_duration(ms: u64) -> String {
    let total = (ms + 500) / 1000;
    if total < 60 {
        tf("common.durationSeconds", &[("seconds", &total.to_string())])
    } else {
        tf(
            "common.durationMinutes",
            &[
                ("minutes", &(total / 60).to_string()),
                ("seconds", &(total % 60).to_string()),
            ],
        )
    }
}

/// A tool's display name in its row.
pub fn tool_display_name(name: &str) -> String {
    let key = match name {
        "bash" | "run_shell" => "bash",
        "read" | "read_file" => "read",
        "write" => "write",
        "edit" | "edit_file" => "edit",
        "glob" => "glob",
        "grep" => "grep",
        "list_directory" => "list",
        "web_fetch" => "webFetch",
        "browser_open" => "browserOpen",
        "browser_state" => "browserState",
        "browser_close" => "browserClose",
        "todo_write" => "todo",
        "ask_user_question" => "question",
        "present_files" => "presentFiles",
        "preview_open" => "openPreview",
        "publish_artifact" => return t("chat.toolName.publishArtifact"),
        "subagent" => "helper",
        "skill_load" => "loadSkill",
        "skill_save" => "saveSkill",
        _ => return name.to_string(),
    };
    t(&format!("chat.toolName.{key}"))
}

/// The first non-empty line of a reasoning block.
pub fn first_line(text: &str) -> &str {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
}

/// What a context item holds, in a few words.
pub fn context_summary(kind: &ContextKind) -> String {
    match kind {
        ContextKind::SystemPrompt { files, .. } if !files.is_empty() => files.join(", "),
        ContextKind::SystemPrompt { .. } => t("session.reducer.systemPrompt"),
        ContextKind::Compaction => t("session.reducer.compactionSummary"),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::session::state::tests::ev;

    fn state(events: &[Value]) -> SessionState {
        let envelopes: Vec<_> = events
            .iter()
            .enumerate()
            .map(|(i, e)| ev(i as u64 + 1, e.clone()))
            .collect();
        SessionState::from_events(&envelopes)
    }

    fn turn_start(turn: u32) -> Value {
        json!({"type": "turn_started", "turn": turn})
    }

    fn turn_end(turn: u32) -> Value {
        json!({"type": "turn_ended", "turn": turn, "reason": {"kind": "completed"}})
    }

    fn call(id: &str, name: &str) -> Value {
        json!({"type": "tool_call", "call_id": id, "name": name, "args": {"path": "src/main.rs"}})
    }

    fn result(id: &str) -> Value {
        json!({"type": "tool_result", "call_id": id, "output": "ok", "is_error": false})
    }

    #[test]
    fn a_turn_groups_its_calls_and_folds_when_it_completes() {
        let state = state(&[
            json!({"type": "user_message", "text": "hi"}),
            turn_start(1),
            call("a", "read"),
            result("a"),
            call("b", "read"),
            result("b"),
            call("c", "bash"),
            result("c"),
            json!({"type": "output", "chunk": "done"}),
            turn_end(1),
            json!({"type": "user_message", "text": "next"}),
        ]);
        let nodes = build(&state);
        assert!(matches!(nodes[0], ChatNode::Message(_)));
        let ChatNode::Turn(turn) = &nodes[1] else {
            panic!("expected a turn, got {nodes:?}");
        };
        assert!(turn.collapsible);
        assert_eq!(turn.activity, Some(Category::Read));
        assert_eq!(turn.nodes.len(), 2);
        assert!(matches!(turn.nodes[1], TurnNode::Reply(_)));
        assert_eq!(
            turn.last_reply(&state.turns[0]),
            match turn.nodes[1] {
                TurnNode::Reply(i) => Some(i),
                _ => None,
            }
        );
        // The next typed message sits outside the finished turn.
        assert!(matches!(nodes.last(), Some(ChatNode::Message(_))));
    }

    #[test]
    fn a_running_turn_names_the_running_call() {
        let state = state(&[
            json!({"type": "user_message", "text": "hi"}),
            turn_start(1),
            call("a", "bash"),
        ]);
        let ChatNode::Turn(turn) = &build(&state)[1] else {
            panic!("expected a turn");
        };
        let TurnNode::Group(group) = &turn.nodes[0] else {
            panic!("expected a group");
        };
        assert!(group.running);
        assert_eq!(group.title(), Category::Commands.running_label());
        assert!(!turn.collapsible);
    }

    #[test]
    fn whitespace_between_calls_is_not_a_reply() {
        let state = state(&[
            turn_start(1),
            call("a", "read"),
            result("a"),
            json!({"type": "output", "chunk": "  \n"}),
            call("b", "grep"),
            result("b"),
            turn_end(1),
        ]);
        let ChatNode::Turn(turn) = &build(&state)[0] else {
            panic!("expected a turn");
        };
        assert_eq!(turn.nodes.len(), 1);
    }

    #[test]
    fn categories_rank_by_count_then_first_seen() {
        use Category::*;
        assert_eq!(
            rank(&[Edit, Read, Read, Edit, Search]),
            [Edit, Read, Search]
        );
        assert_eq!(rank(&[Search, Read, Read]), [Read, Search]);
    }

    #[test]
    fn a_row_detail_shows_a_paths_base_name() {
        assert_eq!(
            row_detail(&json!({"file_path": "src/app/main.rs"})),
            ("main.rs".into(), Some("src/app/main.rs".into()))
        );
        assert_eq!(
            row_detail(&json!({"command": "ls", "path": "x"})),
            ("ls".into(), None)
        );
        assert_eq!(row_detail(&json!({"command": " "})), (String::new(), None));
        assert_eq!(row_detail(&json!(null)), (String::new(), None));
    }

    #[test]
    fn durations_round_to_seconds_then_minutes() {
        assert!(format_duration(17_400).contains("17"));
        let minute = format_duration(65_000);
        assert!(minute.contains('1') && minute.contains('5'));
    }

    #[test]
    fn first_line_skips_blank_lines() {
        assert_eq!(first_line("\n  \n  Plan it\nmore"), "Plan it");
        assert_eq!(first_line(""), "");
    }
}
