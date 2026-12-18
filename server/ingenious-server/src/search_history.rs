//! Search history and suggested follow-ups (PRD 2.0 §7, issue #471).
//!
//! Every web search the agent runs and every media search the user runs is
//! kept in this machine's database, where the user can browse it and clear
//! it; nothing sends it anywhere. After an answer in a chat, the chat's
//! model suggests up to three follow-up questions.

use std::sync::Arc;

use api_types::{SearchHistoryEntry, SessionEvent, SessionKind, TurnEndReason};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get},
    Json, Router,
};
use tokio::sync::broadcast;

use crate::{projects::ApiFailure, state::AppState};

/// The most searches the history page lists.
const LIST_LIMIT: i64 = 200;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/search-history", get(list).delete(clear))
        .route("/search-history/{id}", delete(remove))
}

/// `GET /api/search-history`: the newest searches first.
async fn list(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<SearchHistoryEntry>>, ApiFailure> {
    let rows = db::search_history::list(&state.db, LIST_LIMIT)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, session_id, query, kind, at)| SearchHistoryEntry {
                id,
                session_id,
                query,
                kind,
                at,
            })
            .collect(),
    ))
}

/// `DELETE /api/search-history`: forgets every search.
async fn clear(State(state): State<Arc<AppState>>) -> Result<StatusCode, ApiFailure> {
    db::search_history::clear(&state.db)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /api/search-history/{id}`: forgets one search.
async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiFailure> {
    if db::search_history::remove(&state.db, id)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiFailure::new(StatusCode::NOT_FOUND, "no such search")
            .code("search_history_not_found"))
    }
}

/// Keeps a search in the history; a failure is logged, not returned.
pub(crate) async fn record(state: &AppState, session_id: &str, query: &str, kind: &str) {
    let query = query.trim();
    if query.is_empty() {
        return;
    }
    let at = services::projects::now_ms() as i64;
    let session = db::get_session(&state.db, session_id)
        .await
        .ok()
        .flatten()
        .map(|s| s.id);
    if let Err(err) = db::search_history::add(&state.db, session.as_deref(), query, kind, at).await
    {
        tracing::warn!(%err, "cannot keep the search in the history");
    }
}

async fn is_chat(state: &AppState, session_id: &str) -> bool {
    services::projects::get_session(&state.db, session_id)
        .await
        .is_ok_and(|session| session.kind == SessionKind::Chat)
}

/// Acts on one session event: keeps an agent's web search, and after a
/// chat's answer asks for follow-ups.
async fn observe(state: &Arc<AppState>, event: &SessionEvent) {
    match event {
        SessionEvent::ToolCall {
            session_id,
            name,
            args,
            ..
        } if name == agent::tools::WEB_SEARCH => {
            if let Some(query) = args["query"].as_str() {
                record(state, session_id, query, "web").await;
            }
        }
        SessionEvent::TurnEnded {
            session_id,
            reason: TurnEndReason::Completed,
            ..
        } if is_chat(state, session_id).await => {
            let state = state.clone();
            let session_id = session_id.clone();
            tokio::spawn(async move {
                if let Err(err) = state.agent.suggest_follow_ups(&session_id).await {
                    tracing::warn!(%err, %session_id, "no follow-up questions");
                }
            });
        }
        _ => {}
    }
}

/// Watches session events for as long as the server runs.
pub fn spawn(state: Arc<AppState>) {
    let mut rx = state.events.subscribe();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(envelope) => observe(&state, &envelope.event).await,
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(
                        skipped,
                        "search history fell behind; session events dropped"
                    );
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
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
    async fn an_agent_search_is_kept_and_the_history_clears() {
        let state = state().await;
        let root = std::env::temp_dir().join(format!("ig-history-{}", std::process::id()));
        let chat = db::create_chat_session(&state.db, &root, "Chat", 1, None)
            .await
            .unwrap();
        observe(
            &state,
            &SessionEvent::ToolCall {
                session_id: chat.id.clone(),
                call_id: "c1".into(),
                name: agent::tools::WEB_SEARCH.into(),
                args: serde_json::json!({ "query": "rust async runtimes" }),
                turn: 1,
                step: 1,
            },
        )
        .await;
        observe(
            &state,
            &SessionEvent::ToolCall {
                session_id: chat.id.clone(),
                call_id: "c2".into(),
                name: "web_fetch".into(),
                args: serde_json::json!({ "url": "https://example.org" }),
                turn: 1,
                step: 2,
            },
        )
        .await;
        record(&state, "gone", "red fox", "images").await;
        let Json(listed) = list(State(state.clone())).await.unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[1].query, "rust async runtimes");
        assert_eq!(listed[1].session_id.as_deref(), Some(chat.id.as_str()));
        assert_eq!(listed[0].session_id, None);

        assert_eq!(
            remove(State(state.clone()), Path(listed[0].id))
                .await
                .unwrap(),
            StatusCode::NO_CONTENT
        );
        assert!(remove(State(state.clone()), Path(listed[0].id))
            .await
            .is_err());
        clear(State(state.clone())).await.unwrap();
        let Json(listed) = list(State(state.clone())).await.unwrap();
        assert!(listed.is_empty());
    }
}
