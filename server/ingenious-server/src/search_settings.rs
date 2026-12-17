//! A chat's search settings (PRD 2.0 §7, issue #465): Speed, Balanced or
//! Quality, which cap the pages one answer may fetch and their tokens.

use std::sync::Arc;

use api_types::SearchSettings;
use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};

use crate::{projects::ApiFailure, state::AppState};

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/sessions/{id}/search-mode", get(settings).put(save))
}

/// `GET /api/sessions/{id}/search-mode`: the chat's search settings.
async fn settings(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<SearchSettings> {
    Ok(Json(
        services::search_settings::settings(&state.db, &id).await?,
    ))
}

/// `PUT /api/sessions/{id}/search-mode`: saves the chat's search settings; they
/// apply from its next answer.
async fn save(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SearchSettings>,
) -> ApiResult<SearchSettings> {
    let saved = services::search_settings::save(&state.db, &id, &body).await?;
    crate::routes::ensure_open(&state, &id).await;
    state.agent.set_search_mode(&id, Some(saved.mode));
    Ok(Json(saved))
}

/// Gives an opened chat its saved search mode.
pub(crate) async fn restore(state: &AppState, session_id: &str) {
    match services::search_settings::settings(&state.db, session_id).await {
        Ok(saved) => {
            state.agent.set_search_mode(session_id, Some(saved.mode));
        }
        Err(err) => tracing::warn!(%err, %session_id, "cannot read the chat's search mode"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use api_types::SearchMode;
    use axum::{http::StatusCode, response::IntoResponse};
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
    async fn a_chat_starts_balanced_and_a_saved_mode_reaches_the_agent() {
        let state = state().await;
        let root = std::env::temp_dir().join(format!("ig-search-chat-{}", std::process::id()));
        let chat = db::create_chat_session(&state.db, &root, "Chat", 1, None)
            .await
            .unwrap();
        crate::routes::ensure_open(&state, &chat.id).await;
        assert_eq!(
            state.agent.search_mode(&chat.id),
            Some(SearchMode::Balanced)
        );
        let Json(read) = settings(State(state.clone()), Path(chat.id.clone()))
            .await
            .unwrap();
        assert_eq!(read.mode, SearchMode::Balanced);

        let speed = SearchSettings {
            mode: SearchMode::Speed,
        };
        let Json(saved) = save(
            State(state.clone()),
            Path(chat.id.clone()),
            Json(speed.clone()),
        )
        .await
        .unwrap();
        assert_eq!(saved, speed);
        assert_eq!(state.agent.search_mode(&chat.id), Some(SearchMode::Speed));
        let Json(read) = settings(State(state.clone()), Path(chat.id.clone()))
            .await
            .unwrap();
        assert_eq!(read, speed);
    }

    #[tokio::test]
    async fn a_project_session_has_no_search_settings() {
        let state = state().await;
        let project = db::upsert_project(&state.db, "/tmp/ig-search-route", "p", 1)
            .await
            .unwrap();
        let session = db::create_session_with(&state.db, &project.id, "Plan", 1, None)
            .await
            .unwrap();
        let refused = settings(State(state.clone()), Path(session.id.clone()))
            .await
            .err()
            .unwrap();
        assert_eq!(refused.into_response().status(), StatusCode::BAD_REQUEST);
        crate::routes::ensure_open(&state, &session.id).await;
        assert_eq!(state.agent.search_mode(&session.id), None);
    }
}
