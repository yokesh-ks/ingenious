//! Branching a conversation (PRD 2.0 §7, issue #462). Editing one of the
//! user's messages starts a new session that carries on from just before it
//! with the edited text; asking for another reply does the same with the
//! message as it was. The original session stays as it is, and the app
//! switches between the sessions of one conversation.

use std::sync::Arc;

use api_types::{BranchSessionRequest, MessageSource, Session, SessionBranch, SessionEvent};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use services::log::LogRecord;

use crate::{
    projects::{ensure_idle, ApiFailure},
    state::AppState,
};

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/sessions/{id}/branch", post(branch))
        .route("/sessions/{id}/branches", get(branches))
}

/// The longest message a branch takes, as for any message.
const TEXT_LIMIT: usize = 100_000;

/// The text of the user's message `seq` in the session's log; `None` when
/// the log has no message the user typed there.
pub(crate) fn typed_message(records: &[LogRecord], seq: u64) -> Option<String> {
    records.iter().find_map(|record| match record {
        LogRecord::Event {
            seq: at,
            event:
                SessionEvent::UserMessage {
                    text,
                    source: MessageSource::Human,
                    ..
                },
            ..
        } if *at == seq => Some(text.clone()),
        _ => None,
    })
}

fn no_message() -> ApiFailure {
    ApiFailure::new(
        StatusCode::BAD_REQUEST,
        "the session has no message of yours to branch from there",
    )
}

/// Starts a branch of the session before message `seq` and sends the
/// edited text, or the message again, in it.
pub(crate) async fn branch(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<BranchSessionRequest>,
) -> ApiResult<Session> {
    ensure_idle(&state, &id, "branching")?;
    let records = match state.events.log() {
        Some(log) => log
            .read(&id)
            .map_err(|err| ApiFailure::internal(format!("could not read the session: {err}")))?,
        None => Vec::new(),
    };
    let original = typed_message(&records, request.seq).ok_or_else(no_message)?;
    let text = request.text.unwrap_or(original);
    if text.trim().is_empty() || text.chars().count() > TEXT_LIMIT {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("a message holds 1 to {TEXT_LIMIT} characters"),
        ));
    }
    let branch = services::branches::create_branch(&state.db, &id, request.seq).await?;
    let undo = |why: String| {
        let state = state.clone();
        let branch_id = branch.id.clone();
        async move {
            state.agent.close_session(&branch_id);
            if let Some(log) = state.events.log() {
                let _ = log.remove(&branch_id);
            }
            let _ = services::projects::delete_session(&state.db, &branch_id).await;
            why
        }
    };
    if let Some(log) = state.events.log() {
        if let Err(err) = log.fork_before(&id, &branch.id, request.seq) {
            let why = undo(format!("could not copy the session: {err}")).await;
            return Err(ApiFailure::internal(why));
        }
    }
    crate::routes::ensure_open(&state, &branch.id).await;
    if let Err(err) = services::projects::record_message(&state.db, &branch.id, &text).await {
        tracing::warn!(%err, session_id = %branch.id, "cannot record a branch's message");
    }
    if let Err(err) = state.agent.send_message(&branch.id, &text) {
        let why = undo(err.to_string()).await;
        return Err(ApiFailure::new(StatusCode::CONFLICT, why));
    }
    let session = services::projects::get_session(&state.db, &branch.id).await?;
    Ok(Json(session))
}

/// The sessions of the conversation this session is in.
pub(crate) async fn branches(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<SessionBranch>> {
    let rows = db::branches::group(&state.db, &id)
        .await
        .map_err(|err| ApiFailure::internal(err.to_string()))?;
    if rows.is_empty() {
        return Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            format!("there is no session {id}"),
        ));
    }
    Ok(Json(
        rows.into_iter()
            .map(|row| SessionBranch {
                session_id: row.session_id,
                project_id: row.project_id,
                title: row.title,
                created_at: row.created_at,
                seq: row.seq.map(|seq| seq as u64),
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

    fn said(text: &str, source: MessageSource) -> SessionEvent {
        SessionEvent::UserMessage {
            session_id: "s".into(),
            text: text.into(),
            source,
            images: Vec::new(),
        }
    }

    #[test]
    fn only_a_typed_message_is_found_at_its_number() {
        let records = vec![
            LogRecord::Event {
                seq: 1,
                ts: 0,
                event: said("plan a trip", MessageSource::Human),
            },
            LogRecord::Event {
                seq: 4,
                ts: 0,
                event: said("also Lisbon", MessageSource::Steering),
            },
        ];
        assert_eq!(typed_message(&records, 1).as_deref(), Some("plan a trip"));
        assert_eq!(typed_message(&records, 4), None);
        assert_eq!(typed_message(&records, 9), None);
    }

    #[tokio::test]
    async fn a_branch_needs_a_message_and_a_missing_session_has_none() {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let project = db::upsert_project(&state.db, "/tmp/ig-branch-route", "p", 1)
            .await
            .unwrap();
        let first = db::create_session_with(&state.db, &project.id, "Plan", 1, None)
            .await
            .unwrap();
        let refused = branch(
            State(state.clone()),
            Path(first.id.clone()),
            Json(BranchSessionRequest {
                seq: 3,
                text: Some("Plan it again".into()),
            }),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(refused.into_response().status(), StatusCode::BAD_REQUEST);

        let Json(group) = branches(State(state.clone()), Path(first.id.clone()))
            .await
            .unwrap();
        assert_eq!(group.len(), 1);
        assert_eq!(group[0].seq, None);
        let missing = branches(State(state), Path("missing".into()))
            .await
            .err()
            .unwrap();
        assert_eq!(missing.into_response().status(), StatusCode::NOT_FOUND);
    }
}
