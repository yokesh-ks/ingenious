//! Read-only links to a session (PRD §6.2 Session sharing). A link shows
//! the session's events, its backlog and then live, and nothing more: its
//! routes take no messages, approvals or answers, and its socket ignores
//! whatever is sent on it. The session's own id stays out of what the link
//! returns. Revoking the link stops its routes and closes its sockets.

use std::{sync::Arc, time::Duration};

use api_types::{SessionEnvelope, SessionShare, SharedSession};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::StatusCode,
    response::Response,
    routing::get,
    Json, Router,
};
use serde_json::Value;
use services::projects::ProjectError;
use tokio::sync::broadcast;

use crate::{
    projects::{ApiFailure, EventsPage, EventsQuery},
    state::AppState,
};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/sessions/{id}/share",
            get(get_share).post(share).delete(revoke),
        )
        .route("/shared/{token}", get(shared_session))
        .route("/shared/{token}/events", get(shared_events))
        .route("/shared/{token}/ws", get(shared_socket))
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

fn db_failure(err: db::DbError) -> ApiFailure {
    ApiFailure::from(ProjectError::from(err))
}

fn link(row: db::shares::ShareRow) -> SessionShare {
    SessionShare {
        token: row.token,
        created_at: row.created_at,
    }
}

/// The session's read-only link, if it has one.
async fn get_share(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Option<SessionShare>> {
    services::projects::get_session(&state.db, &id).await?;
    let row = db::shares::session_share(&state.db, &id)
        .await
        .map_err(db_failure)?;
    Ok(Json(row.map(link)))
}

/// Makes the session's read-only link, or returns the one it has.
async fn share(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<SessionShare> {
    db::shares::share_session(&state.db, &id, services::projects::now_ms())
        .await
        .map_err(db_failure)?
        .map(|row| Json(link(row)))
        .ok_or_else(|| ProjectError::NotFound.into())
}

/// Revokes the session's read-only link; it stops working at once.
async fn revoke(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    services::projects::get_session(&state.db, &id).await?;
    db::shares::revoke_share(&state.db, &id)
        .await
        .map_err(db_failure)?;
    Ok(StatusCode::NO_CONTENT)
}

/// The session a working link shows.
async fn session_for(state: &AppState, token: &str) -> Result<String, ApiFailure> {
    db::shares::shared_session(&state.db, token)
        .await
        .map_err(db_failure)?
        .ok_or_else(|| {
            ApiFailure::new(
                StatusCode::NOT_FOUND,
                "this link does not exist or was revoked",
            )
            .code("share_link_revoked")
        })
}

async fn shared_session(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
) -> ApiResult<SharedSession> {
    let id = session_for(&state, &token).await?;
    let session = services::projects::get_session(&state.db, &id).await?;
    let project_name = match &session.project_id {
        Some(project) => Some(
            services::projects::get_project(&state.db, project)
                .await?
                .name,
        ),
        None => None,
    };
    Ok(Json(SharedSession {
        title: session.title,
        project_name,
        running: state.agent.is_running(&id) || crate::remote::is_running(&id),
    }))
}

/// An event as the link shows it: addressed to the link, not the session.
fn readdressed(envelope: &SessionEnvelope, token: &str) -> Option<Value> {
    let mut value = serde_json::to_value(envelope).ok()?;
    value["session_id"] = Value::from(token);
    Some(value)
}

/// The session's logged events, paged like the session's own route.
async fn shared_events(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
    Query(query): Query<EventsQuery>,
) -> ApiResult<Vec<Value>> {
    let id = session_for(&state, &token).await?;
    let page = query
        .page()
        .map_err(|message| ApiFailure::new(StatusCode::BAD_REQUEST, message))?;
    let Some(log) = state.events.log().cloned() else {
        return Ok(Json(Vec::new()));
    };
    let events = tokio::task::spawn_blocking(move || match page {
        EventsPage::After(after) => log.events_after(&id, after),
        EventsPage::Before { before, limit } => log.events_before(&id, before, limit),
    })
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))?
    .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(
        events
            .iter()
            .filter_map(|envelope| readdressed(envelope, &token))
            .collect(),
    ))
}

/// How often an open link's socket checks that the link still works.
const REVOKE_CHECK: Duration = Duration::from_secs(2);

async fn shared_socket(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
) -> Result<Response, ApiFailure> {
    let id = session_for(&state, &token).await?;
    Ok(ws.on_upgrade(move |socket| watch(socket, state, token, id)))
}

/// Sends the session's live events until the viewer leaves or the link is
/// revoked. Nothing the viewer sends is acted on.
async fn watch(mut socket: WebSocket, state: Arc<AppState>, token: String, session_id: String) {
    let mut rx = state.events.subscribe();
    let mut check = tokio::time::interval(REVOKE_CHECK);
    check.tick().await;
    loop {
        tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                // Read-only: messages, approvals and answers are ignored.
                Some(Ok(_)) => {}
            },
            event = rx.recv() => match event {
                Ok(envelope) if envelope.event.session_id() == session_id => {
                    let Some(value) = readdressed(&envelope, &token) else {
                        continue;
                    };
                    if socket
                        .send(Message::Text(value.to_string().into()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
                Ok(_) => {}
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "shared session viewer fell behind; events dropped");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            },
            _ = check.tick() => {
                let works = matches!(
                    db::shares::shared_session(&state.db, &token).await,
                    Ok(Some(_))
                );
                if !works {
                    let _ = socket.send(Message::Close(None)).await;
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
