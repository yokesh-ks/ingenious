//! Gallery demos for Ingenious's own agent components (issue #622).
//!
//! i18n: not translatable. The gallery is a tool for people working on the
//! UI and shows sample text in English.

use components::icon::IconType;
use dioxus::prelude::*;

use crate::ai_elements::{
    DotMatrix, DotMatrixState, SessionActivity, SessionIndicator, StepKind, StepState, Trace,
    TraceStep,
};

/// Every DotMatrix state with its name.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn DotMatrixStates() -> Element {
    rsx! {
        div { class: "grid grid-cols-4 gap-4",
            for state in DotMatrixState::ALL {
                div { key: "{state.name()}", class: "flex items-center gap-2 text-sm",
                    DotMatrix { state, class: "size-6" }
                    span { "{state.name()}" }
                }
            }
        }
    }
}

/// The session indicator while working, waiting and offline.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn SessionIndicators() -> Element {
    let working = SessionActivity {
        running: true,
        awaiting_approval: false,
        connected: true,
    };
    let rows = [
        ("Working", working),
        (
            "Waiting",
            SessionActivity {
                awaiting_approval: true,
                ..working
            },
        ),
        (
            "Offline",
            SessionActivity {
                connected: false,
                ..working
            },
        ),
    ];
    rsx! {
        div { class: "flex flex-col gap-2 text-sm",
            for (name, activity) in rows {
                div { key: "{name}", class: "flex items-center gap-2",
                    SessionIndicator { activity }
                    span { "{name}" }
                }
            }
        }
    }
}

/// One step of each kind, in different states.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn TraceSteps() -> Element {
    let mut open = use_signal(|| Some(1usize));
    let steps = [
        (
            StepKind::Reasoning,
            StepState::Complete,
            IconType::Compass,
            "Thought for 4s",
        ),
        (
            StepKind::Tool,
            StepState::Running,
            IconType::File,
            "Reading src/main.rs",
        ),
        (
            StepKind::Tool,
            StepState::InputAvailable,
            IconType::CircleAlert,
            "Run cargo test?",
        ),
        (
            StepKind::Plan,
            StepState::Pending,
            IconType::Check,
            "Plan: 3 steps",
        ),
        (
            StepKind::Subagent,
            StepState::OutputError,
            IconType::CircleX,
            "Subagent failed",
        ),
    ];
    rsx! {
        Trace {
            for (index, (kind, state, icon, title)) in steps.into_iter().enumerate() {
                TraceStep {
                    key: "{index}",
                    kind,
                    state,
                    icon,
                    label: title,
                    open: open() == Some(index),
                    ontoggle: move |()| open.set(if open() == Some(index) { None } else { Some(index) }),
                    header: rsx! { span { class: "truncate", "{title}" } },
                    p { class: "text-xs text-muted-foreground", "State: {state.name()}" }
                }
            }
        }
    }
}

/// A sample reply with the Markdown a model writes, for checking the view.
const SAMPLE: &str = "## Plan\n\nI'll change **two** files, see [the docs](https://dioxuslabs.com) or `src/main.rs`.\n\n- [x] Read the code\n- [ ] Write the test\n\n| File | Lines |\n|:--|--:|\n| main.rs | 12 |\n\n```rust\nfn main() {\n    println!(\"hello\");\n}\n```\n\n> Raw <b>HTML</b> shows as text.";

/// A reply rendered as Markdown, with a code card.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn MarkdownMessage() -> Element {
    rsx! {
        crate::markdown::Markdown { text: SAMPLE.to_string() }
    }
}

/// A finished command, a running one and one that failed.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn TerminalStates() -> Element {
    use crate::ai_elements::{RunState, Terminal, TerminalLine};
    let line = |text: &str, stderr: bool| TerminalLine {
        text: text.into(),
        stderr,
    };
    rsx! {
        div { class: "flex flex-col gap-3",
            Terminal {
                command: "ls -la",
                cwd: Some("app".to_string()),
                lines: vec![line("total 8", false), line("\u{1b}[34msrc\u{1b}[0m", false)],
                state: RunState::Done,
                exit_code: Some(0),
            }
            Terminal {
                command: "npm install",
                lines: vec![line("added 120 packages", false)],
                state: RunState::Running,
                hidden_lines: 40,
            }
            Terminal {
                command: "make build",
                lines: vec![line("error: missing target", true)],
                state: RunState::Failed,
                exit_code: Some(2),
            }
        }
    }
}

/// A panic's message and frames.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn StackTraceDemo() -> Element {
    let trace = crate::ai_elements::stack_trace::parse(
        "thread 'main' panicked at src/main.rs:4:5:\nindex out of bounds\nstack backtrace:\n   0: app::run\n             at ./src/lib.rs:10:9\n",
    )
    .unwrap_or(crate::ai_elements::StackTrace {
        message: String::new(),
        frames: Vec::new(),
    });
    rsx! {
        crate::ai_elements::StackTraceView { trace, open: true }
    }
}

/// A failing run and a passing one, read from `cargo test` output.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn TestResultsDemo() -> Element {
    let failing = crate::ai_elements::test_results::parse(
        "test a::adds ... ok\ntest a::subtracts ... FAILED\ntest a::later ... ignored\ntest result: FAILED. 1 passed; 1 failed; 1 ignored\n",
    )
    .unwrap_or_default();
    let passing = crate::ai_elements::test_results::parse(
        "test result: ok. 42 passed; 0 failed; 0 ignored\n",
    )
    .unwrap_or_default();
    rsx! {
        div { class: "flex flex-col gap-3",
            crate::ai_elements::TestResults { summary: failing }
            crate::ai_elements::TestResults { summary: passing }
        }
    }
}

/// Messages waiting behind a running turn.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn QueueDemo() -> Element {
    use crate::ai_elements::{Queue, QueueItem, QueueState};
    let mut items = use_signal(|| {
        vec![
            QueueItem {
                label: "Read the failing test".into(),
                state: QueueState::Done,
            },
            QueueItem {
                label: "Fix the date parser".into(),
                state: QueueState::Running,
            },
            QueueItem {
                label: "Also update the changelog".into(),
                state: QueueState::Waiting,
            },
            QueueItem {
                label: "Then open a pull request".into(),
                state: QueueState::Waiting,
            },
        ]
    });
    rsx! {
        Queue {
            title: "Queued",
            items: items(),
            onremove: move |i: usize| {
                items.write().remove(i);
            },
        }
    }
}

/// Reasoning steps, folded and opened.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn ChainOfThoughtDemo() -> Element {
    use crate::ai_elements::{ChainOfThought, Thought, ThoughtState};
    let steps = vec![
        Thought {
            label: "Read the bug report".into(),
            detail: Some("The date shows a day late.".into()),
            state: ThoughtState::Done,
        },
        Thought {
            label: "Find where dates are parsed".into(),
            detail: None,
            state: ThoughtState::Active,
        },
        Thought {
            label: "Write a test for the time zone".into(),
            detail: None,
            state: ThoughtState::Pending,
        },
    ];
    rsx! {
        div { class: "flex flex-col gap-4",
            ChainOfThought { steps: steps.clone() }
            ChainOfThought { steps, open: true }
        }
    }
}

/// An answer that cites the pages it read.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn SourcesDemo() -> Element {
    use crate::ai_elements::{Source, Sources};
    use crate::markdown::Markdown;
    let sources = vec![
        Source {
            url: "https://dioxuslabs.com/learn/0.7/".into(),
            title: "Dioxus 0.7 guide".into(),
        },
        Source {
            url: "https://tailwindcss.com/docs".into(),
            title: "Tailwind CSS docs".into(),
        },
    ];
    let text = use_signal(|| {
        "Dioxus renders the same views on web and desktop [1], and Tailwind v4 needs no config file [2].".to_string()
    });
    rsx! {
        div { class: "flex flex-col gap-2",
            Markdown { text, citations: sources.clone() }
            Sources { sources, open: true }
        }
    }
}

/// Paths drawn as a folder tree.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn FileTreeDemo() -> Element {
    use crate::ai_elements::FileTree;
    use crate::ai_elements::file_tree::parse;
    let nodes = parse(
        "apps/ui/app/src/main.rs\napps/ui/app/src/shell/mod.rs\napps/ui/app/Cargo.toml\nlocales/en.json",
    );
    rsx! {
        FileTree { nodes }
    }
}

/// A fenced code block with its copy button.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn CodeBlockDemo() -> Element {
    use crate::markdown::CodeCard;
    rsx! {
        CodeCard {
            lang: "rust".to_string(),
            code: "fn main() {\n    println!(\"hello\");\n}".to_string(),
        }
    }
}

/// An approval card waiting, then answered.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn ConfirmationDemo() -> Element {
    use crate::ai_elements::{ActionStyle, ConfirmAction, Confirmation, ConfirmationState};
    let actions = vec![
        ConfirmAction {
            label: "Approve".into(),
            style: ActionStyle::Primary,
        },
        ConfirmAction {
            label: "Deny".into(),
            style: ActionStyle::Outline,
        },
    ];
    rsx! {
        div { class: "flex flex-col gap-4",
            Confirmation {
                title: "Run this command?".to_string(),
                state: ConfirmationState::Requested,
                actions,
                onaction: |_: usize| {},
                pre { class: "overflow-x-auto rounded bg-muted px-2 py-1 font-mono text-xs",
                    "cargo test --workspace"
                }
            }
            Confirmation {
                title: "Run this command?".to_string(),
                state: ConfirmationState::Rejected("Denied".into()),
            }
        }
    }
}

/// The agent's questions as a form: choices and a free-text answer.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn QuestionnaireDemo() -> Element {
    use crate::ai_elements::{Questionnaire, QuestionnaireState};
    use protocol::types::{Question, QuestionOption};
    let questions = vec![
        Question {
            id: "db".into(),
            question: "Which database should the tests use?".into(),
            header: Some("Setup".into()),
            options: vec![
                QuestionOption {
                    label: "SQLite in memory".into(),
                    description: Some("Fast, nothing to install".into()),
                },
                QuestionOption {
                    label: "Postgres".into(),
                    description: None,
                },
            ],
            multi_select: false,
        },
        Question {
            id: "name".into(),
            question: "What should the new module be called?".into(),
            header: None,
            options: vec![],
            multi_select: false,
        },
    ];
    rsx! {
        Questionnaire {
            questions,
            state: QuestionnaireState::Open,
            onsubmit: |_| {},
        }
    }
}

/// The message box with a tool row.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn PromptInputDemo() -> Element {
    use crate::ai_elements::{ContextUsage, PromptInput};
    let value = use_signal(String::new);
    rsx! {
        PromptInput {
            value,
            placeholder: "Ask Ingenious to do something".to_string(),
            onsubmit: |_| {},
            tools: rsx! {
                ContextUsage { tokens: 48_000, window: Some(200_000) }
            },
        }
    }
}

/// Suggested prompts as chips.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn SuggestionDemo() -> Element {
    use crate::ai_elements::Suggestions;
    rsx! {
        Suggestions {
            items: vec![
                "Explain this repository".to_string(),
                "Find the failing test".to_string(),
                "Write a changelog entry".to_string(),
            ],
            onpick: |_| {},
        }
    }
}

/// A point the conversation can go back to.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn CheckpointDemo() -> Element {
    use crate::ai_elements::Checkpoint;
    rsx! {
        Checkpoint { label: "Before the refactor".to_string(), onrestore: |_| {} }
    }
}

/// Context use at three levels, and with the window unknown.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn ContextDemo() -> Element {
    use crate::ai_elements::ContextUsage;
    rsx! {
        div { class: "flex items-center gap-4",
            ContextUsage { tokens: 20_000, window: Some(200_000) }
            ContextUsage { tokens: 150_000, window: Some(200_000) }
            ContextUsage { tokens: 190_000, window: Some(200_000) }
            ContextUsage { tokens: 12_345, window: None }
        }
    }
}

/// The model menu with an effort menu.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn ModelSelectorDemo() -> Element {
    use crate::ai_elements::ModelSelector;
    use protocol::types::ReasoningEffort;
    let catalog = crate::ai_elements::model_selector::sample_catalog();
    let mut value = use_signal(|| protocol::types::SessionModel {
        provider: "anthropic".into(),
        model: "big".into(),
        effort: ReasoningEffort::Medium,
    });
    rsx! {
        ModelSelector { catalog, value: value(), onchange: move |next| value.set(next) }
    }
}

/// The shared message list (#604): a finished run with a tool call and an
/// approval, then a run still streaming.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn MessageListDemo() -> Element {
    rsx! { agent_ui::MessageList { store: agent_ui::sample::store() } }
}

/// Streaming text, still coming and finished.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn StreamingTextDemo() -> Element {
    rsx! {
        div { class: "flex flex-col gap-4",
            agent_ui::StreamingText { text: "Reading the failing test…".to_string(), streaming: true }
            agent_ui::StreamingText { text: "The test expected UTC; it now formats in UTC.".to_string() }
        }
    }
}

/// The user's message bubble with an attachment.
#[allow(non_snake_case, reason = "a Dioxus component")]
pub fn UserBubbleDemo() -> Element {
    rsx! {
        agent_ui::UserBubble {
            text: "Make the header match this mockup".to_string(),
            images: vec!["mockup.png".to_string()],
        }
    }
}
