//! Model Statistics (PRD 2.0 §7, #477): each model's calls, tokens and
//! time over the last 7 or 30 days.

use serde::{Deserialize, Serialize};

/// One model's calls in the period.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelStat {
    pub provider: String,
    pub model: String,
    /// Whether it runs on this computer, through Ollama.
    pub local: bool,
    pub calls: u64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    /// Mean step start to the settled reply, over the calls that measured it.
    pub avg_latency_ms: Option<u64>,
    /// Mean step start to the first streamed token.
    pub avg_first_token_ms: Option<u64>,
}

/// `GET /api/stats/models?days=7|30`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelStats {
    pub days: u32,
    pub models: Vec<ModelStat>,
}
