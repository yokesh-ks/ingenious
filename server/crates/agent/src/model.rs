//! The provider-neutral model interface the agent loop talks to (PRD §6.1
//! Models: providers plug in through adapters).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc;

use crate::tools::ToolSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

/// One block of a message. Thinking blocks are kept so they can be sent
/// back unchanged with the tool results that follow them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    Text {
        text: String,
    },
    Thinking {
        thinking: String,
        signature: String,
    },
    RedactedThinking {
        data: String,
    },
    ToolUse {
        id: String,
        name: String,
        input: Value,
    },
    ToolResult {
        tool_use_id: String,
        content: String,
        is_error: bool,
    },
    /// An image the user attached (PRD §6.1 Image input). Its shape is the
    /// one the Anthropic API reads, so it is sent unchanged there.
    Image {
        source: ImageSource,
    },
}

/// Where an image block's bytes are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ImageSource {
    /// Inline, base64-encoded.
    Base64 { media_type: String, data: String },
}

impl ImageSource {
    /// The image as a `data:` URL, as OpenAI-style APIs take it.
    pub fn data_url(&self) -> String {
        match self {
            Self::Base64 { media_type, data } => format!("data:{media_type};base64,{data}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: Role,
    pub content: Vec<ContentBlock>,
}

impl ChatMessage {
    pub fn user(content: Vec<ContentBlock>) -> Self {
        Self {
            role: Role::User,
            content,
        }
    }

    pub fn assistant(content: Vec<ContentBlock>) -> Self {
        Self {
            role: Role::Assistant,
            content,
        }
    }

    pub fn user_text(text: impl Into<String>) -> Self {
        Self::user(vec![ContentBlock::Text { text: text.into() }])
    }

    pub fn assistant_text(text: impl Into<String>) -> Self {
        Self::assistant(vec![ContentBlock::Text { text: text.into() }])
    }
}

#[derive(Debug, Clone)]
pub struct ModelRequest {
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<ToolSpec>,
    /// Instructions sent ahead of the conversation, such as the project's
    /// `AGENTS.md`.
    pub system: Option<String>,
    /// How hard the model should think; the provider's default when `None`.
    pub effort: Option<api_types::ReasoningEffort>,
    /// A cap on the reply's length; the provider adapter's own when `None`.
    pub max_tokens: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModelEvent {
    /// A piece of the assistant's reply, forwarded as soon as it arrives.
    TextDelta(String),
    /// A piece of the model's reasoning, as it arrives.
    ReasoningDelta(String),
    /// Part of a tool call arrived. Carries nothing: it only marks when
    /// the reply started, for first-token timing.
    ToolCallDelta,
    /// The tokens the reply used, normalized across providers (ADR 0012);
    /// sent once, before `Message`, by providers that report it.
    Usage(api_types::Usage),
    /// The complete assistant message, sent once at the end of the reply.
    /// A provider that never sends it is treated as replying with the text
    /// deltas alone.
    Message(Vec<ContentBlock>),
    /// A local model's request waits its turn (issue #478): `Some(n)` is
    /// its place in line, 1 when next; `None` means it started after
    /// waiting. Only local providers send it, before any other event.
    Queued(Option<u32>),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    #[error("{provider} has no API key; add one in Settings")]
    MissingApiKey { provider: String },
    #[error("model request failed: {0}")]
    Request(String),
    #[error("model API returned {status}: {message}")]
    Api { status: u16, message: String },
    #[error("model stream error: {0}")]
    Stream(String),
    #[error("the model declined to respond")]
    Refusal,
    #[error("unknown model provider: {0}")]
    UnknownProvider(String),
    #[error("{provider} has no model {model}")]
    UnknownModel { provider: String, model: String },
    #[error("no model provider is configured; add an API key in Settings")]
    NoProvider,
}

/// A model provider. `stream` returns at once; events arrive on the
/// receiver as the provider emits them and the channel closes when the
/// reply is complete.
pub trait ModelClient: Send + Sync {
    fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>>;
}
