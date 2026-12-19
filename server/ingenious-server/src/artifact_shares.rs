//! Links to artifacts (PRD 2.0 §11, issue #458). An artifact has at most
//! one link, and the link's role says what whoever opens it may do: a
//! viewer only sees the page, a commenter also leaves comments and an
//! editor also publishes new versions. The routes under
//! `/api/shared/artifacts/{token}` are open without pairing, so each one
//! checks the role itself, and none returns the artifact's own id.
//! Revoking the link stops every one of them at once.

use std::sync::Arc;

use api_types::{
    ArtifactComment, ArtifactShare, EditSharedArtifactRequest, NewArtifactCommentRequest,
    ShareArtifactRequest, ShareRole, SharedArtifact, SharedArtifactSource,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Response,
    routing::{get, post},
    Json, Router,
};
use services::artifacts;

use crate::{
    artifact_comments::comment_of,
    artifacts::{blocking, db_failure, serve},
    projects::ApiFailure,
    state::AppState,
};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/artifacts/{id}/share",
            get(get_share).post(share).delete(revoke),
        )
        .route(
            "/artifacts/{id}/comments",
            get(owner_comments).post(crate::artifact_comments::owner_comment),
        )
        .route(
            "/artifacts/{id}/comments/{comment_id}/resolve",
            post(crate::artifact_comments::resolve),
        )
        .route(
            "/artifacts/{id}/comments/{comment_id}/send",
            post(crate::artifact_comments::send),
        )
        .route("/shared/artifacts/{token}", get(shared))
        .route("/shared/artifacts/{token}/page", get(shared_page))
        .route(
            "/shared/artifacts/{token}/comments",
            get(shared_comments).post(comment),
        )
        .route("/shared/artifacts/{token}/source", get(source).put(edit))
}

/// The longest comment and author name a link takes.
pub(crate) const BODY_LIMIT: usize = 4000;
const AUTHOR_LIMIT: usize = 80;

fn link(row: db::artifacts::ArtifactShareRow) -> ArtifactShare {
    ArtifactShare {
        token: row.token,
        role: ShareRole::parse(&row.role),
        created_at: row.created_at,
    }
}

fn no_artifact(id: &str) -> ApiFailure {
    ApiFailure::new(StatusCode::NOT_FOUND, format!("there is no artifact {id}"))
}

/// A revoked or made-up link gets the same answer, so a link reveals
/// nothing about artifacts it does not open.
fn no_link() -> ApiFailure {
    ApiFailure::new(
        StatusCode::NOT_FOUND,
        "this link was revoked or never existed",
    )
    .code("share_link_revoked")
}

fn not_allowed(what: &str) -> ApiFailure {
    ApiFailure::new(StatusCode::FORBIDDEN, format!("this link cannot {what}"))
        .code("share_role_forbids")
}

pub(crate) async fn existing(
    state: &AppState,
    id: &str,
) -> Result<db::artifacts::ArtifactRow, ApiFailure> {
    db::artifacts::get(&state.db, id)
        .await
        .map_err(db_failure)?
        .ok_or_else(|| no_artifact(id))
}

/// The link with `token` and the artifact it opens.
async fn opened(
    state: &AppState,
    token: &str,
) -> Result<(ShareRole, db::artifacts::ArtifactRow), ApiFailure> {
    let share = db::artifacts::share_by_token(&state.db, token)
        .await
        .map_err(db_failure)?
        .ok_or_else(no_link)?;
    let row = db::artifacts::get(&state.db, &share.artifact_id)
        .await
        .map_err(db_failure)?
        .ok_or_else(no_link)?;
    Ok((ShareRole::parse(&share.role), row))
}

fn shown(role: ShareRole, row: &db::artifacts::ArtifactRow) -> SharedArtifact {
    SharedArtifact {
        title: row.title.clone(),
        kind: api_types::ArtifactKind::parse(&row.kind),
        version: u32::try_from(row.version).unwrap_or(u32::MAX),
        updated_at: row.updated_at,
        role,
    }
}

/// The artifact's link, if it has one.
async fn get_share(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Option<ArtifactShare>>, ApiFailure> {
    existing(&state, &id).await?;
    let row = db::artifacts::share_of(&state.db, &id)
        .await
        .map_err(db_failure)?;
    Ok(Json(row.map(link)))
}

/// Makes the artifact's link with the role asked for, or gives the link
/// it has that role.
async fn share(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<ShareArtifactRequest>,
) -> Result<Json<ArtifactShare>, ApiFailure> {
    let now = services::projects::now_ms() as i64;
    db::artifacts::share(&state.db, &id, request.role.as_str(), now)
        .await
        .map_err(db_failure)?
        .map(|row| Json(link(row)))
        .ok_or_else(|| no_artifact(&id))
}

/// Revokes the artifact's link.
async fn revoke(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    existing(&state, &id).await?;
    db::artifacts::revoke_share(&state.db, &id)
        .await
        .map_err(db_failure)?;
    Ok(StatusCode::NO_CONTENT)
}

/// The comments left on the artifact through its link, for its owner.
async fn owner_comments(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<ArtifactComment>>, ApiFailure> {
    existing(&state, &id).await?;
    let rows = db::artifacts::comments(&state.db, &id)
        .await
        .map_err(db_failure)?;
    Ok(Json(rows.into_iter().map(comment_of).collect()))
}

/// What the link opens: the title, kind, version and role.
async fn shared(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
) -> Result<Json<SharedArtifact>, ApiFailure> {
    let (role, row) = opened(&state, &token).await?;
    Ok(Json(shown(role, &row)))
}

/// The page itself, served with the same locked-down policy as `/a/{id}`.
async fn shared_page(State(state): State<Arc<AppState>>, Path(token): Path<String>) -> Response {
    let Ok((_, row)) = opened(&state, &token).await else {
        return serve(None);
    };
    let found = tokio::task::spawn_blocking(move || {
        artifacts::read(&artifacts::default_root(), &row.id).map(|(_, html)| html)
    })
    .await
    .ok()
    .flatten();
    serve(found)
}

/// The comments, for a commenter or editor link.
async fn shared_comments(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
) -> Result<Json<Vec<ArtifactComment>>, ApiFailure> {
    let (role, row) = opened(&state, &token).await?;
    if !role.can_comment() {
        return Err(not_allowed("see comments"));
    }
    let rows = db::artifacts::comments(&state.db, &row.id)
        .await
        .map_err(db_failure)?;
    Ok(Json(rows.into_iter().map(comment_of).collect()))
}

/// Leaves a comment through a commenter or editor link.
async fn comment(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
    Json(request): Json<NewArtifactCommentRequest>,
) -> Result<(StatusCode, Json<ArtifactComment>), ApiFailure> {
    let (role, row) = opened(&state, &token).await?;
    if !role.can_comment() {
        return Err(not_allowed("comment"));
    }
    let author = request.author.trim();
    let body = request.body.trim();
    if author.is_empty() || author.chars().count() > AUTHOR_LIMIT {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("give a name of at most {AUTHOR_LIMIT} characters"),
        ));
    }
    if body.is_empty() || body.chars().count() > BODY_LIMIT {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("a comment holds 1 to {BODY_LIMIT} characters"),
        ));
    }
    let now = services::projects::now_ms() as i64;
    let saved = db::artifacts::add_reply(
        &state.db,
        &row.id,
        request.parent_id,
        author,
        body,
        false,
        now,
    )
    .await
    .map_err(db_failure)?
    .ok_or_else(|| ApiFailure::new(StatusCode::NOT_FOUND, "there is no such comment to answer"))?;
    Ok((StatusCode::CREATED, Json(comment_of(saved))))
}

/// The page's source and version, for an editor link.
async fn source(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
) -> Result<Json<SharedArtifactSource>, ApiFailure> {
    let (role, row) = opened(&state, &token).await?;
    if !role.can_edit() {
        return Err(not_allowed("edit"));
    }
    let id = row.id.clone();
    let (stored, html) = blocking(move || artifacts::read(&artifacts::default_root(), &id))
        .await?
        .ok_or_else(no_link)?;
    Ok(Json(SharedArtifactSource {
        html,
        version: stored.version,
    }))
}

/// Publishes a new version through an editor link. The version is
/// recorded against the session that published the artifact last.
async fn edit(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
    Json(request): Json<EditSharedArtifactRequest>,
) -> Result<Json<SharedArtifact>, ApiFailure> {
    let (role, row) = opened(&state, &token).await?;
    if !role.can_edit() {
        return Err(not_allowed("edit"));
    }
    let now = services::projects::now_ms() as i64;
    let (id, session_id, title) = (row.id.clone(), row.session_id.clone(), row.title.clone());
    let stored = blocking(move || {
        artifacts::publish(
            &artifacts::default_root(),
            artifacts::Publish {
                session_id: &session_id,
                id: Some(&id),
                base: Some(request.base_version),
                title: &title,
                html: &request.html,
                kind: None,
            },
            now,
        )
    })
    .await??;
    artifacts::index(&state.db, &stored)
        .await
        .map_err(db_failure)?;
    let updated = db::artifacts::get(&state.db, &stored.id)
        .await
        .map_err(db_failure)?
        .ok_or_else(no_link)?;
    Ok(Json(shown(role, &updated)))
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

    async fn published(state: &AppState) -> String {
        let stored = artifacts::publish(
            &artifacts::default_root(),
            artifacts::Publish {
                session_id: "s1",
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

    fn status(failure: ApiFailure) -> StatusCode {
        failure.into_response().status()
    }

    async fn link_with(state: &Arc<AppState>, id: &str, role: ShareRole) -> String {
        let Json(made) = share(
            State(state.clone()),
            Path(id.to_owned()),
            Json(ShareArtifactRequest { role }),
        )
        .await
        .unwrap();
        assert_eq!(made.role, role);
        made.token
    }

    fn note(body: &str) -> Json<NewArtifactCommentRequest> {
        Json(NewArtifactCommentRequest {
            author: "Sam".into(),
            body: body.into(),
            parent_id: None,
        })
    }

    #[tokio::test]
    async fn a_viewer_link_cannot_comment_or_edit() {
        let state = state().await;
        let id = published(&state).await;
        let token = link_with(&state, &id, ShareRole::Viewer).await;

        let Json(seen) = shared(State(state.clone()), Path(token.clone()))
            .await
            .unwrap();
        assert_eq!(seen.title, "Roadmap");
        assert_eq!(seen.role, ShareRole::Viewer);
        let page = shared_page(State(state.clone()), Path(token.clone())).await;
        assert_eq!(page.status(), StatusCode::OK);

        let refused = comment(State(state.clone()), Path(token.clone()), note("Hi"))
            .await
            .err()
            .unwrap();
        assert_eq!(status(refused), StatusCode::FORBIDDEN);
        let refused = source(State(state.clone()), Path(token.clone()))
            .await
            .err()
            .unwrap();
        assert_eq!(status(refused), StatusCode::FORBIDDEN);
        let refused = edit(
            State(state.clone()),
            Path(token),
            Json(EditSharedArtifactRequest {
                html: "<p>v2</p>".into(),
                base_version: 1,
            }),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(status(refused), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn a_commenter_comments_and_an_editor_publishes_until_revoked() {
        let state = state().await;
        let id = published(&state).await;
        let token = link_with(&state, &id, ShareRole::Commenter).await;
        let (made, Json(left)) = comment(
            State(state.clone()),
            Path(token.clone()),
            note("  Looks good  "),
        )
        .await
        .unwrap();
        assert_eq!(made, StatusCode::CREATED);
        assert_eq!(left.body, "Looks good");
        let blank = comment(State(state.clone()), Path(token.clone()), note(" "))
            .await
            .err()
            .unwrap();
        assert_eq!(status(blank), StatusCode::BAD_REQUEST);
        let Json(owner) = owner_comments(State(state.clone()), Path(id.clone()))
            .await
            .unwrap();
        assert_eq!(owner.len(), 1);
        let refused = source(State(state.clone()), Path(token.clone()))
            .await
            .err()
            .unwrap();
        assert_eq!(status(refused), StatusCode::FORBIDDEN);

        // Changing the role keeps the link.
        assert_eq!(link_with(&state, &id, ShareRole::Editor).await, token);
        let Json(page) = source(State(state.clone()), Path(token.clone()))
            .await
            .unwrap();
        assert_eq!(page.version, 1);
        let Json(after) = edit(
            State(state.clone()),
            Path(token.clone()),
            Json(EditSharedArtifactRequest {
                html: "<!doctype html><p>v2</p>".into(),
                base_version: 1,
            }),
        )
        .await
        .unwrap();
        assert_eq!(after.version, 2);
        let stale = edit(
            State(state.clone()),
            Path(token.clone()),
            Json(EditSharedArtifactRequest {
                html: "<p>v3</p>".into(),
                base_version: 1,
            }),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(status(stale), StatusCode::CONFLICT);

        let Json(listed) = crate::artifacts::tests_list(state.clone()).await;
        assert!(listed.iter().any(|a| a.id == id && a.shared));

        revoke(State(state.clone()), Path(id.clone()))
            .await
            .unwrap();
        let gone = shared(State(state.clone()), Path(token.clone()))
            .await
            .err()
            .unwrap();
        assert_eq!(status(gone), StatusCode::NOT_FOUND);
        let page = shared_page(State(state.clone()), Path(token)).await;
        assert_eq!(page.status(), StatusCode::NOT_FOUND);
        let Json(none) = get_share(State(state.clone()), Path(id)).await.unwrap();
        assert!(none.is_none());
    }
}
