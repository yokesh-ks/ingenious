//! The Ingenious desktop and web app: one Dioxus crate that `dx` builds as
//! WebAssembly for the browser and as a native webview for the desktop
//! (PRD §5.1, ADR 0025).
//!
//! Two modules decide what the app runs on, and no other may: [`host`]
//! picks how to reach the host, and [`capabilities`] picks the machine's
//! answers. Views take both from context.

pub mod ai_elements;
pub mod app;
pub mod artifacts;
pub mod bots;
pub mod capabilities;
pub mod discover;
pub mod host;
pub mod i18n;
pub mod inbox;
pub mod markdown;
pub mod messages;
pub mod onboarding;
pub mod pages;
pub mod pairing;
pub mod playbooks;
pub mod remote;
pub mod reviewer;
pub mod sample_project;
pub mod scheduled;
pub mod scratchpad;
pub mod security;
pub mod session;
pub mod settings;
pub mod share;
pub mod shell;
pub mod stats;
pub mod terminal;
pub mod trajectory;
pub mod updates;
pub mod usage;
pub mod views;
pub mod work;
pub mod workspace;
