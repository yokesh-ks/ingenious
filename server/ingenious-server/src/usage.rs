//! Polls usage providers in the background (PRD 2.0 §14, #554). Each
//! provider whose model provider has a key is asked every few minutes;
//! after a failure the wait doubles, up to an hour. Readings are stored as
//! the provider reported them. Loaded packages can add providers (#556);
//! they may only ask the host their model provider already talks to.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use api_types::{InboxKind, UsageAccount, UsageBoardRow, UsageHistory, UsageReport};
use axum::{
    extract::{Query, State},
    routing::{get, post},
    Extension, Json, Router,
};
use services::usage::{self, UsageError, UsageProvider};
use services::usage_history;
use services::usage_pace;
use services::usage_spec::{self, Skipped};

use crate::{projects::ApiFailure, state::AppState};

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
    /// Where installed packages are, for the providers they bring.
    packages: PathBuf,
    /// The packaged providers last left out, so each is logged once.
    skipped: Mutex<Vec<Skipped>>,
    /// Meters already reported as burning fast, by provider, account,
    /// meter and reset time, so each reset window is reported once.
    warned: Mutex<BTreeSet<Warned>>,
}

/// A burning meter's provider, account, label and reset time.
type Warned = (String, String, String, Option<i64>);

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
            packages: services::packages::installed_dir(),
            skipped: Mutex::new(Vec::new()),
            warned: Mutex::new(BTreeSet::new()),
        }
    }

    #[cfg(test)]
    fn with_packages(mut self, dir: &std::path::Path) -> Self {
        self.packages = dir.to_owned();
        self
    }

    /// The built-in providers, then those of loaded packages, read afresh
    /// so a package switched on or off counts at once.
    async fn providers(&self, state: &AppState) -> Vec<Arc<dyn UsageProvider>> {
        let mut all = self.providers.clone();
        let taken: BTreeSet<String> = all.iter().map(|p| p.id().to_string()).collect();
        let loaded = match services::packages::loadable(&state.db, &self.packages).await {
            Ok(loaded) => loaded,
            Err(err) => {
                tracing::warn!(%err, "could not read packages for usage providers");
                return all;
            }
        };
        let (found, skipped) = usage_spec::load(&self.packages, &loaded, &taken);
        let mut last = self.skipped.lock().unwrap();
        if *last != skipped {
            for skip in &skipped {
                tracing::warn!(package = %skip.package, reason = %skip.reason, "usage provider not loaded");
            }
            *last = skipped;
        }
        all.extend(found);
        all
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
        state: &AppState,
        provider: &dyn UsageProvider,
        key: &str,
        now: i64,
    ) -> Result<api_types::UsageReport, UsageError> {
        let base = self
            .base_urls
            .get(provider.id())
            .map(String::as_str)
            .unwrap_or(provider.default_base_url());
        if provider.package().is_some() {
            // A package may only send the key where its model provider
            // already sends it.
            let allowed = state
                .settings
                .base_url(provider.key_provider())
                .is_some_and(|known| usage_spec::same_host(&known, base));
            if !allowed {
                return Err(UsageError::Refused(format!(
                    "its address is not on the host the `{}` model provider uses",
                    provider.key_provider()
                )));
            }
        }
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

    /// Every provider's accounts: each one with a reading, or one
    /// account for a provider that has none yet.
    pub async fn accounts(&self, state: &AppState) -> Result<Vec<UsageAccount>, db::DbError> {
        let latest = usage::latest(&state.db).await?;
        let status = self.status.lock().unwrap().clone();
        let mut accounts = Vec::new();
        for provider in &self.providers(state).await {
            let configured = state.settings.key(provider.key_provider()).is_some();
            let polled = status.get(provider.id());
            let account = |name: &str, report| UsageAccount {
                provider: provider.id().into(),
                provider_name: provider.name().into(),
                kind: provider.kind(),
                account: name.into(),
                configured,
                report,
                last_error: polled.and_then(|s| s.last_error.clone()),
                next_poll_at: polled.filter(|_| configured).map(|s| s.next_at),
            };
            let readings: Vec<_> = latest
                .iter()
                .filter(|r| r.provider == provider.id())
                .collect();
            if readings.is_empty() {
                accounts.push(account(DEFAULT_ACCOUNT, None));
            }
            for reading in readings {
                accounts.push(account(&reading.account, Some(reading.clone())));
            }
        }
        Ok(accounts)
    }

    /// Each account's history from its stored readings (#557), with days
    /// counted in `tz`.
    pub async fn history(
        &self,
        state: &AppState,
        now: i64,
        tz: &jiff::tz::TimeZone,
    ) -> Result<Vec<UsageHistory>, db::DbError> {
        let from = usage_history::window_start(now, tz);
        let mut readings = usage::last_before(&state.db, from).await?;
        readings.extend(usage::since(&state.db, from).await?);
        let names: BTreeMap<String, String> = self
            .providers(state)
            .await
            .iter()
            .map(|p| (p.id().to_string(), p.name().to_string()))
            .collect();
        let mut out = usage_history::history(readings, now, tz);
        for account in &mut out {
            if let Some(name) = names.get(&account.provider) {
                account.provider_name.clone_from(name);
            }
        }
        Ok(out)
    }

    /// The priority board (#558): accounts with meters, the most pressing
    /// first.
    pub async fn board(
        &self,
        state: &AppState,
        now: i64,
    ) -> Result<Vec<UsageBoardRow>, db::DbError> {
        let readings = usage::since(&state.db, now - usage_pace::LOOK_BACK_MS).await?;
        let names: BTreeMap<String, String> = self
            .providers(state)
            .await
            .iter()
            .map(|p| (p.id().to_string(), p.name().to_string()))
            .collect();
        let mut rows = usage_pace::board(readings, now);
        for row in &mut rows {
            if let Some(name) = names.get(&row.provider) {
                row.provider_name.clone_from(name);
            }
        }
        Ok(rows)
    }

    /// Asks every provider that has a key and is due; how many readings
    /// were stored.
    pub async fn poll_due(&self, state: &AppState, now: i64) -> usize {
        self.poll(state, now, false, None).await
    }

    /// Asks every provider that has a key, due or not (#555's Refresh), or
    /// only `provider` when one is named (#558's reset check).
    pub async fn poll_now(&self, state: &AppState, now: i64, provider: Option<&str>) -> usize {
        self.poll(state, now, true, provider).await
    }

    /// Puts threshold and burning-fast alerts in the inbox for a reading
    /// just stored, after `previous`.
    async fn alert(
        &self,
        state: &AppState,
        name: &str,
        previous: Option<&UsageReport>,
        report: &UsageReport,
        now: i64,
    ) {
        let mut titles = Vec::new();
        for crossing in usage_pace::crossings(previous, report) {
            let meter = crossing.label.replace('_', " ");
            titles.push(if crossing.threshold >= 100.0 {
                format!("{name}: {meter} reached its limit")
            } else {
                format!("{name}: {meter} passed {}%", crossing.threshold as u32)
            });
        }
        let since = report.fetched_at - usage_pace::RATE_WINDOW_MS;
        let recent: Vec<UsageReport> = match usage::since(&state.db, since).await {
            Ok(all) => all
                .into_iter()
                .filter(|r| r.provider == report.provider && r.account == report.account)
                .collect(),
            Err(err) => {
                tracing::warn!(%err, "could not read recent usage for its pace");
                Vec::new()
            }
        };
        for meter in &report.meters {
            let Some(pace) = usage_pace::pace(&recent, &meter.label, now) else {
                continue;
            };
            let key = (
                report.provider.clone(),
                report.account.clone(),
                meter.label.clone(),
                meter.resets_at,
            );
            if pace.burning && self.warned.lock().unwrap().insert(key) {
                let meter = meter.label.replace('_', " ");
                titles.push(format!("{name}: {meter} may run out before it resets"));
            }
        }
        let about = services::inbox::About {
            link: Some("/usage"),
            ..Default::default()
        };
        for title in titles {
            if let Err(err) =
                services::inbox::add(&state.db, InboxKind::UsageAlert, &title, about, now).await
            {
                tracing::warn!(%err, "could not add a usage alert to the inbox");
            }
        }
    }

    async fn poll(&self, state: &AppState, now: i64, every: bool, only: Option<&str>) -> usize {
        let mut stored = 0;
        for provider in &self.providers(state).await {
            if only.is_some_and(|only| only != provider.id()) {
                continue;
            }
            let Some(key) = state.settings.key(provider.key_provider()) else {
                continue;
            };
            let due = every
                || self
                    .status(provider.id())
                    .is_none_or(|status| status.next_at <= now);
            if !due {
                continue;
            }
            match self.fetch(state, provider.as_ref(), &key, now).await {
                Ok(report) => {
                    let previous = usage::latest(&state.db).await.ok().and_then(|all| {
                        all.into_iter()
                            .find(|r| r.provider == report.provider && r.account == report.account)
                    });
                    if let Err(err) = usage::record(&state.db, &report).await {
                        tracing::error!(%err, provider = provider.id(), "could not store usage");
                    } else {
                        stored += 1;
                        self.alert(state, provider.name(), previous.as_ref(), &report, now)
                            .await;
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

/// `GET /api/usage` and `POST /api/usage/refresh`; the [`Usage`] comes
/// as an extension.
pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/usage", get(list))
        .route("/api/usage/refresh", post(refresh))
        .route("/api/usage/history", get(history))
        .route("/api/usage/board", get(board))
        .route("/api/usage/card.png", get(card))
}

fn failure(err: db::DbError) -> ApiFailure {
    tracing::error!(error = %err, "database error");
    ApiFailure::new(
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        err.to_string(),
    )
}

async fn list(
    State(state): State<Arc<AppState>>,
    Extension(usage): Extension<Arc<Usage>>,
) -> Result<Json<Vec<UsageAccount>>, ApiFailure> {
    Ok(Json(usage.accounts(&state).await.map_err(failure)?))
}

/// Which provider to ask, when only one.
#[derive(Debug, Default, serde::Deserialize)]
struct RefreshQuery {
    provider: Option<String>,
}

async fn refresh(
    State(state): State<Arc<AppState>>,
    Extension(usage): Extension<Arc<Usage>>,
    Query(query): Query<RefreshQuery>,
) -> Result<Json<Vec<UsageAccount>>, ApiFailure> {
    let now = services::projects::now_ms();
    usage.poll_now(&state, now, query.provider.as_deref()).await;
    Ok(Json(usage.accounts(&state).await.map_err(failure)?))
}

/// `GET /api/usage/card.png`: the share card (#561), which names
/// providers and their meters but no account, balance or error.
async fn card(
    State(state): State<Arc<AppState>>,
    Extension(usage): Extension<Arc<Usage>>,
) -> Result<axum::response::Response, ApiFailure> {
    use axum::http::{header, HeaderValue};
    use axum::response::IntoResponse;

    let accounts = usage.accounts(&state).await.map_err(failure)?;
    let now = services::projects::now_ms();
    let pdf = services::usage_card::card_pdf(&accounts, now, &services::schedules::local_zone());
    let png = tokio::task::spawn_blocking(move || {
        crate::documents::render_page(Arc::new(pdf), 1, Some(CARD_SCALE))
    })
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))??;
    let mut response = png.into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/png"));
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"ingenious-usage.png\""),
    );
    Ok(response)
}

/// The share card is drawn at twice its size in points, for sharp text.
const CARD_SCALE: f32 = 2.0;

fn millis(wait: Duration) -> i64 {
    i64::try_from(wait.as_millis()).unwrap_or(i64::MAX)
}

async fn board(
    State(state): State<Arc<AppState>>,
    Extension(usage): Extension<Arc<Usage>>,
) -> Result<Json<Vec<UsageBoardRow>>, ApiFailure> {
    let now = services::projects::now_ms();
    Ok(Json(usage.board(&state, now).await.map_err(failure)?))
}

async fn history(
    State(state): State<Arc<AppState>>,
    Extension(usage): Extension<Arc<Usage>>,
) -> Result<Json<Vec<UsageHistory>>, ApiFailure> {
    let now = services::projects::now_ms();
    let tz = services::schedules::local_zone();
    Ok(Json(
        usage.history(&state, now, &tz).await.map_err(failure)?,
    ))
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
    use services::usage::{DeepSeekBalance, OpenRouterKey};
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
    async fn the_page_lists_each_provider_with_its_newest_reading() {
        let base = provider().await;
        let state = Arc::new(state(Some("good")).await);
        let usage = Arc::new(
            Usage::new(vec![Arc::new(OpenRouterKey), Arc::new(DeepSeekBalance)])
                .with_base_url("openrouter", &base),
        );
        let Json(before) = list(State(state.clone()), Extension(usage.clone()))
            .await
            .unwrap();
        assert_eq!(before.len(), 2);
        assert!(before[0].configured && before[0].report.is_none());
        assert!(!before[1].configured);
        let Json(after) = refresh(
            State(state),
            Extension(usage),
            Query(RefreshQuery::default()),
        )
        .await
        .unwrap();
        let openrouter = &after[0];
        assert_eq!(openrouter.provider_name, "OpenRouter");
        assert_eq!(openrouter.account, DEFAULT_ACCOUNT);
        assert_eq!(openrouter.report.as_ref().unwrap().balances[0].amount, 4.5);
        assert_eq!(openrouter.last_error, None);
        assert!(openrouter.next_poll_at.is_some());
        // DeepSeek has no key, so it was not asked.
        assert_eq!(after[1].report, None);
        assert_eq!(after[1].next_poll_at, None);
    }

    #[tokio::test]
    async fn history_names_each_account_and_covers_thirty_days() {
        let state = Arc::new(state(Some("good")).await);
        let usage = Arc::new(Usage::new(vec![Arc::new(OpenRouterKey)]));
        let tz = jiff::tz::TimeZone::UTC;
        let day = 24 * 60 * 60 * 1000;
        let now = 1_797_508_800_000; // 2026-12-17 12:00 UTC
        let mut old = OpenRouterKey
            .parse(DEFAULT_ACCOUNT, ANSWER, now - 40 * day)
            .unwrap();
        old.balances[0].amount = 1.0;
        let mut recent = old.clone();
        recent.fetched_at = now - 60_000;
        recent.balances[0].amount = 4.5;
        let mut lost = old.clone();
        lost.provider = "retired".into();
        for reading in [&old, &recent, &lost] {
            usage::record(&state.db, reading).await.unwrap();
        }
        let history = usage.history(&state, now, &tz).await.unwrap();
        assert_eq!(history.len(), 2);
        let openrouter = history.iter().find(|h| h.provider == "openrouter").unwrap();
        assert_eq!(openrouter.provider_name, "OpenRouter");
        assert_eq!(openrouter.days.len(), usage_history::DAYS);
        let month = openrouter.periods.last().unwrap();
        // The reading from before the thirty days opens the month.
        assert!(month.complete);
        assert_eq!(month.readings, 1);
        assert_eq!((month.balances[0].start, month.balances[0].end), (1.0, 4.5));
        // A provider no longer loaded keeps its id as its name.
        let retired = history.iter().find(|h| h.provider == "retired").unwrap();
        assert_eq!(retired.provider_name, "retired");
    }

    fn plan(at: i64, percent: f64, resets_at: Option<i64>) -> UsageReport {
        UsageReport {
            provider: "openrouter".into(),
            account: DEFAULT_ACCOUNT.into(),
            meters: vec![api_types::UsageMeter {
                label: "key_limit".into(),
                percent,
                resets_at,
            }],
            balances: Vec::new(),
            requests: None,
            tokens: None,
            models: Vec::new(),
            fetched_at: at,
        }
    }

    async fn alerts(state: &AppState) -> Vec<String> {
        let mut titles: Vec<String> = services::inbox::list(&state.db)
            .await
            .unwrap()
            .into_iter()
            .filter(|e| e.kind == InboxKind::UsageAlert)
            .map(|e| e.title)
            .collect();
        titles.sort();
        titles
    }

    #[tokio::test]
    async fn crossing_a_threshold_or_burning_fast_reaches_the_inbox_once() {
        let state = state(Some("good")).await;
        let usage = Usage::new(vec![Arc::new(OpenRouterKey)]);
        let hour = 60 * 60 * 1000;
        let reset = Some(20 * hour);
        let first = plan(0, 40.0, reset);
        let second = plan(hour, 80.0, reset);
        for reading in [&first, &second] {
            usage::record(&state.db, reading).await.unwrap();
        }
        usage
            .alert(&state, "OpenRouter", Some(&first), &second, hour)
            .await;
        assert_eq!(
            alerts(&state).await,
            [
                "OpenRouter: key limit may run out before it resets",
                "OpenRouter: key limit passed 75%",
            ]
        );
        // The same window, still burning and below the next level: nothing new.
        let third = plan(hour + 60_000, 81.0, reset);
        usage::record(&state.db, &third).await.unwrap();
        usage
            .alert(&state, "OpenRouter", Some(&second), &third, hour + 60_000)
            .await;
        assert_eq!(alerts(&state).await.len(), 2);
    }

    #[tokio::test]
    async fn the_board_ranks_accounts_by_their_most_pressing_meter() {
        let state = Arc::new(state(Some("good")).await);
        let usage = Arc::new(Usage::new(vec![Arc::new(OpenRouterKey)]));
        let now = services::projects::now_ms();
        let mut calm = plan(now - 60_000, 20.0, None);
        calm.provider = "calm".into();
        for reading in [&calm, &plan(now - 60_000, 95.0, None)] {
            usage::record(&state.db, reading).await.unwrap();
        }
        let Json(rows) = board(State(state), Extension(usage)).await.unwrap();
        let order: Vec<&str> = rows.iter().map(|r| r.provider_name.as_str()).collect();
        assert_eq!(order, ["OpenRouter", "calm"]);
        assert_eq!(rows[0].meters[0].percent, 95.0);
    }

    #[tokio::test]
    async fn a_refresh_can_ask_one_provider() {
        let base = provider().await;
        let state = Arc::new(state(Some("good")).await);
        let usage = Arc::new(
            Usage::new(vec![Arc::new(OpenRouterKey), Arc::new(DeepSeekBalance)])
                .with_base_url("openrouter", &base),
        );
        let query = RefreshQuery {
            provider: Some("deepseek".into()),
        };
        let Json(after) = refresh(State(state.clone()), Extension(usage.clone()), Query(query))
            .await
            .unwrap();
        assert!(after[0].report.is_none(), "OpenRouter was not asked");
        let query = RefreshQuery {
            provider: Some("openrouter".into()),
        };
        let Json(after) = refresh(State(state), Extension(usage), Query(query))
            .await
            .unwrap();
        assert!(after[0].report.is_some());
    }

    #[tokio::test]
    async fn the_share_card_downloads_as_a_png() {
        let base = provider().await;
        let state = Arc::new(state(Some("good")).await);
        let usage =
            Arc::new(Usage::new(vec![Arc::new(OpenRouterKey)]).with_base_url("openrouter", &base));
        usage
            .poll_now(&state, services::projects::now_ms(), None)
            .await;
        let response = card(State(state), Extension(usage)).await.unwrap();
        assert_eq!(response.headers()["content-type"], "image/png");
        assert!(response.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .contains("ingenious-usage.png"));
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(&body[..8], b"\x89PNG\r\n\x1a\n");
        let width = u32::from_be_bytes(body[16..20].try_into().unwrap());
        assert_eq!(width, 960, "the card is drawn at twice its size");
    }

    const PACKAGE: &str = "dev.example.usage-gateway";

    /// Installs a usage-provider package for the `gateway` model provider.
    fn install(permissions: &str) -> std::path::PathBuf {
        // Tests run side by side, so each install gets its own folder.
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ig-usage-packages-{}-{}-{n}",
            std::process::id(),
            services::projects::now_ms()
        ));
        let folder = dir.join(PACKAGE);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("ingenious.package.json"),
            format!(
                r#"{{"name":"@example/usage-gateway","id":"{PACKAGE}","version":"1.0.0",
                "description":"Gateway credits","author":"Example","license":"Apache-2.0",
                "capabilities":["provider"],"permissions":{permissions},"dependencies":{{}},
                "entrypoints":{{"usage":"usage.json"}},"compatibility":{{"ingenious":">=2.0.0"}},
                "integrity":"sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="}}"#
            ),
        )
        .unwrap();
        std::fs::write(
            folder.join("usage.json"),
            r#"{"provider":"gateway","name":"Gateway","kind":"credits","key_provider":"gateway",
               "base_url":"https://gateway.example/v1","path":"/credits",
               "balances":[{"label":"balance","amount":"/balance","currency":"USD"}]}"#,
        )
        .unwrap();
        dir
    }

    /// A gateway that answers its credits for the right key.
    async fn gateway() -> String {
        let app = Router::new().route(
            "/credits",
            get(|headers: HeaderMap| async move {
                match headers.get("authorization").and_then(|v| v.to_str().ok()) {
                    Some("Bearer good") => (StatusCode::OK, r#"{"balance":"3.5"}"#),
                    _ => (StatusCode::UNAUTHORIZED, "{}"),
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    /// A state whose `gateway` model provider has a key and talks to
    /// `model_base`.
    async fn gateway_state(model_base: &str) -> AppState {
        let state = state(None).await;
        state.settings.providers.write().unwrap().insert(
            "gateway".into(),
            ProviderKey {
                name: "Gateway".into(),
                handle: Arc::new(std::sync::RwLock::new(Some("good".into()))),
                customization: api_types::ProviderCustomization {
                    base_url: Some(model_base.into()),
                    models: None,
                },
                ..Default::default()
            },
        );
        state
    }

    async fn grant(state: &AppState, dir: &std::path::Path) {
        services::packages::answer(&state.db, dir, PACKAGE, "network", true, 0)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn a_loaded_package_adds_a_provider_that_is_polled() {
        let base = gateway().await;
        let dir = install(r#"["network"]"#);
        let state = gateway_state(&base).await;
        let usage = Usage::new(vec![Arc::new(OpenRouterKey)])
            .with_packages(&dir)
            .with_base_url("gateway", &base);
        // Not loaded until the user allows the network.
        assert_eq!(usage.accounts(&state).await.unwrap().len(), 1);
        grant(&state, &dir).await;
        assert_eq!(usage.poll_due(&state, 0).await, 1);
        let accounts = usage.accounts(&state).await.unwrap();
        let gateway = accounts.iter().find(|a| a.provider == "gateway").unwrap();
        assert_eq!(gateway.provider_name, "Gateway");
        assert!(gateway.configured);
        assert_eq!(gateway.report.as_ref().unwrap().balances[0].amount, 3.5);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_package_may_not_send_the_key_to_another_host() {
        let base = gateway().await;
        let dir = install(r#"["network"]"#);
        let state = gateway_state("https://api.gateway.example/v1").await;
        grant(&state, &dir).await;
        let usage = Usage::new(Vec::new())
            .with_packages(&dir)
            .with_base_url("gateway", &base);
        assert_eq!(usage.poll_due(&state, 0).await, 0);
        let status = usage.status("gateway").unwrap();
        assert!(
            status
                .last_error
                .as_deref()
                .unwrap()
                .starts_with("the request was not sent"),
            "{status:?}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_package_without_the_network_permission_adds_nothing() {
        let dir = install("[]");
        let state = gateway_state("https://gateway.example").await;
        let usage = Usage::new(Vec::new()).with_packages(&dir);
        assert!(usage.accounts(&state).await.unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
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
