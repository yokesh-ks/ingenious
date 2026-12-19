//! Model Statistics (PRD 2.0 §7, #477): every model call's tokens and time
//! are recorded as its step ends, and summed per model for the last 7 or
//! 30 days.

use std::{collections::HashMap, sync::Arc};

use api_types::{ModelStat, ModelStats, SessionEvent};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use tokio::sync::broadcast;

use crate::{projects::ApiFailure, state::AppState};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How long calls are kept: the longest period shown, and a day to spare.
const KEEP_DAYS: i64 = 31;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/stats/models", get(read))
}

/// The model each session's next step goes to, from its events.
#[derive(Default)]
pub struct Recorder {
    models: HashMap<String, (String, String)>,
}

impl Recorder {
    /// The call `event` ended, when it ended one, at `now`.
    pub fn call(&mut self, event: &SessionEvent, now: i64) -> Option<db::model_calls::Call> {
        let session_id = event.session_id();
        let (usage, first_token_ms, generation_ms) = match event {
            SessionEvent::SessionStarted {
                provider, model, ..
            }
            | SessionEvent::RequestContext {
                provider, model, ..
            } => {
                self.models
                    .insert(session_id.to_string(), (provider.clone(), model.clone()));
                return None;
            }
            SessionEvent::ModelChanged { to, .. } => {
                self.models.insert(
                    session_id.to_string(),
                    (to.provider.clone(), to.model.clone()),
                );
                return None;
            }
            SessionEvent::StepEnded {
                usage,
                first_token_ms,
                generation_ms,
                ..
            } => (usage.unwrap_or_default(), *first_token_ms, *generation_ms),
            SessionEvent::Compacted {
                usage: Some(usage), ..
            }
            | SessionEvent::FollowUps {
                usage: Some(usage), ..
            } => (*usage, None, None),
            _ => return None,
        };
        let (provider, model) = self.models.get(session_id)?.clone();
        let latency_ms = match (first_token_ms, generation_ms) {
            (None, None) => None,
            (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
        };
        Some(db::model_calls::Call {
            at: now,
            provider,
            model,
            input: usage.input,
            output: usage.output,
            cache_read: usage.cache_read,
            cache_write: usage.cache_write,
            first_token_ms,
            latency_ms,
        })
    }
}

/// Starts recording each model call.
pub fn spawn(state: Arc<AppState>) {
    let mut rx = state.events.subscribe();
    tokio::spawn(async move {
        let mut recorder = Recorder::default();
        loop {
            match rx.recv().await {
                Ok(envelope) => {
                    let now = services::projects::now_ms();
                    if let Some(call) = recorder.call(&envelope.event, now) {
                        if let Err(err) = db::model_calls::record(&state.db, &call).await {
                            tracing::warn!(%err, "could not record a model call");
                        }
                    }
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "model statistics fell behind; calls dropped");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

#[derive(Deserialize)]
struct Period {
    #[serde(default)]
    days: Option<u32>,
}

async fn stats(state: &AppState, days: u32, now: i64) -> Result<ModelStats, ApiFailure> {
    if days != 7 && days != 30 {
        return Err(
            ApiFailure::new(StatusCode::BAD_REQUEST, "days must be 7 or 30")
                .code("stats_days_invalid"),
        );
    }
    let db_error = |e: db::DbError| ApiFailure::internal(e.to_string());
    db::model_calls::prune(&state.db, now - KEEP_DAYS * DAY_MS)
        .await
        .map_err(db_error)?;
    let since = now - i64::from(days) * DAY_MS;
    let totals = db::model_calls::totals(&state.db, since)
        .await
        .map_err(db_error)?;
    Ok(ModelStats {
        days,
        models: totals
            .into_iter()
            .map(|t| ModelStat {
                local: t.provider == agent::ollama::ID,
                provider: t.provider,
                model: t.model,
                calls: t.calls,
                input: t.input,
                output: t.output,
                cache_read: t.cache_read,
                cache_write: t.cache_write,
                avg_latency_ms: t.avg_latency_ms,
                avg_first_token_ms: t.avg_first_token_ms,
            })
            .collect(),
    })
}

/// `GET /api/stats/models?days=7|30`, 7 when not given.
async fn read(
    State(state): State<Arc<AppState>>,
    Query(period): Query<Period>,
) -> Result<Json<ModelStats>, ApiFailure> {
    let now = services::projects::now_ms();
    Ok(Json(stats(&state, period.days.unwrap_or(7), now).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use api_types::Usage;
    use services::EventService;

    fn started(session: &str, provider: &str, model: &str) -> SessionEvent {
        SessionEvent::RequestContext {
            session_id: session.into(),
            provider: provider.into(),
            model: model.into(),
            context_window: None,
        }
    }

    fn step(session: &str, input: u64, ttft: Option<u64>, gen: Option<u64>) -> SessionEvent {
        serde_json::from_value(serde_json::json!({
            "type": "step_ended",
            "session_id": session,
            "turn": 1,
            "step": 1,
            "usage": Usage { input, output: 5, ..Default::default() },
            "first_token_ms": ttft,
            "generation_ms": gen,
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn calls_are_recorded_per_model_and_local_models_marked() {
        let events = EventService::new();
        let state = AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        };
        let mut recorder = Recorder::default();
        let now = 40 * DAY_MS;
        // A step before any model is known is not counted.
        assert_eq!(recorder.call(&step("s1", 1, None, None), now), None);
        for (event, at) in [
            (started("s1", "anthropic", "claude"), now),
            (step("s1", 100, Some(200), Some(800)), now),
            (step("s1", 50, Some(100), Some(400)), now - 10 * DAY_MS),
            (started("s2", "ollama", "llama3"), now),
            (step("s2", 10, None, None), now - DAY_MS),
            (step("s1", 7, Some(1), Some(1)), now - 35 * DAY_MS),
        ] {
            if let Some(call) = recorder.call(&event, at) {
                db::model_calls::record(&state.db, &call).await.unwrap();
            }
        }
        let week = stats(&state, 7, now).await.unwrap();
        assert_eq!(week.models.len(), 2);
        let claude = &week.models[0];
        assert_eq!(
            (claude.model.as_str(), claude.calls, claude.input),
            ("claude", 1, 100)
        );
        assert_eq!(claude.avg_latency_ms, Some(1000));
        assert_eq!(claude.avg_first_token_ms, Some(200));
        assert!(!claude.local);
        let local = &week.models[1];
        assert!(local.local);
        assert_eq!(local.avg_latency_ms, None);

        let month = stats(&state, 30, now).await.unwrap();
        assert_eq!(month.models[0].calls, 2);
        assert_eq!(month.models[0].avg_latency_ms, Some(750));
        // The call 35 days old was dropped.
        let all = db::model_calls::totals(&state.db, 0).await.unwrap();
        assert_eq!(all.iter().map(|t| t.calls).sum::<u64>(), 3);

        let bad = stats(&state, 3, now).await.unwrap_err();
        assert_eq!(bad.code, Some("stats_days_invalid"));
    }
}
