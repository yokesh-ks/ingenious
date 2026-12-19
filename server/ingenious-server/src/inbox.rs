//! The Activity Inbox (PRD 2.0 §6.2): lists events that may need the user
//! and records them from session events. New events reach open tabs as
//! `inbox_event` messages on the WebSocket.

use std::sync::Arc;

use api_types::{InboxEvent, InboxKind, Session, SessionEvent, SessionKind, TurnEndReason};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use services::projects::ProjectError;
use tokio::sync::broadcast;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/inbox", get(list))
        .route("/inbox/read-all", post(read_all))
        .route("/inbox/{id}/read", post(read))
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

fn db_failure(err: db::DbError) -> ApiFailure {
    ApiFailure::from(ProjectError::from(err))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Vec<InboxEvent>> {
    Ok(Json(
        services::inbox::list(&state.db).await.map_err(db_failure)?,
    ))
}

async fn read(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    if services::inbox::mark_read(&state.db, &id)
        .await
        .map_err(db_failure)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            "inbox event not found",
        ))
    }
}

async fn read_all(State(state): State<Arc<AppState>>) -> Result<StatusCode, ApiFailure> {
    services::inbox::mark_all_read(&state.db)
        .await
        .map_err(db_failure)?;
    Ok(StatusCode::NO_CONTENT)
}

/// The inbox kind a session event makes, if any.
fn kind_of(event: &SessionEvent) -> Option<InboxKind> {
    match event {
        SessionEvent::ApprovalRequested { .. } => Some(InboxKind::ApprovalRequested),
        SessionEvent::QuestionAsked { .. } => Some(InboxKind::AgentQuestion),
        SessionEvent::TurnEnded { reason, .. } => match reason {
            TurnEndReason::Completed => Some(InboxKind::RunFinished),
            TurnEndReason::Error { .. } => Some(InboxKind::RunFailed),
            // The user stopped it themselves.
            TurnEndReason::Interrupted => None,
        },
        _ => None,
    }
}

/// The app path that opens `session`.
fn session_link(session: &Session) -> String {
    match (&session.kind, &session.project_id) {
        (SessionKind::Project, Some(project)) => {
            format!("/repositories/{project}/sessions/{}", session.id)
        }
        _ => format!("/chats/{}", session.id),
    }
}

/// Records the inbox event `event` makes, if any. The event's title is the
/// session's title; the app words the rest from its kind.
pub async fn record(state: &AppState, event: &SessionEvent, now: i64) -> Option<InboxEvent> {
    let session_id = event.session_id();
    // An answered card no longer needs the user.
    if let SessionEvent::ApprovalResolved { call_id, .. }
    | SessionEvent::QuestionAnswered { call_id, .. } = event
    {
        if let Err(err) = services::inbox::mark_call_read(&state.db, session_id, call_id).await {
            tracing::warn!(%err, %session_id, "cannot mark an inbox event read");
        }
        return None;
    }
    let kind = kind_of(event)?;
    let call_id = match event {
        SessionEvent::ApprovalRequested { call_id, .. }
        | SessionEvent::QuestionAsked { call_id, .. } => Some(call_id.as_str()),
        _ => None,
    };
    let session = services::projects::get_session(&state.db, session_id)
        .await
        .ok()?;
    let link = session_link(&session);
    let about = services::inbox::About {
        link: Some(&link),
        session_id: Some(session_id),
        call_id,
    };
    match services::inbox::add(&state.db, kind, &session.title, about, now).await {
        Ok(event) => Some(event),
        Err(err) => {
            tracing::warn!(%err, %session_id, "cannot record an inbox event");
            None
        }
    }
}

/// Records inbox events from session events for as long as the server runs.
pub fn spawn(state: Arc<AppState>) {
    let mut rx = state.events.subscribe();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(envelope) => {
                    record(&state, &envelope.event, services::projects::now_ms()).await;
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "inbox fell behind; session events dropped");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

#[cfg(test)]
mod tests;
