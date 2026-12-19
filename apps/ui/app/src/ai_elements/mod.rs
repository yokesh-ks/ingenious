//! The agent's own components (PRD 2.0 §19), rebuilt in Rust from the
//! React app's `ai-elements` (issue #622). Most live in the copy-in
//! `ai-elements` package (#446); the ones tied to this app's settings,
//! markdown and clipboard stay here.

pub mod confirmation;
pub mod model_selector;
pub mod prompt_input;
pub mod sources;
pub mod terminal;

pub use ai_elements::{
    chain_of_thought, checkpoint, context, dot_matrix, file_tree, questionnaire, queue,
    session_indicator, stack_trace, suggestion, test_results, trace,
};

pub use ai_elements::{
    ChainOfThought, Checkpoint, ContextUsage, DotMatrix, DotMatrixState, FileTree, Questionnaire,
    QuestionnaireState, Queue, QueueItem, QueueState, SessionActivity, SessionIndicator,
    StackTrace, StackTraceView, StepKind, StepState, Suggestions, TestResults, TestSummary,
    Thought, ThoughtState, Trace, TraceStep, TreeNode,
};
pub use confirmation::{ActionStyle, ConfirmAction, Confirmation, ConfirmationState};
pub use model_selector::ModelSelector;
pub use prompt_input::PromptInput;
pub use sources::{InlineCitation, Source, Sources};
pub use terminal::{RunState, Terminal, TerminalLine};
