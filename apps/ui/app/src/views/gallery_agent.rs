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
