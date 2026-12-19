//! Usage providers (PRD 2.0 §14, #554): each one knows how to ask an AI
//! provider about an account's usage and how to read the answer. The host
//! makes the request; this module only builds it and reads the reply, so
//! the parsing is tested against recorded answers. Only numbers the
//! provider reported are kept (the PRD's honesty rule).

use std::sync::Arc;
use std::time::Duration;

use api_types::{UsageBalance, UsageMeter, UsageProviderKind, UsageReport};
use db::usage::{self as store, UsageRow};
use db::DbError;
use serde::Deserialize;
use sqlx::SqlitePool;

/// How often an account that answered is asked again.
pub const POLL_EVERY: Duration = Duration::from_secs(5 * 60);
/// The first wait after a failed request; each further failure doubles it.
pub const FIRST_RETRY: Duration = Duration::from_secs(60);
/// The longest wait after failures.
pub const LONGEST_RETRY: Duration = Duration::from_secs(60 * 60);

/// Why a provider's usage could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UsageError {
    /// The provider turned the key down.
    #[error("the provider rejected the key")]
    Rejected,
    /// The provider answered with another error status.
    #[error("the provider answered {0}")]
    Status(u16),
    /// The request did not reach the provider.
    #[error("could not reach the provider: {0}")]
    Unreachable(String),
    /// The host would not send the request.
    #[error("the request was not sent: {0}")]
    Refused(String),
    /// The answer was not what the provider documents.
    #[error("the provider's answer could not be read: {0}")]
    Unreadable(String),
}

/// A request for a provider's usage, which the host sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
}

/// One source of usage numbers.
pub trait UsageProvider: Send + Sync {
    /// A stable id, such as `openrouter`.
    fn id(&self) -> &str;
    /// The provider's name, shown to the user.
    fn name(&self) -> &str;
    fn kind(&self) -> UsageProviderKind;
    /// The model provider whose saved key this provider uses.
    fn key_provider(&self) -> &str;
    /// Where requests go unless the user changed the model provider's.
    fn default_base_url(&self) -> &str;
    /// The package that brought it, for one that is not built in.
    fn package(&self) -> Option<&str> {
        None
    }
    /// The request for `key`'s usage, at `base_url`.
    fn request(&self, base_url: &str, key: &str) -> UsageRequest;
    /// Reads a successful answer about `account`, taken at `now`.
    fn parse(&self, account: &str, body: &str, now: i64) -> Result<UsageReport, UsageError>;
}

/// Turns an HTTP status that is not a success into an error.
pub fn status_error(status: u16) -> UsageError {
    match status {
        401 | 403 => UsageError::Rejected,
        other => UsageError::Status(other),
    }
}

fn bearer(key: &str) -> Vec<(String, String)> {
    vec![("Authorization".into(), format!("Bearer {key}"))]
}

fn unreadable(err: impl std::fmt::Display) -> UsageError {
    UsageError::Unreadable(err.to_string())
}

fn join(base_url: &str, path: &str) -> String {
    format!("{}/{path}", base_url.trim_end_matches('/'))
}

/// An API key's spend and limit as OpenRouter reports them.
pub struct OpenRouterKey;

#[derive(Deserialize)]
struct OpenRouterKeyAnswer {
    data: OpenRouterKeyData,
}

#[derive(Deserialize)]
struct OpenRouterKeyData {
    usage: f64,
    limit: Option<f64>,
    limit_remaining: Option<f64>,
    usage_daily: Option<f64>,
    usage_weekly: Option<f64>,
    usage_monthly: Option<f64>,
}

impl UsageProvider for OpenRouterKey {
    fn id(&self) -> &'static str {
        "openrouter"
    }
    fn name(&self) -> &'static str {
        "OpenRouter"
    }
    fn kind(&self) -> UsageProviderKind {
        UsageProviderKind::ApiKey
    }
    fn key_provider(&self) -> &'static str {
        "openrouter"
    }
    fn default_base_url(&self) -> &'static str {
        "https://openrouter.ai/api/v1"
    }
    fn request(&self, base_url: &str, key: &str) -> UsageRequest {
        UsageRequest {
            url: join(base_url, "key"),
            headers: bearer(key),
        }
    }
    fn parse(&self, account: &str, body: &str, now: i64) -> Result<UsageReport, UsageError> {
        let answer: OpenRouterKeyAnswer = serde_json::from_str(body).map_err(unreadable)?;
        let data = answer.data;
        let usd = |label: &str, amount: f64| UsageBalance {
            label: label.into(),
            amount,
            currency: "USD".into(),
        };
        let mut balances = vec![usd("spent", data.usage)];
        for (label, amount) in [
            ("spent_today", data.usage_daily),
            ("spent_this_week", data.usage_weekly),
            ("spent_this_month", data.usage_monthly),
            ("remaining", data.limit_remaining),
        ] {
            if let Some(amount) = amount {
                balances.push(usd(label, amount));
            }
        }
        // The share of the key's limit used is the provider's own two
        // numbers set side by side, not an estimate.
        let meters = match (data.limit, data.limit_remaining) {
            (Some(limit), Some(remaining)) if limit > 0.0 => vec![UsageMeter {
                label: "key_limit".into(),
                percent: (limit - remaining) / limit * 100.0,
                resets_at: None,
            }],
            _ => Vec::new(),
        };
        Ok(UsageReport {
            provider: self.id().into(),
            account: account.into(),
            meters,
            balances,
            requests: None,
            tokens: None,
            models: Vec::new(),
            fetched_at: now,
        })
    }
}

/// A prepaid balance as DeepSeek reports it.
pub struct DeepSeekBalance;

#[derive(Deserialize)]
struct DeepSeekAnswer {
    balance_infos: Vec<DeepSeekBalanceInfo>,
}

#[derive(Deserialize)]
struct DeepSeekBalanceInfo {
    currency: String,
    total_balance: String,
    granted_balance: Option<String>,
    topped_up_balance: Option<String>,
}

fn amount(text: &str) -> Result<f64, UsageError> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| unreadable(format!("{text:?} is not an amount")))
}

impl UsageProvider for DeepSeekBalance {
    fn id(&self) -> &'static str {
        "deepseek"
    }
    fn name(&self) -> &'static str {
        "DeepSeek"
    }
    fn kind(&self) -> UsageProviderKind {
        UsageProviderKind::Credits
    }
    fn key_provider(&self) -> &'static str {
        "deepseek"
    }
    fn default_base_url(&self) -> &'static str {
        "https://api.deepseek.com"
    }
    fn request(&self, base_url: &str, key: &str) -> UsageRequest {
        UsageRequest {
            url: join(base_url, "user/balance"),
            headers: bearer(key),
        }
    }
    fn parse(&self, account: &str, body: &str, now: i64) -> Result<UsageReport, UsageError> {
        let answer: DeepSeekAnswer = serde_json::from_str(body).map_err(unreadable)?;
        let mut balances = Vec::new();
        for info in answer.balance_infos {
            let currency = info.currency.trim().to_uppercase();
            balances.push(UsageBalance {
                label: "balance".into(),
                amount: amount(&info.total_balance)?,
                currency: currency.clone(),
            });
            for (label, text) in [
                ("granted", info.granted_balance),
                ("topped_up", info.topped_up_balance),
            ] {
                if let Some(text) = text {
                    balances.push(UsageBalance {
                        label: label.into(),
                        amount: amount(&text)?,
                        currency: currency.clone(),
                    });
                }
            }
        }
        Ok(UsageReport {
            provider: self.id().into(),
            account: account.into(),
            meters: Vec::new(),
            balances,
            requests: None,
            tokens: None,
            models: Vec::new(),
            fetched_at: now,
        })
    }
}

/// Every usage provider that ships with Ingenious.
pub fn providers() -> Vec<Arc<dyn UsageProvider>> {
    vec![Arc::new(OpenRouterKey), Arc::new(DeepSeekBalance)]
}

/// How long to wait before asking again, after `failures` failed requests
/// in a row: [`POLL_EVERY`] after a success, then [`FIRST_RETRY`] doubling
/// up to [`LONGEST_RETRY`].
pub fn next_wait(failures: u32) -> Duration {
    if failures == 0 {
        return POLL_EVERY;
    }
    let doublings = failures.saturating_sub(1).min(16);
    FIRST_RETRY
        .saturating_mul(1u32 << doublings)
        .min(LONGEST_RETRY)
}

/// Stores a reading.
pub async fn record(pool: &SqlitePool, report: &UsageReport) -> Result<(), DbError> {
    store::insert(
        pool,
        &UsageRow {
            provider: report.provider.clone(),
            account: report.account.clone(),
            fetched_at: report.fetched_at,
            report: serde_json::to_string(report).expect("a usage report is plain data"),
        },
    )
    .await
}

fn read(rows: Vec<UsageRow>) -> Vec<UsageReport> {
    rows.into_iter()
        .filter_map(|row| match serde_json::from_str::<UsageReport>(&row.report) {
            Ok(report) => Some(report),
            Err(err) => {
                tracing::warn!(%err, provider = %row.provider, "skipping an unreadable usage reading");
                None
            }
        })
        .collect()
}

/// The newest reading of each account.
pub async fn latest(pool: &SqlitePool) -> Result<Vec<UsageReport>, DbError> {
    Ok(read(store::latest(pool).await?))
}

/// The last reading of each account taken before `before`.
pub async fn last_before(pool: &SqlitePool, before: i64) -> Result<Vec<UsageReport>, DbError> {
    Ok(read(store::last_before(pool, before).await?))
}

/// Every reading taken at or after `since`, oldest first.
pub async fn since(pool: &SqlitePool, since: i64) -> Result<Vec<UsageReport>, DbError> {
    Ok(read(store::since(pool, since).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPENROUTER: &str = include_str!("../tests/fixtures/usage/openrouter_key.json");
    const OPENROUTER_UNLIMITED: &str =
        include_str!("../tests/fixtures/usage/openrouter_key_unlimited.json");
    const DEEPSEEK: &str = include_str!("../tests/fixtures/usage/deepseek_balance.json");

    fn balance(report: &UsageReport, label: &str, currency: &str) -> Option<f64> {
        report
            .balances
            .iter()
            .find(|b| b.label == label && b.currency == currency)
            .map(|b| b.amount)
    }

    #[test]
    fn an_openrouter_key_reports_spend_and_its_limit() {
        let report = OpenRouterKey.parse("default", OPENROUTER, 7).unwrap();
        assert_eq!(report.provider, "openrouter");
        assert_eq!(report.account, "default");
        assert_eq!(report.fetched_at, 7);
        assert_eq!(balance(&report, "spent", "USD"), Some(112.25));
        assert_eq!(balance(&report, "spent_today", "USD"), Some(1.5));
        assert_eq!(balance(&report, "spent_this_month", "USD"), Some(12.5));
        assert_eq!(balance(&report, "remaining", "USD"), Some(37.5));
        assert_eq!(report.meters.len(), 1);
        assert_eq!(report.meters[0].label, "key_limit");
        assert!((report.meters[0].percent - 25.0).abs() < 1e-9);
        assert_eq!(report.requests, None);
        assert_eq!(report.tokens, None);
    }

    #[test]
    fn an_unlimited_key_has_no_meter_and_no_made_up_numbers() {
        let report = OpenRouterKey
            .parse("default", OPENROUTER_UNLIMITED, 1)
            .unwrap();
        assert!(report.meters.is_empty());
        let labels: Vec<_> = report.balances.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["spent"]);
    }

    #[test]
    fn a_deepseek_account_reports_each_currencys_balance() {
        let report = DeepSeekBalance.parse("default", DEEPSEEK, 3).unwrap();
        assert_eq!(balance(&report, "balance", "CNY"), Some(110.0));
        assert_eq!(balance(&report, "granted", "CNY"), Some(10.0));
        assert_eq!(balance(&report, "topped_up", "CNY"), Some(100.0));
        assert_eq!(balance(&report, "balance", "USD"), Some(4.2));
        assert!(report.meters.is_empty());
    }

    #[test]
    fn an_answer_that_is_not_the_documented_shape_is_refused() {
        assert!(matches!(
            OpenRouterKey.parse("a", "{\"error\":1}", 0),
            Err(UsageError::Unreadable(_))
        ));
        let odd = r#"{"balance_infos":[{"currency":"USD","total_balance":"lots"}]}"#;
        assert!(matches!(
            DeepSeekBalance.parse("a", odd, 0),
            Err(UsageError::Unreadable(_))
        ));
    }

    #[test]
    fn requests_carry_the_key_to_the_usage_endpoint() {
        let request = OpenRouterKey.request("https://openrouter.ai/api/v1/", "k1");
        assert_eq!(request.url, "https://openrouter.ai/api/v1/key");
        assert_eq!(
            request.headers,
            [("Authorization".to_string(), "Bearer k1".to_string())]
        );
        let request = DeepSeekBalance.request("https://api.deepseek.com", "k2");
        assert_eq!(request.url, "https://api.deepseek.com/user/balance");
    }

    #[test]
    fn a_rejected_key_is_told_from_other_failures() {
        assert_eq!(status_error(401), UsageError::Rejected);
        assert_eq!(status_error(403), UsageError::Rejected);
        assert_eq!(status_error(500), UsageError::Status(500));
    }

    #[test]
    fn failures_back_off_doubling_up_to_an_hour() {
        assert_eq!(next_wait(0), POLL_EVERY);
        assert_eq!(next_wait(1), Duration::from_secs(60));
        assert_eq!(next_wait(2), Duration::from_secs(120));
        assert_eq!(next_wait(4), Duration::from_secs(480));
        assert_eq!(next_wait(7), LONGEST_RETRY);
        assert_eq!(next_wait(u32::MAX), LONGEST_RETRY);
    }

    #[tokio::test]
    async fn readings_are_stored_and_the_newest_of_each_account_is_read_back() {
        let pool = db::connect(":memory:").await.unwrap();
        let first = OpenRouterKey.parse("default", OPENROUTER, 10).unwrap();
        let newer = OpenRouterKey
            .parse("default", OPENROUTER_UNLIMITED, 20)
            .unwrap();
        let other = DeepSeekBalance.parse("default", DEEPSEEK, 15).unwrap();
        for report in [&first, &newer, &other] {
            record(&pool, report).await.unwrap();
        }
        let latest = latest(&pool).await.unwrap();
        assert_eq!(latest, vec![other.clone(), newer.clone()]);
        let recent = since(&pool, 15).await.unwrap();
        assert_eq!(recent, vec![other.clone(), newer]);
        assert_eq!(last_before(&pool, 20).await.unwrap(), vec![other, first]);
        assert!(last_before(&pool, 10).await.unwrap().is_empty());
    }

    #[test]
    fn a_reading_stored_before_models_were_kept_still_reads() {
        let old = r#"{"provider":"openrouter","account":"default","meters":[],
            "balances":[],"requests":null,"tokens":null,"fetched_at":5}"#;
        let report: UsageReport = serde_json::from_str(old).unwrap();
        assert!(report.models.is_empty());
    }
}
