//! Polls usage providers in the background (PRD 2.0 §14, #554). Each
//! provider whose model provider has a key is asked every few minutes;
//! after a failure the wait doubles, up to an hour. Readings are stored as
//! the provider reported them.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use services::usage::{self, UsageError, UsageProvider};

use crate::state::AppState;

/// How often the poller looks for an account that is due.
const TICK: Duration = Duration::from_secs(30);
/// How long a request may take.
const TIMEOUT: Duration = Duration::from_secs(20);
/// Readings older than this are removed.
const KEEP_MS: i64 = 400 * 24 * 60 * 60 * 1000;

/// Where one account's polling stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountStatus {
    /// Failed requests in a row.
    pub failures: u32,
    /// Why the last request failed, if it did.
    pub last_error: Option<String>,
    /// When the account is next asked, in milliseconds since the epoch.
    pub next_at: i64,
}

/// The usage providers, and where each account's polling stands.
pub struct Usage {
    providers: Vec<Arc<dyn UsageProvider>>,
    /// Base URLs used in place of the providers' own (tests point these at
    /// a local server).
    base_urls: BTreeMap<String, String>,
    status: Mutex<BTreeMap<String, AccountStatus>>,
    client: reqwest::Client,
}

/// The account every provider's single key is read as, until a provider
/// can have several (#556).
pub const DEFAULT_ACCOUNT: &str = "default";

impl Usage {
    pub fn new(providers: Vec<Arc<dyn UsageProvider>>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("an HTTP client");
        Self {
            providers,
            base_urls: BTreeMap::new(),
            status: Mutex::new(BTreeMap::new()),
            client,
        }
    }

    #[cfg(test)]
    fn with_base_url(mut self, provider: &str, base_url: &str) -> Self {
        self.base_urls.insert(provider.into(), base_url.into());
        self
    }

    /// Where polling of `provider` stands, if it was ever asked.
    pub fn status(&self, provider: &str) -> Option<AccountStatus> {
        self.status.lock().unwrap().get(provider).cloned()
    }

    async fn fetch(
        &self,
        provider: &dyn UsageProvider,
        key: &str,
        now: i64,
    ) -> Result<api_types::UsageReport, UsageError> {
        let base = self
            .base_urls
            .get(provider.id())
            .map(String::as_str)
            .unwrap_or(provider.default_base_url());
        let request = provider.request(base, key);
        let mut call = self.client.get(&request.url);
        for (name, value) in &request.headers {
            call = call.header(name, value);
        }
        let answer = call
            .send()
            .await
            .map_err(|e| UsageError::Unreachable(e.without_url().to_string()))?;
        let status = answer.status();
        if !status.is_success() {
            return Err(usage::status_error(status.as_u16()));
        }
        let body = answer
            .text()
            .await
            .map_err(|e| UsageError::Unreachable(e.without_url().to_string()))?;
        provider.parse(DEFAULT_ACCOUNT, &body, now)
    }

    /// Asks every provider that has a key and is due; how many readings
    /// were stored.
    pub async fn poll_due(&self, state: &AppState, now: i64) -> usize {
        let mut stored = 0;
        for provider in &self.providers {
            let Some(key) = state.settings.key(provider.key_provider()) else {
                continue;
            };
            let due = self
                .status(provider.id())
                .is_none_or(|status| status.next_at <= now);
            if !due {
                continue;
            }
            match self.fetch(provider.as_ref(), &key, now).await {
                Ok(report) => {
                    if let Err(err) = usage::record(&state.db, &report).await {
                        tracing::error!(%err, provider = provider.id(), "could not store usage");
                    } else {
                        stored += 1;
                    }
                    self.status.lock().unwrap().insert(
                        provider.id().to_string(),
                        AccountStatus {
                            failures: 0,
                            last_error: None,
                            next_at: now + millis(usage::next_wait(0)),
                        },
                    );
                }
                Err(err) => {
                    let mut all = self.status.lock().unwrap();
                    let status = all.entry(provider.id().to_string()).or_default();
                    status.failures = status.failures.saturating_add(1);
                    status.next_at = now + millis(usage::next_wait(status.failures));
                    tracing::warn!(%err, provider = provider.id(), failures = status.failures, "usage request failed");
                    status.last_error = Some(err.to_string());
                }
            }
        }
        stored
    }
}

fn millis(wait: Duration) -> i64 {
    i64::try_from(wait.as_millis()).unwrap_or(i64::MAX)
}

/// Polls in the background while the server runs.
pub fn spawn(state: Arc<AppState>, usage: Arc<Usage>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            let now = services::projects::now_ms();
            if usage.poll_due(&state, now).await > 0 {
                if let Err(err) = db::usage::prune(&state.db, now - KEEP_MS).await {
                    tracing::warn!(%err, "could not prune old usage readings");
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{ProviderKey, Settings};
    use agent::Agent;
    use axum::{http::HeaderMap, http::StatusCode, routing::get, Router};
    use services::usage::OpenRouterKey;
    use services::EventService;
    use std::collections::BTreeMap;
    use std::sync::RwLock;

    const ANSWER: &str = r#"{"data":{"usage":4.5,"limit":10,"limit_remaining":5.5}}"#;

    async fn state(key: Option<&str>) -> AppState {
        crate::test_support::chat_data_dir();
        let mut keys = BTreeMap::new();
        keys.insert(
            "openrouter".to_string(),
            ProviderKey {
                name: "OpenRouter".into(),
                handle: Arc::new(std::sync::RwLock::new(key.map(String::from))),
                ..Default::default()
            },
        );
        let events = EventService::new();
        AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Settings {
                providers: Arc::new(RwLock::new(keys)),
                ..Default::default()
            },
        }
    }

    /// A provider that answers with the fixture only for the right key.
    async fn provider() -> String {
        let app = Router::new().route(
            "/key",
            get(|headers: HeaderMap| async move {
                match headers.get("authorization").and_then(|v| v.to_str().ok()) {
                    Some("Bearer good") => (StatusCode::OK, ANSWER),
                    _ => (StatusCode::UNAUTHORIZED, "{}"),
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    fn usage(base: &str) -> Usage {
        Usage::new(vec![Arc::new(OpenRouterKey)]).with_base_url("openrouter", base)
    }

    #[tokio::test]
    async fn a_provider_with_a_key_is_polled_and_its_reading_stored() {
        let base = provider().await;
        let state = state(Some("good")).await;
        let usage = usage(&base);
        assert_eq!(usage.poll_due(&state, 1_000).await, 1);
        let latest = services::usage::latest(&state.db).await.unwrap();
        assert_eq!(latest.len(), 1);
        assert_eq!(latest[0].balances[0].amount, 4.5);
        let status = usage.status("openrouter").unwrap();
        assert_eq!(status.failures, 0);
        assert_eq!(status.next_at, 1_000 + 5 * 60 * 1000);
        // Not due again until then.
        assert_eq!(usage.poll_due(&state, 2_000).await, 0);
    }

    #[tokio::test]
    async fn a_rejected_key_backs_off_and_stores_nothing() {
        let base = provider().await;
        let state = state(Some("bad")).await;
        let usage = usage(&base);
        assert_eq!(usage.poll_due(&state, 0).await, 0);
        let first = usage.status("openrouter").unwrap();
        assert_eq!(first.failures, 1);
        assert_eq!(first.next_at, 60_000);
        assert_eq!(
            first.last_error.as_deref(),
            Some("the provider rejected the key")
        );
        assert_eq!(usage.poll_due(&state, 60_000).await, 0);
        let second = usage.status("openrouter").unwrap();
        assert_eq!(second.failures, 2);
        assert_eq!(second.next_at, 60_000 + 120_000);
        assert!(services::usage::latest(&state.db).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_provider_without_a_key_is_not_asked() {
        let base = provider().await;
        let state = state(None).await;
        let usage = usage(&base);
        assert_eq!(usage.poll_due(&state, 0).await, 0);
        assert_eq!(usage.status("openrouter"), None);
    }
}
