//! Shared Dioxus components for an agent chat (PRD 2.0 §20, #604, #605):
//! the message list, approval and tool cards, the prompt input and
//! streaming text. They render the runs of an [`agent_client::AgentStore`],
//! so apps/ui and apps outside Ingenious show an agent the same way.
//!
//! Strings come from the Ingenious catalogues in the language the app
//! provides; see [`i18n`]. Styles are Tailwind classes on the Ingenious
//! design tokens ([`tokens`], #606), so the host app's stylesheet must scan
//! this crate and define the tokens, for instance from [`tokens::css`].

pub mod cards;
pub mod confirmation;
pub mod i18n;
mod list;
mod message;
mod prompt_input;
pub mod sample;
pub mod tokens;

pub use cards::{ApprovalCard, ToolCard, ToolOutput, default_answers};
pub use confirmation::{ActionStyle, ConfirmAction, Confirmation, ConfirmationState};
pub use list::{AgentChat, Connection, ConnectionNote, MessageList};
pub use message::{StreamingText, UserBubble};
pub use prompt_input::PromptInput;

/// The README's examples, compiled and run as doc tests (#607).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
