//! Artifact pages (PRD 2.0 §11): `/a/{id}` serves a page the agent
//! published, and `/a/{id}/v/{version}` one of its earlier versions, under
//! a policy that keeps them apart from the app. Every publish is added to
//! the database's index, and the API lists artifacts, their versions and
//! restores an old version.

use std::sync::Arc;

use api_types::{Artifact, ArtifactKind, ArtifactVersion, SessionEvent};
use axum::{
    extract::{Path, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use services::artifacts::{self, ArtifactError};
use tokio::sync::broadcast;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/a/{id}", get(page))
        .route("/a/{id}/v/{version}", get(version_page))
}

/// The API, under `/api`.
pub fn api_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/artifacts", get(list))
        .route("/artifacts/{id}/versions", get(list_versions))
        .route("/artifacts/{id}/versions/{version}/restore", post(restore))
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

fn summary(row: db::artifacts::ArtifactRow) -> Artifact {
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
        // Every artifact here was published on this host; sharing by link
        // and artifacts shared with the user come with issue #458.
        owned: true,
        shared: false,
    }
}

async fn blocking<T: Send + 'static>(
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
    Ok(Json(rows.into_iter().map(summary).collect()))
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
    Ok(Json(summary(row)))
}

/// The current page of artifact `id`, or 404. Opening it is noted for the
/// Artifacts screen.
async fn page(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let key = id.clone();
    let found = tokio::task::spawn_blocking(move || {
        artifacts::read(&artifacts::default_root(), &key).map(|(_, html)| html)
    })
    .await
    .ok()
    .flatten();
    if found.is_some() {
        let now = services::projects::now_ms() as i64;
        if let Err(err) = db::artifacts::mark_opened(&state.db, &id, now).await {
            tracing::warn!(%err, "cannot note that an artifact was opened");
        }
    }
    serve(found)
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

fn serve(html: Option<String>) -> Response {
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

        let response = page(State(state.clone()), Path(stored.id.clone())).await;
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
        assert_eq!(&body[..], b"<h1>Hi</h1>");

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
