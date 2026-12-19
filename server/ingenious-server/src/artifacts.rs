//! Artifact pages (PRD 2.0 §11): `/a/{id}` serves a page the agent
//! published, and `/a/{id}/v/{version}` one of its earlier versions, under
//! a policy that keeps them apart from the app. Every publish is added to
//! the database's index, and the API lists artifacts, their versions and
//! restores an old version.

use std::sync::Arc;

use api_types::{
    Artifact, ArtifactFolder, ArtifactFolderRequest, ArtifactFromTemplate, ArtifactKind,
    ArtifactVersion, CreateArtifactFromTemplateRequest, MoveArtifactRequest, SessionEvent,
};
use axum::{
    extract::{Path, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
    Json, Router,
};
use services::artifacts::{self, ArtifactError};
use tokio::sync::broadcast;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/a/{id}", get(page))
        .route("/a/{id}/page", get(frame))
        .route("/a/{id}/v/{version}", get(version_page))
}

/// The API, under `/api`.
pub fn api_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/artifacts", get(list))
        .route("/artifacts/{id}/versions", get(list_versions))
        .route("/artifacts/{id}/versions/{version}/restore", post(restore))
        .route("/artifacts/{id}/folder", put(move_artifact))
        .route("/artifacts/from-template", post(from_template))
        .route("/artifact-folders", get(list_folders).post(create_folder))
        .route(
            "/artifact-folders/{id}",
            patch(rename_folder).delete(delete_folder),
        )
}

impl From<ArtifactError> for ApiFailure {
    fn from(err: ArtifactError) -> Self {
        let status = match &err {
            ArtifactError::Invalid(_) => StatusCode::BAD_REQUEST,
            ArtifactError::NotFound(_) => StatusCode::NOT_FOUND,
            ArtifactError::Conflict { .. } => StatusCode::CONFLICT,
            ArtifactError::Io(why) => {
                tracing::error!(%why, "cannot store an artifact");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiFailure::new(status, err.to_string())
    }
}

fn summary(row: db::artifacts::ArtifactRow, shared: bool) -> Artifact {
    Artifact {
        url: artifacts::url(&row.id),
        kind: ArtifactKind::parse(&row.kind),
        id: row.id,
        title: row.title,
        version: u32::try_from(row.version).unwrap_or(u32::MAX),
        session_id: row.session_id,
        created_at: row.created_at,
        updated_at: row.updated_at,
        opened_at: row.opened_at,
        // Every artifact here was published on this host; artifacts others
        // share with the user are not listed here.
        owned: true,
        shared,
        folder_id: row.folder_id,
    }
}

pub(crate) fn db_failure(err: db::DbError) -> ApiFailure {
    ApiFailure::internal(err.to_string())
}

fn folder(row: db::artifacts::FolderRow) -> ArtifactFolder {
    ArtifactFolder {
        id: row.id,
        name: row.name,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

/// The longest folder name kept.
const NAME_LIMIT: usize = 120;

/// A folder name trimmed, or 400 when it is blank or too long.
fn folder_name(request: &ArtifactFolderRequest) -> Result<String, ApiFailure> {
    let name = request.name.trim();
    if name.is_empty() {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "a folder needs a name",
        ));
    }
    if name.chars().count() > NAME_LIMIT {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("a folder name is at most {NAME_LIMIT} characters"),
        ));
    }
    Ok(name.to_owned())
}

fn new_folder_id() -> Result<String, ApiFailure> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| ApiFailure::internal("cannot make a folder id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn no_folder(id: &str) -> ApiFailure {
    ApiFailure::new(StatusCode::NOT_FOUND, format!("there is no folder {id}"))
}

/// Every folder, by name.
async fn list_folders(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<ArtifactFolder>>, ApiFailure> {
    let rows = db::artifacts::list_folders(&state.db)
        .await
        .map_err(db_failure)?;
    Ok(Json(rows.into_iter().map(folder).collect()))
}

/// Adds a folder.
async fn create_folder(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ArtifactFolderRequest>,
) -> Result<(StatusCode, Json<ArtifactFolder>), ApiFailure> {
    let now = services::projects::now_ms() as i64;
    let row = db::artifacts::FolderRow {
        id: new_folder_id()?,
        name: folder_name(&request)?,
        created_at: now,
        updated_at: now,
    };
    db::artifacts::create_folder(&state.db, &row)
        .await
        .map_err(db_failure)?;
    Ok((StatusCode::CREATED, Json(folder(row))))
}

/// Renames a folder.
async fn rename_folder(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<ArtifactFolderRequest>,
) -> Result<Json<ArtifactFolder>, ApiFailure> {
    let name = folder_name(&request)?;
    let now = services::projects::now_ms() as i64;
    if !db::artifacts::rename_folder(&state.db, &id, &name, now)
        .await
        .map_err(db_failure)?
    {
        return Err(no_folder(&id));
    }
    let row = db::artifacts::get_folder(&state.db, &id)
        .await
        .map_err(db_failure)?
        .ok_or_else(|| no_folder(&id))?;
    Ok(Json(folder(row)))
}

/// Deletes a folder; its artifacts move back to the top level.
async fn delete_folder(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    if db::artifacts::delete_folder(&state.db, &id)
        .await
        .map_err(db_failure)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(no_folder(&id))
    }
}

/// The name a kind is stored and published under.
fn kind_name(kind: ArtifactKind) -> &'static str {
    match kind {
        ArtifactKind::Doc => "doc",
        ArtifactKind::Slides => "slides",
        ArtifactKind::Sheet => "sheet",
        ArtifactKind::Design => "design",
        ArtifactKind::Dashboard => "dashboard",
        ArtifactKind::Whiteboard => "whiteboard",
        ArtifactKind::Other => "other",
    }
}

/// Starts a new artifact from its kind's template, in a new chat whose
/// agent is asked to fill it in (issue #456).
async fn from_template(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateArtifactFromTemplateRequest>,
) -> Result<(StatusCode, Json<ArtifactFromTemplate>), ApiFailure> {
    let kind = kind_name(request.kind);
    let title = request.title.trim().to_owned();
    if title.is_empty() {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "a new artifact needs a title",
        ));
    }
    let html = artifacts::template(kind, &title).ok_or_else(|| {
        ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("there is no template for {kind}"),
        )
    })?;
    if let Some(folder_id) = &request.folder_id {
        db::artifacts::get_folder(&state.db, folder_id)
            .await
            .map_err(db_failure)?
            .ok_or_else(|| no_folder(folder_id))?;
    }
    let Json(mut session) = crate::projects::create_chat(State(state.clone()), None).await?;
    let now = services::projects::now_ms() as i64;
    let session_id = session.id.clone();
    let page_title = title.clone();
    let stored = blocking(move || {
        artifacts::publish(
            &artifacts::default_root(),
            artifacts::Publish {
                session_id: &session_id,
                id: None,
                base: None,
                title: &page_title,
                html: &html,
                kind: Some(kind),
            },
            now,
        )
    })
    .await??;
    artifacts::index(&state.db, &stored)
        .await
        .map_err(db_failure)?;
    if let Some(folder_id) = &request.folder_id {
        db::artifacts::move_to_folder(&state.db, &stored.id, Some(folder_id))
            .await
            .map_err(db_failure)?;
    }
    // The chat is named after the page it fills in.
    db::touch_session(&state.db, &session.id, Some(&title), now)
        .await
        .map_err(db_failure)?;
    session.title = title.clone();
    let message = artifacts::template_message(&stored, request.brief.as_deref());
    if let Err(err) = services::projects::record_message(&state.db, &session.id, &message).await {
        tracing::warn!(%err, session = %session.id, "cannot record a template session's message");
    }
    if let Err(err) = state.agent.send_message(&session.id, &message) {
        state.events.publish(SessionEvent::Error {
            session_id: session.id.clone(),
            message: format!("The session could not start: {err}"),
        });
    }
    let row = db::artifacts::get(&state.db, &stored.id)
        .await
        .map_err(db_failure)?
        .ok_or_else(|| ApiFailure::internal("the new artifact is not indexed"))?;
    Ok((
        StatusCode::CREATED,
        Json(ArtifactFromTemplate {
            artifact: summary(row, false),
            session,
        }),
    ))
}

/// Moves an artifact into a folder, or back to the top level.
async fn move_artifact(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<MoveArtifactRequest>,
) -> Result<Json<Artifact>, ApiFailure> {
    if let Some(folder_id) = &request.folder_id {
        db::artifacts::get_folder(&state.db, folder_id)
            .await
            .map_err(db_failure)?
            .ok_or_else(|| no_folder(folder_id))?;
    }
    let missing = || ApiFailure::new(StatusCode::NOT_FOUND, format!("there is no artifact {id}"));
    if !db::artifacts::move_to_folder(&state.db, &id, request.folder_id.as_deref())
        .await
        .map_err(db_failure)?
    {
        return Err(missing());
    }
    let row = db::artifacts::get(&state.db, &id)
        .await
        .map_err(db_failure)?
        .ok_or_else(missing)?;
    Ok(Json(described(&state, row).await?))
}

pub(crate) async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiFailure> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|err| ApiFailure::internal(err.to_string()))
}

/// Every artifact, most recently published first.
async fn list(State(state): State<Arc<AppState>>) -> Result<Json<Vec<Artifact>>, ApiFailure> {
    let rows = db::artifacts::list(&state.db)
        .await
        .map_err(|err| ApiFailure::internal(err.to_string()))?;
    let shared: std::collections::HashSet<String> = db::artifacts::shared_ids(&state.db)
        .await
        .map_err(db_failure)?
        .into_iter()
        .collect();
    Ok(Json(
        rows.into_iter()
            .map(|row| {
                let is_shared = shared.contains(&row.id);
                summary(row, is_shared)
            })
            .collect(),
    ))
}

/// The listing, for other modules' tests.
#[cfg(test)]
pub(crate) async fn tests_list(state: Arc<AppState>) -> Json<Vec<Artifact>> {
    list(State(state)).await.unwrap()
}

/// The artifact as the API shows it, with whether it has a link.
pub(crate) async fn described(
    state: &AppState,
    row: db::artifacts::ArtifactRow,
) -> Result<Artifact, ApiFailure> {
    let shared = db::artifacts::share_of(&state.db, &row.id)
        .await
        .map_err(db_failure)?
        .is_some();
    Ok(summary(row, shared))
}

/// The versions of artifact `id`, oldest first.
async fn list_versions(Path(id): Path<String>) -> Result<Json<Vec<ArtifactVersion>>, ApiFailure> {
    let key = id.clone();
    let found = blocking(move || artifacts::versions(&artifacts::default_root(), &key)).await?;
    let versions = found.ok_or_else(|| {
        ApiFailure::new(StatusCode::NOT_FOUND, format!("there is no artifact {id}"))
    })?;
    Ok(Json(
        versions
            .into_iter()
            .map(|v| ArtifactVersion {
                url: format!("{}/v/{}", artifacts::url(&id), v.version),
                version: v.version,
                session_id: v.session_id,
                created_at: v.created_at,
                restored_from: v.restored_from,
            })
            .collect(),
    ))
}

/// Makes an old version current again, as a new version.
async fn restore(
    State(state): State<Arc<AppState>>,
    Path((id, version)): Path<(String, u32)>,
) -> Result<Json<Artifact>, ApiFailure> {
    let now = services::projects::now_ms() as i64;
    let stored =
        blocking(move || artifacts::restore(&artifacts::default_root(), &id, version, now))
            .await??;
    let failed = |err: db::DbError| ApiFailure::internal(err.to_string());
    artifacts::index(&state.db, &stored).await.map_err(failed)?;
    let row = db::artifacts::get(&state.db, &stored.id)
        .await
        .map_err(failed)?
        .ok_or_else(|| ApiFailure::internal("the restored artifact is not indexed"))?;
    Ok(Json(described(&state, row).await?))
}

/// The current page of artifact `id`, or 404. Opening it is noted for the
/// Artifacts screen.
///
/// This is the host's own page around the artifact: it shows the page in
/// a sandboxed frame from `/a/{id}/page` and answers its connector calls
/// (#460).
async fn page(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let key = id.clone();
    let found = tokio::task::spawn_blocking(move || {
        artifacts::read(&artifacts::default_root(), &key).map(|(stored, _)| stored.title)
    })
    .await
    .ok()
    .flatten();
    let Some(title) = found else {
        return serve(None);
    };
    let now = services::projects::now_ms() as i64;
    if let Err(err) = db::artifacts::mark_opened(&state.db, &id, now).await {
        tracing::warn!(%err, "cannot note that an artifact was opened");
    }
    crate::artifact_tools::host_page(&id, &title)
}

/// Artifact `id`'s own page, as `/a/{id}` frames it, with the script that
/// lets it call connector tools through the host page.
async fn frame(Path(id): Path<String>) -> Response {
    let found = tokio::task::spawn_blocking(move || {
        artifacts::read(&artifacts::default_root(), &id).map(|(_, html)| html)
    })
    .await
    .ok()
    .flatten();
    serve(found.map(|html| crate::artifact_tools::with_bridge(&html)))
}

/// Version `version` of artifact `id`, or 404.
async fn version_page(Path((id, version)): Path<(String, u32)>) -> Response {
    let found = tokio::task::spawn_blocking(move || {
        artifacts::read_version(&artifacts::default_root(), &id, version)
    })
    .await
    .ok()
    .flatten();
    serve(found)
}

pub(crate) fn serve(html: Option<String>) -> Response {
    let Some(html) = html else {
        return (StatusCode::NOT_FOUND, "no such artifact").into_response();
    };
    let mut response = html.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(artifacts::CONTENT_SECURITY_POLICY),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// Adds the artifact a publish event names to the index.
pub async fn record(state: &AppState, event: &SessionEvent) {
    let SessionEvent::ArtifactPublished { artifact_id, .. } = event else {
        return;
    };
    let id = artifact_id.clone();
    let found =
        tokio::task::spawn_blocking(move || artifacts::read(&artifacts::default_root(), &id))
            .await
            .ok()
            .flatten();
    let Some((stored, _)) = found else {
        tracing::warn!(%artifact_id, "a published artifact is missing from the data folder");
        return;
    };
    if let Err(err) = artifacts::index(&state.db, &stored).await {
        tracing::warn!(%err, %artifact_id, "cannot index an artifact");
    }
}

/// Indexes artifacts as they are published, for as long as the server runs.
pub fn spawn(state: Arc<AppState>) {
    let mut rx = state.events.subscribe();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(envelope) => record(&state, &envelope.event).await,
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "the artifact index fell behind");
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

    struct NoModel;
    impl agent::model::ModelClient for NoModel {
        fn stream(
            &self,
            _: agent::model::ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<agent::model::ModelEvent, agent::model::ModelError>>
        {
            tokio::sync::mpsc::channel(1).1
        }
    }

    #[tokio::test]
    async fn a_template_starts_an_artifact_in_a_chat_that_fills_it() {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(NoModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let none = from_template(
            State(state.clone()),
            Json(CreateArtifactFromTemplateRequest {
                kind: ArtifactKind::Other,
                title: "Page".into(),
                folder_id: None,
                brief: None,
            }),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(none.into_response().status(), StatusCode::BAD_REQUEST);

        let (_, Json(folder)) = create_folder(
            State(state.clone()),
            Json(ArtifactFolderRequest {
                name: "Plans".into(),
            }),
        )
        .await
        .unwrap();
        let (status, Json(made)) = from_template(
            State(state.clone()),
            Json(CreateArtifactFromTemplateRequest {
                kind: ArtifactKind::Whiteboard,
                title: "Launch ideas".into(),
                folder_id: Some(folder.id.clone()),
                brief: Some("Ideas for the launch".into()),
            }),
        )
        .await
        .unwrap();
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(made.artifact.kind, ArtifactKind::Whiteboard);
        assert_eq!(made.artifact.title, "Launch ideas");
        assert_eq!(made.artifact.session_id, made.session.id);
        assert_eq!(made.artifact.folder_id.as_deref(), Some(folder.id.as_str()));

        let (_, html) = artifacts::read(&artifacts::default_root(), &made.artifact.id).unwrap();
        assert!(html.contains("<h1>Launch ideas</h1>"), "{html}");
        assert_eq!(made.session.title, "Launch ideas");
        let chat = db::get_session(&state.db, &made.session.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            chat.title, "Launch ideas",
            "the chat is named after the page"
        );
    }

    #[tokio::test]
    async fn folders_are_made_renamed_filled_and_deleted() {
        let state = state().await;
        db::artifacts::upsert(
            &state.db,
            db::artifacts::ArtifactRow {
                id: "a1".into(),
                title: "Plan".into(),
                version: 1,
                session_id: "s1".into(),
                created_at: 1,
                updated_at: 1,
                kind: "doc".into(),
                opened_at: None,
                folder_id: None,
            },
        )
        .await
        .unwrap();
        let blank = create_folder(
            State(state.clone()),
            Json(ArtifactFolderRequest { name: "  ".into() }),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(blank.into_response().status(), StatusCode::BAD_REQUEST);

        let (status, Json(made)) = create_folder(
            State(state.clone()),
            Json(ArtifactFolderRequest {
                name: " Reports ".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(made.name, "Reports");

        let Json(renamed) = rename_folder(
            State(state.clone()),
            Path(made.id.clone()),
            Json(ArtifactFolderRequest {
                name: "Plans".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(renamed.name, "Plans");

        let Json(moved) = move_artifact(
            State(state.clone()),
            Path("a1".into()),
            Json(MoveArtifactRequest {
                folder_id: Some(made.id.clone()),
            }),
        )
        .await
        .unwrap();
        assert_eq!(moved.folder_id.as_deref(), Some(made.id.as_str()));

        let nowhere = move_artifact(
            State(state.clone()),
            Path("a1".into()),
            Json(MoveArtifactRequest {
                folder_id: Some("missing".into()),
            }),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(nowhere.into_response().status(), StatusCode::NOT_FOUND);

        let status = delete_folder(State(state.clone()), Path(made.id.clone()))
            .await
            .unwrap();
        assert_eq!(status, StatusCode::NO_CONTENT);
        let Json(listed) = list(State(state.clone())).await.unwrap();
        assert_eq!(listed[0].folder_id, None);
        let Json(folders) = list_folders(State(state.clone())).await.unwrap();
        assert!(folders.is_empty());
    }

    #[tokio::test]
    async fn a_published_page_is_served_sandboxed_and_indexed() {
        let state = state().await;
        let root = artifacts::default_root();
        let stored = artifacts::publish(
            &root,
            artifacts::Publish {
                session_id: "s1",
                id: None,
                base: None,
                title: "Report",
                html: "<h1>Hi</h1>",
                kind: Some("dashboard"),
            },
            5,
        )
        .unwrap();
        record(
            &state,
            &SessionEvent::ArtifactPublished {
                session_id: "s1".into(),
                call_id: "c1".into(),
                artifact_id: stored.id.clone(),
                title: stored.title.clone(),
                version: stored.version,
                url: artifacts::url(&stored.id),
            },
        )
        .await;
        let row = db::artifacts::get(&state.db, &stored.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.title, "Report");

        let shell = page(State(state.clone()), Path(stored.id.clone())).await;
        assert_eq!(shell.status(), StatusCode::OK);
        let shell = axum::body::to_bytes(shell.into_body(), usize::MAX)
            .await
            .unwrap();
        let shell = String::from_utf8(shell.to_vec()).unwrap();
        assert!(
            shell.contains(&format!("src=\"/a/{}/page\"", stored.id)),
            "{shell}"
        );

        let response = frame(Path(stored.id.clone())).await;
        assert_eq!(response.status(), StatusCode::OK);
        let policy = response.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .to_owned();
        assert!(policy.starts_with("sandbox allow-scripts"), "{policy}");
        assert!(policy.contains("connect-src 'none'"), "{policy}");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body = String::from_utf8(body.to_vec()).unwrap();
        assert!(body.starts_with("<script>"), "{body}");
        assert!(body.contains("window.ingenious=Object.freeze"));
        assert!(body.ends_with("</script><h1>Hi</h1>"), "{body}");

        let restored = restore(State(state.clone()), Path((stored.id.clone(), 1)))
            .await
            .unwrap()
            .0;
        assert_eq!(restored.version, 2);
        let versions = list_versions(Path(stored.id.clone())).await.unwrap().0;
        assert_eq!(
            versions
                .iter()
                .map(|v| (v.version, v.restored_from, v.url.clone()))
                .collect::<Vec<_>>(),
            vec![
                (1, None, format!("/a/{}/v/1", stored.id)),
                (2, Some(1), format!("/a/{}/v/2", stored.id)),
            ]
        );
        let listed = list(State(state.clone())).await.unwrap().0;
        assert_eq!(listed[0].version, 2, "the index follows the restore");
        assert_eq!(listed[0].kind, ArtifactKind::Dashboard);
        assert!(listed[0].opened_at.is_some(), "opening the page is noted");
        let old = version_page(Path((stored.id.clone(), 1))).await;
        assert_eq!(old.status(), StatusCode::OK);
        assert!(restore(State(state.clone()), Path((stored.id.clone(), 7)))
            .await
            .is_err());

        let missing = page(State(state.clone()), Path("nope".into())).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }
}
