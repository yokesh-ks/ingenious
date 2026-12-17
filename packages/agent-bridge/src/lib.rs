//! Bridges that put agent-ui in any web app (PRD 2.0 §20, Pure-Rust
//! addendum §5, #658), built to WASM with `build.sh`:
//!
//! - a WebComponent, `<ingenious-agent host=… session=…>`, from
//!   `agent-bridge.js`;
//! - an iframe embed, `embed.html`, that the holding page drives with the
//!   messages in [`embed`];
//! - an MCP Apps view, `mcp-app.html`, that shows a tool call and its
//!   result ([`mcp_app`]).
//!
//! All three read the host's agent event stream
//! (`docs/protocol/agent-events.md`) through agent-client and draw with
//! agent-ui, so React, Vue or Svelte apps need no Rust. See README.md.

pub mod embed;
pub mod mcp_app;
mod view;
#[cfg(target_arch = "wasm32")]
mod web;

pub use view::{Agent, AgentProps};

/// The page's language, for the views that have no `lang` of their own.
#[cfg(target_arch = "wasm32")]
fn language() -> &'static str {
    let lang = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
        .and_then(|e| e.get_attribute("lang"))
        .unwrap_or_default();
    agent_ui::i18n::language_for(&lang)
}

/// The README's Rust examples, compiled and run as doc tests (#607).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
