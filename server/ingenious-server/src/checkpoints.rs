//! Checkpoint retention (#506): the setting, and the pruning that runs at
//! start and once a day in every repository the host knows.

use std::sync::Arc;
use std::time::Duration;

use api_types::CheckpointRetention;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};

use crate::{projects::ApiFailure, state::AppState};

const SETTING: &str = "checkpoint-retention";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/settings/checkpoints", get(read).put(save))
}

/// The saved retention, or the default.
pub async fn retention(state: &AppState) -> CheckpointRetention {
    match db::get_setting(&state.db, SETTING).await {
        Ok(Some(text)) => serde_json::from_str(&text).unwrap_or_default(),
        _ => CheckpointRetention::default(),
    }
}

async fn read(State(state): State<Arc<AppState>>) -> Json<CheckpointRetention> {
    Json(retention(&state).await)
}

/// Saves the retention and prunes by it at once.
async fn save(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CheckpointRetention>,
) -> Result<Json<CheckpointRetention>, ApiFailure> {
    if body.days > 3650 || body.count > 10_000 {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "keep checkpoints for at most 3650 days and 10000 a session",
        ));
    }
    let text = serde_json::to_string(&body).map_err(|e| ApiFailure::internal(e.to_string()))?;
    db::set_setting(&state.db, SETTING, &text)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    prune_all(&state).await;
    Ok(Json(body))
}

/// Prunes every known repository by the saved retention; how many went.
pub async fn prune_all(state: &AppState) -> usize {
    let keep = retention(state).await;
    let Ok(projects) = db::recent_projects(&state.db, 100_000).await else {
        return 0;
    };
    let now = services::projects::now_ms() / 1000;
    let mut removed = 0;
    for project in projects {
        let path = project.path;
        removed += tokio::task::spawn_blocking(move || {
            let dir = std::path::Path::new(&path);
            if !git::is_repository(dir) {
                return 0;
            }
            git::prune_checkpoints(dir, keep.days, keep.count, now).unwrap_or_else(|err| {
                tracing::warn!(%err, folder = %path, "checkpoints not pruned");
                0
            })
        })
        .await
        .unwrap_or(0);
    }
    removed
}

/// Prunes now and then once a day while the host runs.
pub fn spawn(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(DAY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            let removed = prune_all(&state).await;
            if removed > 0 {
                tracing::info!(removed, "old checkpoints pruned");
            }
        }
    });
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

    #[tokio::test]
    async fn the_retention_is_saved_and_checked() {
        let state = state().await;
        let Json(first) = read(State(state.clone())).await;
        assert_eq!(first, CheckpointRetention::default());
        let keep = CheckpointRetention { days: 7, count: 0 };
        let Json(saved) = save(State(state.clone()), Json(keep)).await.unwrap();
        assert_eq!(saved, keep);
        let Json(again) = read(State(state.clone())).await;
        assert_eq!(again, keep);
        let wild = save(
            State(state),
            Json(CheckpointRetention {
                days: 99_999,
                count: 1,
            }),
        )
        .await;
        assert_eq!(
            wild.unwrap_err().into_response().status(),
            StatusCode::BAD_REQUEST
        );
    }
}
