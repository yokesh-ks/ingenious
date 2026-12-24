//! Talking to a bot by voice (PRD 2.0 §9, #535): the speech provider that
//! turns speech into text and replies into speech.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The speech provider (`GET /api/speech`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SpeechSettings {
    /// `openai`, `custom`, or `None` when voice is not set up.
    pub provider: Option<String>,
    /// The provider's name as the app shows it.
    pub name: Option<String>,
    /// A custom provider's OpenAI-compatible address, such as
    /// `http://127.0.0.1:8000/v1`.
    pub base_url: String,
    pub transcribe_model: String,
    pub speak_model: String,
    pub voice: String,
    /// Whether the provider has a key to use: OpenAI's saved key, or a
    /// custom provider's own.
    pub key_saved: bool,
}

/// `PUT /api/speech`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveSpeechSettings {
    pub provider: Option<String>,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub transcribe_model: String,
    #[serde(default)]
    pub speak_model: String,
    #[serde(default)]
    pub voice: String,
    /// A custom provider's key; `None` keeps the saved one, empty removes
    /// it.
    #[serde(default)]
    pub key: Option<String>,
}

/// What speech was heard as (`PUT /api/speech/transcribe`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SpeechText {
    pub text: String,
}

/// A spoken turn with a bot (`PUT /api/bots/{id}/voice`): what was heard,
/// sent to the bot, and its reply, to be spoken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BotVoiceReply {
    pub heard: String,
    pub reply: String,
    /// The speech provider's name.
    pub provider: String,
    /// The reply spoken, as base64 MP3, when speaking was asked for.
    pub audio: Option<String>,
    /// Why the reply could not be spoken, when it was asked for.
    pub speak_error: Option<String>,
}
