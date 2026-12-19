//! The owner's side of artifact comments (PRD 2.0 §11, issue #459). The
//! owner replies to and resolves threads, including those left through a
//! link, and sends a thread to the agent with the artifact it is about. A
//! comment the owner writes that mentions `@agent` is sent at once. Only the
//! owner's own comments do that: a comment left through a link never starts
//! work, so whoever holds the link cannot direct the agent.

use std::sync::Arc;

use api_types::{ArtifactComment, OwnerArtifactCommentRequest, ResolveArtifactCommentRequest};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use db::artifacts::{ArtifactRow, CommentRow};

use crate::{
    artifact_shares::{existing, BODY_LIMIT},
    artifacts::db_failure,
    projects::ApiFailure,
    state::AppState,
};

/// The name the owner's comments carry; the app shows them as the owner's.
const OWNER: &str = "owner";

pub(crate) fn comment_of(row: CommentRow) -> ArtifactComment {
    ArtifactComment {
        id: row.id,
        author: row.author,
        body: row.body,
        created_at: row.created_at,
        parent_id: row.parent_id,
        resolved: row.resolved_at.is_some(),
        by_owner: row.by_owner,
        sent_session_id: row.sent_session_id,
    }
}

/// Whether `body` mentions the agent: `@agent` as a word of its own, in any
/// case.
pub(crate) fn mentions_agent(body: &str) -> bool {
    let lower = body.to_lowercase();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-');
    lower.match_indices("@agent").any(|(at, found)| {
        let before = lower[..at].chars().next_back();
        let after = lower[at + found.len()..].chars().next();
        !word(before) && !word(after)
    })
}

fn no_comment(id: i64) -> ApiFailure {
    ApiFailure::new(StatusCode::NOT_FOUND, format!("there is no comment {id}"))
}

/// The message a thread is sent to the agent as: the artifact it is about
/// and the thread, with the comment being sent marked. Comments left through
/// a link are quoted as what their authors wrote.
pub(crate) fn prompt_for(artifact: &ArtifactRow, thread: &[CommentRow], sent: i64) -> String {
    let mut text = format!(
        "A comment on the artifact \"{}\" (id {}, version {}) is for you. \
         Read the artifact, then do what the comment asks; publish any change \
         as a new version of this artifact.\n\nThe thread:\n",
        artifact.title, artifact.id, artifact.version
    );
    for comment in thread {
        let who = if comment.by_owner {
            "Me".to_owned()
        } else {
            format!("{} (through the artifact's link)", comment.author)
        };
        let mark = if comment.id == sent {
            " [this one]"
        } else {
            ""
        };
        let quoted = comment.body.replace('\n', "\n> ");
        text.push_str(&format!("\n{who}{mark}:\n> {quoted}\n"));
    }
    text
}

/// Sends the thread `comment_id` is in to the agent: into the session that
/// made the artifact when that session is still there, or into a new chat.
/// Returns the session it went to.
pub(crate) async fn send_to_agent(
    state: &Arc<AppState>,
    artifact: &ArtifactRow,
    comment_id: i64,
) -> Result<String, ApiFailure> {
    let thread = db::artifacts::thread(&state.db, &artifact.id, comment_id)
        .await
        .map_err(db_failure)?;
    if thread.is_empty() {
        return Err(no_comment(comment_id));
    }
    let message = prompt_for(artifact, &thread, comment_id);
    let session_id = match services::projects::get_session(&state.db, &artifact.session_id).await {
        Ok(session) => session.id,
        Err(_) => {
            let Json(chat) = crate::projects::create_chat(State(state.clone()), None).await?;
            chat.id
        }
    };
    crate::routes::ensure_open(state, &session_id).await;
    if let Err(err) = services::projects::record_message(&state.db, &session_id, &message).await {
        tracing::warn!(%err, %session_id, "cannot record a comment sent to the agent");
    }
    state
        .agent
        .send_message(&session_id, &message)
        .map_err(|err| ApiFailure::new(StatusCode::CONFLICT, err.to_string()))?;
    db::artifacts::mark_sent(&state.db, &artifact.id, comment_id, &session_id)
        .await
        .map_err(db_failure)?;
    Ok(session_id)
}

/// The owner leaves a comment or a reply; one that mentions `@agent` goes
/// to the agent at once.
pub(crate) async fn owner_comment(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<OwnerArtifactCommentRequest>,
) -> Result<(StatusCode, Json<ArtifactComment>), ApiFailure> {
    let artifact = existing(&state, &id).await?;
    let body = request.body.trim();
    if body.is_empty() || body.chars().count() > BODY_LIMIT {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("a comment holds 1 to {BODY_LIMIT} characters"),
        ));
    }
    let now = services::projects::now_ms() as i64;
    let mut saved =
        db::artifacts::add_reply(&state.db, &id, request.parent_id, OWNER, body, true, now)
            .await
            .map_err(db_failure)?
            .ok_or_else(|| no_comment(request.parent_id.unwrap_or_default()))?;
    if mentions_agent(body) {
        saved.sent_session_id = Some(send_to_agent(&state, &artifact, saved.id).await?);
    }
    Ok((StatusCode::CREATED, Json(comment_of(saved))))
}

/// Resolves the thread a comment is in, or opens it again, and gives back
/// the thread's first comment, which carries the mark.
pub(crate) async fn resolve(
    State(state): State<Arc<AppState>>,
    Path((id, comment_id)): Path<(String, i64)>,
    Json(request): Json<ResolveArtifactCommentRequest>,
) -> Result<Json<ArtifactComment>, ApiFailure> {
    existing(&state, &id).await?;
    let at = request
        .resolved
        .then(|| services::projects::now_ms() as i64);
    if !db::artifacts::set_resolved(&state.db, &id, comment_id, at)
        .await
        .map_err(db_failure)?
    {
        return Err(no_comment(comment_id));
    }
    let thread = db::artifacts::thread(&state.db, &id, comment_id)
        .await
        .map_err(db_failure)?;
    let first = thread
        .into_iter()
        .next()
        .ok_or_else(|| no_comment(comment_id))?;
    Ok(Json(comment_of(first)))
}

/// Sends a comment's thread to the agent and gives the comment back with the
/// session it went to.
pub(crate) async fn send(
    State(state): State<Arc<AppState>>,
    Path((id, comment_id)): Path<(String, i64)>,
) -> Result<Json<ArtifactComment>, ApiFailure> {
    let artifact = existing(&state, &id).await?;
    let session_id = send_to_agent(&state, &artifact, comment_id).await?;
    let mut row = db::artifacts::comment(&state.db, &id, comment_id)
        .await
        .map_err(db_failure)?
        .ok_or_else(|| no_comment(comment_id))?;
    row.sent_session_id = Some(session_id);
    Ok(Json(comment_of(row)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::response::IntoResponse;
    use services::{artifacts, EventService};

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

    async fn published(state: &AppState) -> String {
        let stored = artifacts::publish(
            &artifacts::default_root(),
            artifacts::Publish {
                session_id: "gone",
                id: None,
                base: None,
                title: "Roadmap",
                html: "<!doctype html><p>v1</p>",
                kind: Some("doc"),
            },
            1,
        )
        .unwrap();
        artifacts::index(&state.db, &stored).await.unwrap();
        stored.id
    }

    fn says(body: &str, parent_id: Option<i64>) -> Json<OwnerArtifactCommentRequest> {
        Json(OwnerArtifactCommentRequest {
            body: body.into(),
            parent_id,
        })
    }

    #[test]
    fn only_a_word_of_its_own_mentions_the_agent() {
        assert!(mentions_agent("@agent tighten this"));
        assert!(mentions_agent("Could you, @Agent, look?"));
        assert!(mentions_agent("ask @AGENT"));
        assert!(!mentions_agent("mail me@agent.example"));
        assert!(!mentions_agent("@agents are busy"));
        assert!(!mentions_agent("no mention"));
    }

    #[test]
    fn the_prompt_names_the_artifact_and_quotes_link_comments() {
        let artifact = ArtifactRow {
            id: "a1".into(),
            title: "Roadmap".into(),
            version: 3,
            session_id: "s".into(),
            created_at: 1,
            updated_at: 1,
            kind: "doc".into(),
            opened_at: None,
            folder_id: None,
        };
        let row = |id, author: &str, body: &str, by_owner| CommentRow {
            id,
            artifact_id: "a1".into(),
            author: author.into(),
            body: body.into(),
            created_at: id,
            parent_id: (id > 1).then_some(1),
            resolved_at: None,
            sent_session_id: None,
            by_owner,
        };
        let text = prompt_for(
            &artifact,
            &[
                row(1, "Sam", "Q3 is wrong\nit says May", false),
                row(2, OWNER, "Fix the date", true),
            ],
            2,
        );
        assert!(text.contains("\"Roadmap\" (id a1, version 3)"));
        assert!(text.contains("Sam (through the artifact's link):\n> Q3 is wrong\n> it says May"));
        assert!(text.contains("Me [this one]:\n> Fix the date"));
    }

    #[tokio::test]
    async fn the_owner_replies_resolves_and_a_failed_send_marks_nothing() {
        let state = state().await;
        let id = published(&state).await;
        let (made, Json(first)) = owner_comment(
            State(state.clone()),
            Path(id.clone()),
            says(" Tighten the intro ", None),
        )
        .await
        .unwrap();
        assert_eq!(made, StatusCode::CREATED);
        assert!(first.by_owner);
        assert_eq!(first.body, "Tighten the intro");
        let (_, Json(reply)) = owner_comment(
            State(state.clone()),
            Path(id.clone()),
            says("And the summary", Some(first.id)),
        )
        .await
        .unwrap();
        assert_eq!(reply.parent_id, Some(first.id));

        let missing = owner_comment(State(state.clone()), Path(id.clone()), says("Hi", Some(99)))
            .await
            .err()
            .unwrap();
        assert_eq!(missing.into_response().status(), StatusCode::NOT_FOUND);

        let Json(done) = resolve(
            State(state.clone()),
            Path((id.clone(), reply.id)),
            Json(ResolveArtifactCommentRequest { resolved: true }),
        )
        .await
        .unwrap();
        assert_eq!(done.id, first.id);
        assert!(done.resolved);
        let got = db::artifacts::comment(&state.db, &id, first.id)
            .await
            .unwrap()
            .unwrap();
        assert!(got.resolved_at.is_some());

        // No model is set up here, so no chat can start: the send fails
        // and the comment is not marked as sent.
        let refused = send(State(state.clone()), Path((id.clone(), first.id)))
            .await
            .err()
            .unwrap();
        assert!(refused.into_response().status().is_client_error());
        let got = db::artifacts::comment(&state.db, &id, first.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(got.sent_session_id, None);
    }
}
