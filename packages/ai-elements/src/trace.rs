// SPDX-License-Identifier: Apache-2.0
//! Trace: the one shape every agent step renders through (PRD 2.0 §19.1).
//! Reasoning, tool, plan, task and subagent steps share the same states,
//! so a transcript, a session card or a bot's log can show any of them
//! alike.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use tw_merge::tw_merge;

/// Where a step stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Pending,
    Running,
    Complete,
    Error,
    /// The step waits on the user's input: an approval or a question.
    InputAvailable,
    /// A finished tool call's result.
    OutputAvailable,
    /// A tool call that failed.
    OutputError,
}

impl StepState {
    /// Every state.
    pub const ALL: [Self; 7] = [
        Self::Pending,
        Self::Running,
        Self::Complete,
        Self::Error,
        Self::InputAvailable,
        Self::OutputAvailable,
        Self::OutputError,
    ];

    /// The state's name, as `data-step-state` shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Complete => "complete",
            Self::Error => "error",
            Self::InputAvailable => "input-available",
            Self::OutputAvailable => "output-available",
            Self::OutputError => "output-error",
        }
    }

    /// True once the step has settled, well or badly.
    pub fn is_settled(self) -> bool {
        matches!(
            self,
            Self::Complete | Self::Error | Self::OutputAvailable | Self::OutputError
        )
    }

    /// True when the step failed.
    pub fn is_failed(self) -> bool {
        matches!(self, Self::Error | Self::OutputError)
    }

    /// A tool call's state from its run status and whether a card waits on
    /// the user.
    pub fn of_tool(status: ToolStatus, waiting: bool) -> Self {
        match (waiting, status) {
            (true, _) => Self::InputAvailable,
            (false, ToolStatus::Running) => Self::Running,
            (false, ToolStatus::Done) => Self::OutputAvailable,
            (false, ToolStatus::Error) => Self::OutputError,
        }
    }
}

/// How a tool call ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStatus {
    Running,
    Done,
    Error,
}

/// What kind of step it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Reasoning,
    Tool,
    Plan,
    Task,
    Subagent,
    Context,
}

impl StepKind {
    /// The kind's name, as `data-kind` shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Reasoning => "reasoning",
            Self::Tool => "tool",
            Self::Plan => "plan",
            Self::Task => "task",
            Self::Subagent => "subagent",
            Self::Context => "context",
        }
    }
}

/// A column of steps.
#[component]
pub fn Trace(#[props(into, default)] class: String, children: Element) -> Element {
    rsx! {
        div { "data-slot": "trace", class: tw_merge!("flex flex-col gap-1", class), {children} }
    }
}

/// One step: `[icon] header` on one line, opening to its body. The icon
/// turns into a chevron on hover and while open. `label` is the row's
/// accessible name. A link or button inside the header stops its own key
/// presses from reaching the row.
#[component]
pub fn TraceStep(
    kind: StepKind,
    state: StepState,
    icon: IconType,
    header: Element,
    #[props(into)] label: String,
    open: bool,
    ontoggle: EventHandler<()>,
    #[props(into, default)] class: String,
    children: Element,
) -> Element {
    let chevron = if open {
        IconType::ChevronUp
    } else {
        IconType::ChevronDown
    };
    let icon_class = if open {
        "size-3.5 hidden"
    } else {
        "size-3.5 group-hover/row:hidden group-focus-visible/row:hidden"
    };
    let chevron_class = if open {
        "size-3.5 block"
    } else {
        "size-3.5 hidden group-hover/row:block group-focus-visible/row:block"
    };
    rsx! {
        div {
            "data-slot": "trace-step",
            "data-kind": kind.name(),
            "data-step-state": state.name(),
            class,
            div {
                role: "button",
                tabindex: "0",
                aria_label: "{label}",
                aria_expanded: if open { "true" } else { "false" },
                class: "group/row flex min-w-0 cursor-pointer items-center gap-1.5 rounded text-sm text-muted-foreground outline-none hover:text-foreground focus-visible:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50",
                onclick: move |_| ontoggle.call(()),
                onkeydown: move |event: KeyboardEvent| {
                    let pressed = match event.key() {
                        Key::Enter => true,
                        Key::Character(text) => text == " ",
                        _ => false,
                    };
                    if pressed {
                        event.prevent_default();
                        ontoggle.call(());
                    }
                },
                span { class: "relative flex size-3.5 shrink-0 items-center justify-center",
                    Icon { icon, class: icon_class.to_string() }
                    Icon { icon: chevron, class: chevron_class.to_string() }
                }
                {header}
            }
            if open {
                div { class: "mt-1 ml-5", {children} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settled_and_failed_states() {
        let settled: Vec<_> = StepState::ALL.iter().filter(|s| s.is_settled()).collect();
        assert_eq!(settled.len(), 4);
        assert!(StepState::OutputError.is_failed() && StepState::Error.is_failed());
        assert!(!StepState::InputAvailable.is_settled());
    }

    #[test]
    fn a_tool_call_maps_to_a_step_state() {
        assert_eq!(
            StepState::of_tool(ToolStatus::Done, true),
            StepState::InputAvailable
        );
        assert_eq!(
            StepState::of_tool(ToolStatus::Running, false),
            StepState::Running
        );
        assert_eq!(
            StepState::of_tool(ToolStatus::Done, false),
            StepState::OutputAvailable
        );
        assert_eq!(
            StepState::of_tool(ToolStatus::Error, false),
            StepState::OutputError
        );
    }
}
