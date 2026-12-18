//! Bots (PRD 2.0 §9): local-first AI teammates (#518).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApprovalMode, SessionModel};

/// A bot on the roster (`GET /api/bots`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Bot {
    pub id: String,
    pub name: String,
    /// How the bot behaves and speaks; its system instruction.
    pub persona: String,
    /// `None` uses the saved default model.
    pub model: Option<SessionModel>,
    /// The folder the bot works in.
    pub folder: String,
    pub approval_mode: ApprovalMode,
    /// The engine that runs the bot, such as `ingenious`.
    pub engine: String,
    /// The ids of the apps the bot may use.
    pub connected_apps: Vec<String>,
    /// What the bot is doing, as a DotMatrix state: `idle`, `thinking`,
    /// `waiting` or `offline`.
    pub state: String,
    /// The bot's chat session, once it has one.
    pub session_id: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
}

/// Body of `POST /api/bots` and `PUT /api/bots/{id}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveBot {
    pub name: String,
    #[serde(default)]
    pub persona: String,
    #[serde(default)]
    pub model: Option<SessionModel>,
    /// Left out or empty, a new bot gets a folder of its own in the data
    /// folder, and an edited one keeps its folder.
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub approval_mode: ApprovalMode,
    /// Left out, `ingenious`.
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub connected_apps: Vec<String>,
}

/// An engine a bot can run on (`GET /api/bots/engines`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BotEngine {
    pub id: String,
    pub name: String,
    /// False when the engine cannot run on this machine.
    pub available: bool,
}
