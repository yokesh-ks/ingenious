//! The agent's own components (PRD 2.0 §19), rebuilt in Rust from the
//! React app's `ai-elements` (issue #622): the DotMatrix state indicator,
//! the shared step shape every agent step renders through, and the
//! session indicator.

pub mod chain_of_thought;
pub mod checkpoint;
pub mod confirmation;
pub mod context;
pub mod dot_matrix;
pub mod file_tree;
pub mod model_selector;
pub mod prompt_input;
pub mod questionnaire;
pub mod queue;
pub mod session_indicator;
pub mod sources;
pub mod stack_trace;
pub mod suggestion;
pub mod terminal;
pub mod test_results;
pub mod trace;

pub use chain_of_thought::{ChainOfThought, Thought, ThoughtState};
pub use checkpoint::Checkpoint;
pub use confirmation::{ActionStyle, ConfirmAction, Confirmation, ConfirmationState};
pub use context::ContextUsage;
pub use dot_matrix::{DotMatrix, DotMatrixState};
pub use file_tree::{FileTree, TreeNode};
pub use model_selector::ModelSelector;
pub use prompt_input::PromptInput;
pub use questionnaire::{Questionnaire, QuestionnaireState};
pub use queue::{Queue, QueueItem, QueueState};
pub use session_indicator::{SessionActivity, SessionIndicator};
pub use sources::{InlineCitation, Source, Sources};
pub use stack_trace::{StackTrace, StackTraceView};
pub use suggestion::Suggestions;
pub use terminal::{RunState, Terminal, TerminalLine};
pub use test_results::{TestResults, TestSummary};
pub use trace::{StepKind, StepState, Trace, TraceStep};
