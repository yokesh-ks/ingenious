//! Artifact pages (PRD 2.0 §11): `/a/{id}` serves a page the agent
//! published, under a policy that keeps it apart from the app, and every
//! publish is added to the database's index.

use std::sync::Arc;

use api_types::SessionEvent;
use axum::{
    extract::Path,
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use tokio::sync::broadcast;

use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/a/{id}", get(page))
}

/// The page of artifact `id`, or 404.
async fn page(Path(id): Path<String>) -> Response {
    let found = tokio::task::spawn_blocking(move || {
        services::artifacts::read(&services::artifacts::default_root(), &id)
    })
    .await
    .ok()
    .flatten();
    let Some((_, html)) = found else {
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
        HeaderValue::from_static(services::artifacts::CONTENT_SECURITY_POLICY),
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
    let found = tokio::task::spawn_blocking(move || {
        services::artifacts::read(&services::artifacts::default_root(), &id)
    })
    .await
    .ok()
    .flatten();
    let Some((stored, _)) = found else {
        tracing::warn!(%artifact_id, "a published artifact is missing from the data folder");
        return;
    };
    if let Err(err) = services::artifacts::index(&state.db, &stored).await {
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
        let root = services::artifacts::default_root();
        let stored =
            services::artifacts::publish(&root, "s1", None, "Report", "<h1>Hi</h1>", 5).unwrap();
        record(
            &state,
            &SessionEvent::ArtifactPublished {
                session_id: "s1".into(),
                call_id: "c1".into(),
                artifact_id: stored.id.clone(),
                title: stored.title.clone(),
                version: stored.version,
                url: services::artifacts::url(&stored.id),
            },
        )
        .await;
        let row = db::artifacts::get(&state.db, &stored.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.title, "Report");

        let response = page(Path(stored.id.clone())).await;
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

        let missing = page(Path("nope".into())).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }
}
