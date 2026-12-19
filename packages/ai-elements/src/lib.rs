// SPDX-License-Identifier: Apache-2.0
//! The agent's own Dioxus patterns (PRD 2.0 §19.1, §19.2): the DotMatrix
//! state indicator, the step shape every agent step renders through, and
//! the views for plans, queues, files, tests and traces.
//!
//! Use the crate as it is, or copy one pattern's source into a project
//! with `ingenious add ai-elements/<pattern>`; `ingenious.package.json`
//! lists the files each pattern copies. Strings come from the Ingenious
//! catalogues in the language the app provides (see [`i18n`]).

pub mod ansi;
pub mod chain_of_thought;
pub mod checkpoint;
pub mod context;
pub mod dot_matrix;
pub mod file_tree;
pub mod i18n;
pub mod questionnaire;
pub mod queue;
pub mod session_indicator;
pub mod stack_trace;
pub mod suggestion;
pub mod test_results;
pub mod trace;

pub use chain_of_thought::{ChainOfThought, Thought, ThoughtState};
pub use checkpoint::Checkpoint;
pub use context::ContextUsage;
pub use dot_matrix::{DotMatrix, DotMatrixState};
pub use file_tree::{FileTree, TreeNode};
pub use questionnaire::{Questionnaire, QuestionnaireState};
pub use queue::{Queue, QueueItem, QueueState};
pub use session_indicator::{SessionActivity, SessionIndicator};
pub use stack_trace::{StackTrace, StackTraceView};
pub use suggestion::Suggestions;
pub use test_results::{TestResults, TestSummary};
pub use trace::{StepKind, StepState, Trace, TraceStep};

/// The README's examples, compiled and run as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
