//! Model Statistics (PRD 2.0 §7, #477): each model's calls, tokens and
//! time over the last 7 or 30 days.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One model's calls in the period.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelStat {
    pub provider: String,
    pub model: String,
    /// Whether it runs on this computer, through Ollama.
    pub local: bool,
    #[ts(type = "number")]
    pub calls: u64,
    #[ts(type = "number")]
    pub input: u64,
    #[ts(type = "number")]
    pub output: u64,
    #[ts(type = "number")]
    pub cache_read: u64,
    #[ts(type = "number")]
    pub cache_write: u64,
    /// Mean step start to the settled reply, over the calls that measured it.
    #[ts(type = "number | null")]
    pub avg_latency_ms: Option<u64>,
    /// Mean step start to the first streamed token.
    #[ts(type = "number | null")]
    pub avg_first_token_ms: Option<u64>,
}

/// `GET /api/stats/models?days=7|30`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelStats {
    pub days: u32,
    pub models: Vec<ModelStat>,
}
