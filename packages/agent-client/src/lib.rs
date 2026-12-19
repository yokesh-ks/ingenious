//! A client for the Ingenious host's agent event stream
//! (`docs/protocol/agent-events.md`, PRD 2.0 §20), for the desktop app,
//! the browser and apps outside Ingenious.
//!
//! - [`events`] connects to a session's stream, reconnects with backoff
//!   and resumes after the last event it delivered.
//! - [`AgentStore`] folds those events into runs a chat view can render.
//! - [`SseParser`] and [`decode`] read the wire format, for callers with a
//!   transport of their own.
//!
//! ```no_run
//! use agent_client::{AgentStore, ClientEvent, HttpConnector, Options, events};
//! use futures::StreamExt;
//!
//! # async fn run() {
//! let mut store = AgentStore::new();
//! let mut stream = events(
//!     HttpConnector::default(),
//!     Options::new("http://127.0.0.1:3001", "session-id"),
//! );
//! while let Some(event) = stream.next().await {
//!     if let ClientEvent::Event(event) = event {
//!         store.apply(&event);
//!     }
//! }
//! # }
//! ```

mod client;
mod decode;
mod sse;
mod store;

pub use api_types::{
    AGENT_APPROVAL_PATH, AGENT_EVENTS_PATH, AGENT_EVENTS_VERSION, AgentEvent, AgentEventEnvelope,
    ApprovalDecision, ApprovalKind, TurnEndReason,
};
pub use client::{
    Backoff, ByteStream, ClientError, ClientEvent, Connector, HttpConnector, Options, events,
};
pub use decode::{DecodeError, Decoded, KNOWN_TYPES, decode};
pub use sse::{Frame, SseParser};
pub use store::{AgentStore, Item, Run};

/// The README's examples, compiled and run as doc tests (#607).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
