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
    /// Running totals for each model, when the provider reports them
    /// (#557).
    #[serde(default)]
    pub models: Vec<UsageModel>,
    /// When the reading was taken, in milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub fetched_at: i64,
}

/// One model's usage as the provider counts it (#557). In a reading these
/// are running totals, like the reading's own requests and tokens; in a
/// [`UsagePeriod`] they are how much each total grew over the period.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageModel {
    /// The model's name as the provider gives it.
    pub model: String,
    #[ts(type = "number | null")]
    pub requests: Option<u64>,
    #[ts(type = "number | null")]
    pub tokens: Option<u64>,
    /// Money spent on the model, in [`UsageModel::currency`].
    pub spent: Option<f64>,
    /// An ISO 4217 code such as `USD`, or `credits`.
    pub currency: Option<String>,
}

/// One account on the Usage page (#555): its newest reading, if any, and
/// how polling it stands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageAccount {
    /// The usage provider's id, such as `openrouter`.
    pub provider: String,
    /// The provider's name, shown to the user.
    pub provider_name: String,
    pub kind: UsageProviderKind,
    /// Which of the provider's accounts this is.
    pub account: String,
    /// True when the provider has a key, so the host asks it.
    pub configured: bool,
    /// The newest reading, if one was taken.
    pub report: Option<UsageReport>,
    /// Why the last request failed, if it did.
    pub last_error: Option<String>,
    /// When the host asks again, in milliseconds since the Unix epoch.
    #[ts(type = "number | null")]
    pub next_poll_at: Option<i64>,
}

/// A stretch of history on the Usage page (#557).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsagePeriodKind {
    Today,
    Yesterday,
    /// The last seven days, today included.
    Week,
    /// The last thirty days, today included.
    Month,
}

/// How an amount moved over a period: its value in the reading just
/// before the period and in the period's last reading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageBalanceChange {
    /// The balance's stable id, as in [`UsageBalance::label`].
    pub label: String,
    pub currency: String,
    pub start: f64,
    pub end: f64,
}

/// One account's usage over one period, worked out from stored readings
/// only: each figure is the difference between two numbers the provider
/// reported.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsagePeriod {
    pub kind: UsagePeriodKind,
    /// Where the period starts, in milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub from: i64,
    /// Where the period ends, in milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub to: i64,
    /// How many readings were taken in the period.
    pub readings: u32,
    /// False when the stored readings start after the period does, so the
    /// figures cover only part of it.
    pub complete: bool,
    /// How many more requests the provider counted.
    #[ts(type = "number | null")]
    pub requests: Option<u64>,
    /// How many more tokens the provider counted.
    #[ts(type = "number | null")]
    pub tokens: Option<u64>,
    pub balances: Vec<UsageBalanceChange>,
    /// What each model added over the period, largest spend first.
    pub models: Vec<UsageModel>,
}

/// One day of an account's trend (#557).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageDay {
    /// The day in the host's time zone, as `YYYY-MM-DD`.
    pub date: String,
    /// Where the day starts, in milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub from: i64,
    /// How many readings were taken that day.
    pub readings: u32,
    /// Each meter's highest reading that day.
    pub meters: Vec<UsageMeter>,
    /// Each balance as the day's last reading had it.
    pub balances: Vec<UsageBalance>,
    #[ts(type = "number | null")]
    pub requests: Option<u64>,
    #[ts(type = "number | null")]
    pub tokens: Option<u64>,
}

/// One account's history: the four periods and the last thirty days,
/// oldest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageHistory {
    pub provider: String,
    /// The provider's name, shown to the user.
    pub provider_name: String,
    pub account: String,
    pub periods: Vec<UsagePeriod>,
    pub days: Vec<UsageDay>,
}

/// How fast a meter is filling, and whether its reset has been seen (#558).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsagePace {
    /// The meter's stable id, as in [`UsageMeter::label`].
    pub label: String,
    /// Percent used in the newest reading.
    pub percent: f64,
    /// When the provider says the meter resets.
    #[ts(type = "number | null")]
    pub resets_at: Option<i64>,
    /// Percentage points used per hour over the last few hours of
    /// readings, when there are enough of them.
    pub per_hour: Option<f64>,
    /// When the meter reaches 100 percent if it keeps filling at
    /// `per_hour`. This is the one projection the Usage page shows; it is
    /// worked out from provider-reported readings.
    #[ts(type = "number | null")]
    pub runs_out_at: Option<i64>,
    /// True when, at this pace, the meter fills before it resets.
    pub burning: bool,
    /// True when the reset time has passed and no reading has shown the
    /// reset yet.
    pub reset_due: bool,
    /// When a reading last showed the meter reset, within the last day.
    #[ts(type = "number | null")]
    pub reset_seen_at: Option<i64>,
}

/// One account on the priority board (#558): its meters, the most pressing
/// first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageBoardRow {
    pub provider: String,
    /// The provider's name, shown to the user.
    pub provider_name: String,
    pub account: String,
    pub meters: Vec<UsagePace>,
}

/// What happens to agents once a spend cap is reached (#559).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BudgetAction {
    /// New agent turns are refused until the cap's period resets.
    #[default]
    Pause,
    /// New agent turns may run only on local or free models.
    FreeModelsOnly,
}

/// Spend caps in US dollars, by period; `None` leaves a period uncapped.
/// Spend is what Ingenious estimates agent turns cost at each model's
/// prices, so steps on a model with unknown prices add nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct BudgetCaps {
    #[serde(default)]
    pub daily: Option<f64>,
    #[serde(default)]
    pub weekly: Option<f64>,
    #[serde(default)]
    pub monthly: Option<f64>,
    /// The percent of a cap at which a warning appears.
    #[serde(default = "BudgetCaps::default_warn")]
    pub warn_percent: u8,
    #[serde(default)]
    pub at_cap: BudgetAction,
}

impl BudgetCaps {
    pub const DEFAULT_WARN: u8 = 80;

    fn default_warn() -> u8 {
        Self::DEFAULT_WARN
    }
}

impl Default for BudgetCaps {
    fn default() -> Self {
        Self {
            daily: None,
            weekly: None,
            monthly: None,
            warn_percent: Self::DEFAULT_WARN,
            at_cap: BudgetAction::Pause,
        }
    }
}

/// A spend cap's period: a calendar day, a week from Monday, or a month,
/// in the host's time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BudgetPeriod {
    Day,
    Week,
    Month,
}

/// How close spend is to a cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BudgetLevel {
    Under,
    /// At or past the warning percent.
    Near,
    /// At or past the cap.
    Reached,
}

/// One capped period's spend so far.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct BudgetLine {
    pub period: BudgetPeriod,
    /// US dollars.
    pub cap: f64,
    /// US dollars spent since `from`.
    pub spent: f64,
    /// Milliseconds since the Unix epoch: when the period started.
    #[ts(type = "number")]
    pub from: i64,
    /// Milliseconds since the Unix epoch: when it resets.
    #[ts(type = "number")]
    pub until: i64,
    pub level: BudgetLevel,
}

/// The caps and each capped period's spend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct BudgetStatus {
    pub caps: BudgetCaps,
    pub lines: Vec<BudgetLine>,
    /// The cap that holds agents now, if any.
    pub reached: Option<BudgetPeriod>,
}

/// Total and free bytes of one kind of memory (#560).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MemoryAmount {
    #[ts(type = "number")]
    pub total: u64,
    /// Bytes free for a new process, page cache that can be dropped
    /// included.
    #[ts(type = "number")]
    pub available: u64,
}

/// One GPU's memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GpuMemory {
    pub name: String,
    pub memory: MemoryAmount,
    /// True when the GPU shares system memory, as on Apple silicon, so its
    /// memory is the RAM shown beside it, not more.
    pub shared: bool,
}

/// An installed local model and whether a run of it should fit in memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LocalModelFit {
    pub model: String,
    /// The model file's size in bytes.
    #[ts(type = "number")]
    pub size: u64,
    /// About how many bytes a run needs: the file plus room for its context.
    #[ts(type = "number")]
    pub needs: u64,
    /// True while the runtime holds it in memory already.
    pub loaded: bool,
    pub fits: bool,
}

/// A local model runtime, such as Ollama, and its models.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LocalRuntime {
    pub provider: String,
    pub name: String,
    /// False when it did not answer; its models are then unknown.
    pub reachable: bool,
    pub models: Vec<LocalModelFit>,
}

/// This computer's memory and its local model runtimes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LocalMemory {
    /// `None` where the host cannot read it.
    pub ram: Option<MemoryAmount>,
    /// Empty without a GPU the host can read.
    pub gpus: Vec<GpuMemory>,
    pub runtimes: Vec<LocalRuntime>,
    /// Milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub read_at: i64,
}
