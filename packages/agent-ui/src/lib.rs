//! Shared Dioxus components for an agent chat (PRD 2.0 §20, issue #604):
//! the message list, the prompt input and streaming text. They render the
//! runs of an [`agent_client::AgentStore`], so apps/ui and apps outside
//! Ingenious show an agent the same way.
//!
//! Strings come from the Ingenious catalogues in the language the app
//! provides; see [`i18n`]. Styles are Tailwind classes on the Ingenious
//! design tokens, so the host app's stylesheet must scan this crate.

pub mod i18n;
mod list;
mod message;
mod prompt_input;
pub mod sample;

pub use list::{AgentChat, Connection, ConnectionNote, MessageList};
pub use message::{StreamingText, UserBubble};
pub use prompt_input::PromptInput;
