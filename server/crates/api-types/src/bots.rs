//! Bots (PRD 2.0 §9): local-first AI teammates (#518).

use std::collections::BTreeMap;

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
    /// Where the bot's commands run (#532): `container`, a Docker
    /// container that sleeps when idle, or `host`, this computer.
    #[serde(default = "container")]
    pub computer: String,
    /// The container's image; `None` uses the default one.
    #[serde(default)]
    pub computer_image: Option<String>,
}

fn container() -> String {
    "container".to_owned()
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
    /// `container` or `host` (#532). Left out, a new bot gets a container
    /// and an edited one keeps what it has. A bot on a CLI engine must use
    /// `host`, since the tool runs on this computer.
    #[serde(default)]
    pub computer: Option<String>,
    /// The container's image, such as `rust:1.85`; empty uses the default
    /// one, and leaving it out of a change keeps it.
    #[serde(default)]
    pub computer_image: Option<String>,
    /// Needed to move a bot onto this computer: the person has seen the
    /// warning that it can then change anything their account can.
    #[serde(default)]
    pub host_ok: bool,
}

/// Where bots' computers can run (`GET /api/bots/computers`, #532).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BotComputers {
    /// Whether Docker answers here; without it a bot in a container cannot
    /// run commands, and never falls back to this computer.
    pub docker_available: bool,
    /// The image a container uses when the bot names none.
    pub default_image: String,
    /// Minutes a container sleeps after, with no command run in it.
    #[ts(type = "number")]
    pub idle_minutes: i64,
}

/// What a bot has learned (`GET /api/bots/{id}/memory`, #531): its profile
/// of the user and the memory entries its sessions saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BotMemory {
    /// What the bot knows about the user; its sessions are told it.
    pub profile: String,
    /// Entries the bot's sessions saved, newest first.
    pub entries: Vec<crate::MemoryEntry>,
}

/// Body of `PUT /api/bots/{id}/profile`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveBotProfile {
    pub profile: String,
}

/// One of a bot's sessions whose messages match a search
/// (`GET /api/bots/{id}/sessions/search?q=`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BotSessionMatch {
    pub session_id: String,
    pub title: String,
    /// The app path that opens it.
    pub path: String,
    /// The words around the best match.
    pub excerpt: Vec<crate::ExcerptPart>,
    #[ts(type = "number")]
    pub updated_at: i64,
}

/// An engine a bot can run on (`GET /api/bots/engines`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BotEngine {
    pub id: String,
    pub name: String,
    /// False when the engine cannot run on this machine.
    pub available: bool,
}

/// A responder rule (#521): a message that mentions `keyword` goes to
/// bot `bot_id`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ResponderRule {
    pub keyword: String,
    pub bot_id: String,
}

/// A bot channel (`GET /api/bot-channels`, PRD 2.0 §9, #521): a place such
/// as Work or Personal with its own transcript, instructions, folder,
/// roster and responder rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BotChannel {
    pub id: String,
    pub name: String,
    /// What every bot in the channel is told.
    pub instructions: String,
    /// The folder the channel's bots work in.
    pub folder: String,
    /// The bots in the channel, by id.
    pub roster: Vec<String>,
    /// Checked in order after an @mention; the first match answers.
    pub rules: Vec<ResponderRule>,
    /// The bot that answers when no mention or rule picks one; the first
    /// bot of the roster when `None`.
    pub default_bot: Option<String>,
    /// The bot answering now, if one is.
    pub answering: Option<String>,
    /// Whether bots take turns by themselves until one is done (#522).
    pub auto: bool,
    /// The most bot turns one message leads to, handoffs included.
    #[ts(type = "number")]
    pub turn_limit: i64,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
}

/// Body of `POST /api/bot-channels` and `PUT /api/bot-channels/{id}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveBotChannel {
    pub name: String,
    #[serde(default)]
    pub instructions: String,
    /// Left out or empty, a new channel gets a folder of its own in the
    /// data folder, and an edited one keeps its folder.
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub roster: Vec<String>,
    #[serde(default)]
    pub rules: Vec<ResponderRule>,
    #[serde(default)]
    pub default_bot: Option<String>,
    /// Auto mode (#522).
    #[serde(default)]
    pub auto: bool,
    /// The most bot turns one message leads to, from 1 to 20; 6 when left
    /// out.
    #[serde(default)]
    #[ts(type = "number | null")]
    pub turn_limit: Option<i64>,
}

/// A message in a channel's transcript
/// (`GET /api/bot-channels/{id}/messages`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BotChannelMessage {
    #[ts(type = "number")]
    pub id: i64,
    /// `user`, `bot` or `notice`.
    pub author: String,
    pub bot_id: Option<String>,
    /// The bot's name as it is now, for a bot's message.
    pub bot_name: Option<String>,
    pub text: String,
    /// The session the bot answered in, to follow or approve its work.
    pub session_id: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
}

/// Body of `POST /api/bot-channels/{id}/messages`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PostBotChannelMessage {
    pub text: String,
}

/// Body of `POST /api/bots/{id}/routines` (#523): a scheduled task that
/// delivers `prompt` into the bot's chat. It runs with the bot's model and
/// starts paused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateBotRoutine {
    pub name: String,
    pub prompt: String,
    pub rule: crate::ScheduleRule,
}

/// A messaging gateway (#527): a platform account, such as a Telegram bot
/// token, whose messages go to one bot. Each platform chat continues in
/// its own session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Gateway {
    pub id: String,
    /// `telegram`, `discord`, `slack`, `email`, `whatsapp` or `signal`.
    pub platform: String,
    pub name: String,
    pub bot_id: String,
    /// Reading and answering messages now.
    pub enabled: bool,
    /// The platform account the token belongs to, such as `@ada_bot`.
    pub account: String,
    /// The last problem reaching the platform, if any.
    pub status: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    /// Who may message the bot: `pairing` (unknown senders get a code to
    /// approve) or `allowlist` (only paired senders).
    pub access: String,
    /// Platform settings that are not secret, such as an email gateway's
    /// servers and address (#529), or the verify token a WhatsApp gateway
    /// made for Meta's webhook check (#530).
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
}

/// Body of `POST /api/gateways` and `PUT /api/gateways/{id}`. `token` is
/// needed to create one and kept unchanged when left out of a change; it
/// is never sent back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveGateway {
    /// `telegram`, `discord`, `slack`, `email`, `whatsapp` or `signal`;
    /// only read when creating. Signal needs no token.
    #[serde(default)]
    pub platform: Option<String>,
    pub name: String,
    pub bot_id: String,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub enabled: bool,
    /// `pairing` or `allowlist`; a new gateway starts with `pairing`, and
    /// leaving it out of a change keeps what it was.
    #[serde(default)]
    pub access: Option<String>,
    /// Slack's app-level token, for its live events, or the WhatsApp app's
    /// secret, which signs its webhook deliveries; kept unchanged when left
    /// out of a change.
    #[serde(default)]
    pub app_token: Option<String>,
    /// Platform settings that are not secret; left out of a change, they
    /// stay as they were. An email gateway needs `address`, `imap_host`
    /// and `smtp_host`, and may give `username`, `imap_port` and
    /// `smtp_port`. WhatsApp needs `phone_number_id`; Signal needs `number`
    /// and may give `service`, the signal-cli REST service's address.
    #[serde(default)]
    pub settings: Option<BTreeMap<String, String>>,
}

/// One platform chat a gateway answers, with the session it continues in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GatewayChat {
    pub chat: String,
    pub title: String,
    pub session_id: String,
    #[ts(type = "number")]
    pub last_at: i64,
}

/// A person allowed to message a gateway's bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GatewaySender {
    /// The platform's id for them.
    pub sender: String,
    pub name: String,
    #[ts(type = "number")]
    pub paired_at: i64,
}

/// A pairing code an unknown sender was given, waiting for approval: the
/// sender sees the same code in their chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GatewayPairing {
    pub sender: String,
    pub name: String,
    pub code: String,
    #[ts(type = "number")]
    pub created_at: i64,
}

/// One audited bot action (`GET /api/bots/{id}/audit`, #533).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BotAuditEntry {
    #[ts(type = "number")]
    pub id: i64,
    /// The session it happened in; `None` for a message sent outside.
    #[ts(type = "string | null")]
    pub session_id: Option<String>,
    /// `bot`, or `user` for an answer to an approval.
    pub actor: String,
    /// `tool_call`, `approval_requested`, `approval_approve`,
    /// `approval_deny`, `approval_always_allow` or `message_sent`.
    pub action: String,
    /// The tool, the command or file, or where a message went.
    pub target: String,
    /// The call's arguments or the message, shortened.
    pub detail: String,
    /// Unix milliseconds.
    #[ts(type = "number")]
    pub at: i64,
}
