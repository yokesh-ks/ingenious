//! How the Ingenious UI reaches a host (PRD §5.1). Views never pick a
//! transport: the app builds one [`Host`] at start-up and hands it down,
//! and the same [`Host`] works whether the host runs on this machine or on
//! a paired one.
//!
//! The connection logic lives once, in [`connection`]: connect, re-send
//! what the UI subscribed to after every reconnect, back off between
//! attempts, and tell the UI when it was disconnected so it can page what
//! it missed. Each target only supplies a socket: [`native`] for the
//! desktop app (and tests) and [`web`] for the browser.

pub mod connection;
#[cfg(any(test, feature = "contract"))]
pub mod contract;
pub mod frames;
pub mod host;
pub mod memory;
#[cfg(not(target_arch = "wasm32"))]
pub mod native;
#[cfg(target_arch = "wasm32")]
pub mod web;

pub use connection::{Backoff, Client, Connector, Event, LinkError};
pub use host::{Host, HostError};

/// The socket for the target this build runs on.
#[cfg(not(target_arch = "wasm32"))]
pub type DefaultConnector = native::NativeConnector;
/// The socket for the target this build runs on.
#[cfg(target_arch = "wasm32")]
pub type DefaultConnector = web::WebConnector;
