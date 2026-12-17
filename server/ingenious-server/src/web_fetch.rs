//! WebFetch settings and audit (PRD 2.0 §8.5, #515): the domain lists,
//! cache time and size limit the agent's web_fetch follows, and the log of
//! every page it fetched, read from cache, was refused or was declined.

use std::sync::Arc;

use agent::web::{domain_rule, Audit};
use api_types::{WebFetchOutcome, WebFetchPolicy, WebFetchRecord};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use sqlx::SqlitePool;

use crate::{projects::ApiFailure, state::AppState};

const SETTING: &str = "web-fetch";
/// The most minutes a page may be kept: a day.
const MAX_CACHE_MINUTES: u32 = 24 * 60;
/// The most kilobytes one page may be: 50 MB.
const MAX_KB: u32 = 50_000;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/settings/web-fetch", get(read).put(save))
        .route("/settings/web-fetch/audit", get(audit))
}

/// The saved settings, or the defaults.
pub async fn policy(pool: &SqlitePool) -> WebFetchPolicy {
    match db::get_setting(pool, SETTING).await {
        Ok(Some(text)) => serde_json::from_str(&text).unwrap_or_default(),
        _ => WebFetchPolicy::default(),
    }
}

/// Puts the saved settings in force; run at start.
pub async fn load(state: &AppState) {
    state.agent.set_web_policy(policy(&state.db).await);
}

/// Where the agent's audit lines go: the database, written off the
/// agent's path so a slow write never holds a fetch up.
pub fn sink(pool: SqlitePool) -> Audit {
    Arc::new(move |record: WebFetchRecord| {
        let pool = pool.clone();
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        handle.spawn(async move {
            let row = db::web_fetch::AuditRow {
                at: i64::try_from(record.at).unwrap_or(i64::MAX),
                session_id: record.session_id,
                url: record.url,
                outcome: outcome_name(record.outcome).to_string(),
            };
            if let Err(err) = db::web_fetch::add(&pool, &row).await {
                tracing::warn!(%err, "web fetch audit line not kept");
            }
        });
    })
}

fn outcome_name(outcome: WebFetchOutcome) -> &'static str {
    match outcome {
        WebFetchOutcome::Fetched => "fetched",
        WebFetchOutcome::Cached => "cached",
        WebFetchOutcome::Blocked => "blocked",
        WebFetchOutcome::Declined => "declined",
        WebFetchOutcome::Failed => "failed",
    }
}

fn outcome_from(name: &str) -> Option<WebFetchOutcome> {
    Some(match name {
        "fetched" => WebFetchOutcome::Fetched,
        "cached" => WebFetchOutcome::Cached,
        "blocked" => WebFetchOutcome::Blocked,
        "declined" => WebFetchOutcome::Declined,
        "failed" => WebFetchOutcome::Failed,
        _ => return None,
    })
}

/// The settings with each list made bare, sorted and without repeats, or
/// what is wrong with them.
fn clean(mut policy: WebFetchPolicy) -> Result<WebFetchPolicy, String> {
    for list in [&mut policy.allow, &mut policy.deny, &mut policy.ask] {
        let mut kept = Vec::new();
        for entry in list.iter().filter(|e| !e.trim().is_empty()) {
            let Some(domain) = domain_rule(entry) else {
                return Err(format!("{} is not a domain", entry.trim()));
            };
            kept.push(domain);
        }
        kept.sort();
        kept.dedup();
        *list = kept;
    }
    if policy.cache_minutes > MAX_CACHE_MINUTES {
        return Err(format!(
            "keep pages for at most {MAX_CACHE_MINUTES} minutes"
        ));
    }
    if policy.max_kb == 0 || policy.max_kb > MAX_KB {
        return Err(format!("a page may be from 1 to {MAX_KB} KB"));
    }
    Ok(policy)
}

async fn read(State(state): State<Arc<AppState>>) -> Json<WebFetchPolicy> {
    Json(policy(&state.db).await)
}

async fn save(
    State(state): State<Arc<AppState>>,
    Json(body): Json<WebFetchPolicy>,
) -> Result<Json<WebFetchPolicy>, ApiFailure> {
    let policy = clean(body).map_err(|why| ApiFailure::new(StatusCode::BAD_REQUEST, why))?;
    let text = serde_json::to_string(&policy).map_err(|e| ApiFailure::internal(e.to_string()))?;
    db::set_setting(&state.db, SETTING, &text)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    state.agent.set_web_policy(policy.clone());
    Ok(Json(policy))
}

#[derive(Deserialize)]
struct AuditQuery {
    limit: Option<i64>,
}

async fn audit(
    State(state): State<Arc<AppState>>,
    Query(query): Query<AuditQuery>,
) -> Result<Json<Vec<WebFetchRecord>>, ApiFailure> {
    let limit = query.limit.unwrap_or(100).clamp(1, 1000);
    let rows = db::web_fetch::recent(&state.db, limit)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(
        rows.into_iter()
            .filter_map(|row| {
                Some(WebFetchRecord {
                    at: u64::try_from(row.at).unwrap_or_default(),
                    session_id: row.session_id,
                    url: row.url,
                    outcome: outcome_from(&row.outcome)?,
                })
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::response::IntoResponse;
    use services::EventService;

    async fn state() -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        })
    }

    #[test]
    fn the_lists_are_made_bare_and_bad_entries_refused() {
        let policy = clean(WebFetchPolicy {
            deny: vec!["https://Evil.com/x".into(), "evil.com".into(), " ".into()],
            ask: vec!["*.bank.example".into()],
            ..WebFetchPolicy::default()
        })
        .unwrap();
        assert_eq!(policy.deny, vec!["evil.com".to_string()]);
        assert_eq!(policy.ask, vec!["bank.example".to_string()]);
        let bad = clean(WebFetchPolicy {
            allow: vec!["not a domain".into()],
            ..WebFetchPolicy::default()
        });
        assert_eq!(bad.unwrap_err(), "not a domain is not a domain");
        assert!(clean(WebFetchPolicy {
            max_kb: 0,
            ..WebFetchPolicy::default()
        })
        .is_err());
    }

    #[tokio::test]
    async fn the_settings_are_saved_and_the_audit_reads_back() {
        let state = state().await;
        assert_eq!(
            read(State(state.clone())).await.0,
            WebFetchPolicy::default()
        );
        let saved = save(
            State(state.clone()),
            Json(WebFetchPolicy {
                deny: vec!["Evil.com".into()],
                ..WebFetchPolicy::default()
            }),
        )
        .await
        .unwrap()
        .0;
        assert_eq!(saved.deny, vec!["evil.com".to_string()]);
        assert_eq!(read(State(state.clone())).await.0, saved);
        let refused = save(
            State(state.clone()),
            Json(WebFetchPolicy {
                cache_minutes: 100_000,
                ..WebFetchPolicy::default()
            }),
        )
        .await;
        let Err(refused) = refused else {
            panic!("a year-long cache was saved");
        };
        assert_eq!(refused.into_response().status(), StatusCode::BAD_REQUEST);

        db::web_fetch::add(
            &state.db,
            &db::web_fetch::AuditRow {
                at: 5,
                session_id: "s1".into(),
                url: "https://evil.com/".into(),
                outcome: "blocked".into(),
            },
        )
        .await
        .unwrap();
        let lines = audit(State(state), Query(AuditQuery { limit: None }))
            .await
            .unwrap()
            .0;
        assert_eq!(
            lines,
            vec![WebFetchRecord {
                at: 5,
                session_id: "s1".into(),
                url: "https://evil.com/".into(),
                outcome: WebFetchOutcome::Blocked,
            }]
        );
    }
}
