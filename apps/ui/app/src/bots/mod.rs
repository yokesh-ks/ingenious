//! The rail's Bots section (PRD 2.0 §9, #518): the roster of local-first
//! AI teammates, each with its persona, model, workspace folder, approval
//! mode, engine and connected apps, and what it is doing now, and the
//! channels they answer in (#521).

pub mod audit;
pub mod channels;
pub mod chat;
pub mod gateways;
pub mod memory;
pub mod roster;
pub mod routines;
pub mod voice;
