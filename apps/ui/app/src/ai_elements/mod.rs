//! The agent's own components (PRD 2.0 §19), rebuilt in Rust from the
//! React app's `ai-elements` (issue #622): the DotMatrix state indicator,
//! the shared step shape every agent step renders through, and the
//! session indicator.

pub mod chain_of_thought;
pub mod confirmation;
pub mod dot_matrix;
pub mod file_tree;
pub mod questionnaire;
pub mod queue;
pub mod session_indicator;
pub mod sources;
pub mod stack_trace;
pub mod terminal;
pub mod test_results;
pub mod trace;

pub use chain_of_thought::{ChainOfThought, Thought, ThoughtState};
pub use confirmation::{ActionStyle, ConfirmAction, Confirmation, ConfirmationState};
pub use dot_matrix::{DotMatrix, DotMatrixState};
pub use file_tree::{FileTree, TreeNode};
pub use questionnaire::{Questionnaire, QuestionnaireState};
pub use queue::{Queue, QueueItem, QueueState};
pub use session_indicator::{SessionActivity, SessionIndicator};
pub use sources::{InlineCitation, Source, Sources};
pub use stack_trace::{StackTrace, StackTraceView};
pub use terminal::{RunState, Terminal, TerminalLine};
pub use test_results::{TestResults, TestSummary};
pub use trace::{StepKind, StepState, Trace, TraceStep};

#[cfg(test)]
mod render_tests {
    use components::icon::IconType;
    use dioxus::prelude::*;

    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_moving_state_animates_and_keeps_a_still_frame_for_reduced_motion() {
        let html = render(|| rsx! { DotMatrix { state: DotMatrixState::Thinking } });
        assert!(html.contains("role=\"status\""), "{html}");
        assert!(html.contains("aria-label=\"Thinking\""), "{html}");
        assert!(html.contains("<animate"), "{html}");
        assert!(html.contains("motion-reduce:hidden"), "{html}");
        assert!(
            html.contains("hidden size-full motion-reduce:block"),
            "{html}"
        );
        assert_eq!(html.matches("data-lit").count(), 1, "{html}");
    }

    #[test]
    fn a_still_state_shows_one_frame_in_its_colour() {
        let html = render(|| rsx! { DotMatrix { state: DotMatrixState::Success, label: "Saved" } });
        assert!(!html.contains("<animate"), "{html}");
        assert!(html.contains("aria-label=\"Saved\""), "{html}");
        assert!(html.contains("--dot-matrix-success"), "{html}");
        assert_eq!(html.matches("<circle").count(), 25, "{html}");
    }

    #[test]
    fn a_step_opens_to_its_body() {
        let closed = render(|| {
            rsx! {
                TraceStep {
                    kind: StepKind::Tool,
                    state: StepState::Running,
                    icon: IconType::File,
                    label: "Reading a file",
                    open: false,
                    ontoggle: |()| {},
                    header: rsx! { span { "Reading" } },
                    p { "the body" }
                }
            }
        });
        assert!(closed.contains("data-step-state=\"running\""), "{closed}");
        assert!(closed.contains("aria-expanded=\"false\""), "{closed}");
        assert!(!closed.contains("the body"), "{closed}");
        let open = render(|| {
            rsx! {
                TraceStep {
                    kind: StepKind::Tool,
                    state: StepState::OutputAvailable,
                    icon: IconType::File,
                    label: "Reading a file",
                    open: true,
                    ontoggle: |()| {},
                    header: rsx! { span { "Reading" } },
                    p { "the body" }
                }
            }
        });
        assert!(open.contains("aria-expanded=\"true\""), "{open}");
        assert!(open.contains("the body"), "{open}");
    }

    #[test]
    fn an_idle_session_shows_no_indicator() {
        let idle = render(|| {
            rsx! { SessionIndicator { activity: SessionActivity { connected: true, ..Default::default() } } }
        });
        assert!(!idle.contains("data-state"), "{idle}");
        let offline = render(|| rsx! { SessionIndicator { activity: SessionActivity::default() } });
        assert!(offline.contains("data-state=\"offline\""), "{offline}");
        assert!(offline.contains("aria-label=\"Offline\""), "{offline}");
    }
}
