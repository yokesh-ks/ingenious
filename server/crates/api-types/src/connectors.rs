//! Apps connected for bots (PRD 2.0 §9, §15, #534).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// An app that can be connected (`GET /api/connectors`), with how it
/// stands now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Connector {
    /// The app's id, as a bot's connected apps list it.
    pub id: String,
    pub name: String,
    /// Where to make the OAuth app whose client id and secret it needs.
    pub setup_url: String,
    /// The address to give that OAuth app as its redirect (callback) URL.
    pub redirect_uri: String,
    /// Whether it can also be connected with a personal access token.
    pub takes_key: bool,
    /// Whether the OAuth app's client id and secret are saved.
    pub client_saved: bool,
    /// Whether it is connected now.
    pub connected: bool,
    /// How it was connected: `oauth` or `key`.
    pub auth: Option<String>,
    /// The account it acts as, when the app said.
    pub account: Option<String>,
    /// Asks before each of its actions, in every approval mode.
    pub ask_every_time: bool,
    #[ts(type = "number | null")]
    pub connected_at: Option<i64>,
    /// What a bot can do with it, each a tool.
    pub actions: Vec<ConnectorAction>,
}

/// One thing a bot can do with a connected app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConnectorAction {
    pub name: String,
    pub description: String,
}

/// `PUT /api/connectors/{id}/client`: the OAuth app's client id and secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveConnectorClient {
    pub client_id: String,
    pub client_secret: String,
}

/// `POST /api/connectors/{id}/key`: a personal access token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConnectorKey {
    pub token: String,
}

/// `POST /api/connectors/{id}/authorize`: the page to open to sign in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConnectorAuthorize {
    pub url: String,
}

/// `PUT /api/connectors/{id}/settings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConnectorSettings {
    pub ask_every_time: bool,
}
