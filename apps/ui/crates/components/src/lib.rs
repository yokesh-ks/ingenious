//! The Ingenious UI's component library: Rust/UI components copied in and
//! owned by the project (PRD §5.1, ADR 0025), themed by the design tokens
//! in `apps/ui/app/tailwind.css`. The app's gallery route shows each one.
//!
//! The copied files keep their upstream form so later fixes from Rust/UI
//! can be compared and carried over; `UPSTREAM.md` records the commit and
//! what changed here.

#![allow(
    clippy::all,
    clippy::pedantic,
    missing_docs,
    unused,
    reason = "copied Rust/UI code keeps its upstream form; see UPSTREAM.md"
)]

pub mod demos;
pub mod hooks;
pub mod icon;
pub mod ui;
