//! HTTP API for where a project's sessions run their commands: the local
//! sandbox or a Docker container (PRD 2.0 §8.2, #516).

use std::sync::Arc;

use agent::docker::{self, DockerBackend};
use api_types::{ExecutionBackend, SetExecutionBackendRequest};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use services::projects;

use crate::{projects::ApiFailure, state::AppState};

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/projects/{id}/execution", get(read).put(replace))
}

fn db_failure(err: db::DbError) -> ApiFailure {
    tracing::error!(error = %err, "database error");
    ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, err.to_string())
}

async fn docker_available() -> bool {
    tokio::task::spawn_blocking(docker::available)
        .await
        .unwrap_or(false)
}

async fn read(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<ExecutionBackend> {
    projects::get_project(&state.db, &id).await?;
    let docker_image = db::execution::docker_image(&state.db, &id)
        .await
        .map_err(db_failure)?;
    Ok(Json(ExecutionBackend {
        docker_image,
        docker_available: docker_available().await,
    }))
}

async fn replace(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SetExecutionBackendRequest>,
) -> ApiResult<ExecutionBackend> {
    projects::get_project(&state.db, &id).await?;
    let image = checked_image(body.docker_image)?;
    db::execution::set_docker_image(&state.db, &id, image.as_deref())
        .await
        .map_err(db_failure)?;
    refresh_open_sessions(&state, &id).await;
    Ok(Json(ExecutionBackend {
        docker_image: image,
        docker_available: docker_available().await,
    }))
}

/// A Docker image name, trimmed; `None` for none or a blank one, 400 for
/// one that is not an image name.
pub(crate) fn checked_image(image: Option<String>) -> Result<Option<String>, ApiFailure> {
    let image = image
        .map(|image| image.trim().to_string())
        .filter(|image| !image.is_empty());
    if image
        .as_deref()
        .is_some_and(|image| !docker::valid_image(image))
    {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "that is not a Docker image name, such as rust:1.85 or node:22-slim",
        )
        .code("docker_image_invalid"));
    }
    Ok(image)
}

/// Gives the project's open sessions the new backend from their next
/// command.
async fn refresh_open_sessions(state: &AppState, project_id: &str) {
    let Ok(sessions) = projects::list_sessions(&state.db, project_id).await else {
        return;
    };
    let network = projects::get_project(&state.db, project_id)
        .await
        .map(|p| p.allow_network)
        .unwrap_or(false);
    for session in sessions {
        let Some(mut policy) = state.agent.policy(&session.id) else {
            continue;
        };
        policy.network = network;
        policy.docker = session_backend(state, &session.id).await;
        // The tools add their own read-only folders back.
        policy.read_only = Vec::new();
        let _ = state.agent.set_sandbox_policy(&session.id, policy);
    }
}

/// The Docker backend for the session: its bot's computer (#532) when a
/// bot works in it, otherwise its project's, if it chose one.
pub(crate) async fn session_backend(state: &AppState, session_id: &str) -> Option<DockerBackend> {
    if let Some(bot) = crate::bot_computer::owner(state, session_id).await {
        return crate::bot_computer::backend(&bot, session_id);
    }
    let project_id = projects::get_session(&state.db, session_id)
        .await
        .ok()?
        .project_id?;
    match db::execution::docker_image(&state.db, &project_id).await {
        Ok(image) => image.map(|image| DockerBackend {
            image,
            session_id: session_id.to_string(),
        }),
        Err(err) => {
            tracing::warn!(%err, %session_id, "cannot look up the project's execution backend");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::response::IntoResponse;
    use services::EventService;

    async fn app_state() -> Arc<AppState> {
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
    async fn a_repository_chooses_docker_and_its_sessions_run_there() {
        let state = app_state().await;
        let dir = std::env::temp_dir().join(format!("ig-execution-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        let project = projects::open_project(&state.db, &dir.to_string_lossy())
            .await
            .unwrap();
        let (session, folder) = projects::create_session(&state.db, &project.id, None)
            .await
            .unwrap();
        state
            .agent
            .open_session(&session.id, agent::tools::ToolBox::new(&folder));
        assert!(session_backend(&state, &session.id).await.is_none());

        let body = SetExecutionBackendRequest {
            docker_image: Some(" rust:1.85 ".into()),
        };
        let Json(saved) = replace(State(state.clone()), Path(project.id.clone()), Json(body))
            .await
            .unwrap();
        assert_eq!(saved.docker_image.as_deref(), Some("rust:1.85"));
        let policy = state.agent.policy(&session.id).unwrap();
        assert_eq!(policy.docker.map(|d| d.image).as_deref(), Some("rust:1.85"));
        assert_eq!(
            policy.writable,
            agent::sandbox::Policy::project(&folder).writable
        );

        let Json(read_back) = read(State(state.clone()), Path(project.id.clone()))
            .await
            .unwrap();
        assert_eq!(read_back.docker_image.as_deref(), Some("rust:1.85"));

        let body = SetExecutionBackendRequest {
            docker_image: Some("rust; rm -rf /".into()),
        };
        let refused = replace(State(state.clone()), Path(project.id.clone()), Json(body))
            .await
            .unwrap_err();
        assert_eq!(refused.into_response().status(), StatusCode::BAD_REQUEST);

        let body = SetExecutionBackendRequest { docker_image: None };
        let _ = replace(State(state.clone()), Path(project.id.clone()), Json(body))
            .await
            .unwrap();
        assert!(state.agent.policy(&session.id).unwrap().docker.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
