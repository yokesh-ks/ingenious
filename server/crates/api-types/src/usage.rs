//! Usage that AI providers report about the developer's accounts (PRD 2.0
//! §14, #554). Every number here is one the provider reported; Ingenious
//! makes no estimates.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What kind of account a usage provider reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsageProviderKind {
    /// An API key whose spend and limit the provider reports.
    ApiKey,
    /// A prepaid account whose remaining credits the provider reports.
    Credits,
    /// A subscription plan whose percent-used meters the provider reports.
    Subscription,
}

/// A percent-used meter, such as a plan's five-hour window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageMeter {
    /// What the meter measures, as a stable id the views name (such as
    /// `key_limit`); a view shows an id it does not know as it is.
    pub label: String,
    /// Percent used, from 0 to 100 (or more when over the limit).
    pub percent: f64,
    /// When the meter resets, in milliseconds since the Unix epoch.
    #[ts(type = "number | null")]
    pub resets_at: Option<i64>,
}

/// An amount of money or credits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageBalance {
    /// What the amount is, as a stable id the views name (such as
    /// `spent` or `balance`).
    pub label: String,
    pub amount: f64,
    /// An ISO 4217 code such as `USD`, or `credits`.
    pub currency: String,
}

/// One reading of an account's usage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageReport {
    /// The usage provider's id, such as `openrouter`.
    pub provider: String,
    /// Which of the provider's accounts this is.
    pub account: String,
    pub meters: Vec<UsageMeter>,
    pub balances: Vec<UsageBalance>,
    /// Requests the provider counted, when it reports them.
    #[ts(type = "number | null")]
    pub requests: Option<u64>,
    /// Tokens the provider counted, when it reports them.
    #[ts(type = "number | null")]
    pub tokens: Option<u64>,
    /// When the reading was taken, in milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub fetched_at: i64,
}
