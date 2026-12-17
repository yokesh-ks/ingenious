//! HTTP API for a repository's workspace: the other repositories that
//! belong with it (PRD 2.0, #502).

use std::path::PathBuf;
use std::sync::Arc;

use agent::tools::{LinkedRoot, ToolBox};
use api_types::{Project, SetWorkspaceRequest};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use services::workspaces::{self, WorkspaceError};

use crate::{projects::ApiFailure, state::AppState};

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/projects/{id}/workspace", get(list).put(replace))
}

impl From<WorkspaceError> for ApiFailure {
    fn from(err: WorkspaceError) -> Self {
        match err {
            WorkspaceError::NotFound => ApiFailure::new(StatusCode::NOT_FOUND, err.to_string()),
            WorkspaceError::Invalid(_) => ApiFailure::new(StatusCode::BAD_REQUEST, err.to_string()),
            WorkspaceError::Project(e) => e.into(),
            WorkspaceError::Db(e) => {
                tracing::error!(error = %e, "database error");
                ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
            }
        }
    }
}

async fn list(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<Project>> {
    Ok(Json(workspaces::members(&state.db, &id).await?))
}

async fn replace(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SetWorkspaceRequest>,
) -> ApiResult<Vec<Project>> {
    Ok(Json(
        workspaces::set(&state.db, &id, &body.repository_ids).await?,
    ))
}

/// The name and folder of each other repository in the project's
/// workspace; none for a chat, or when they cannot be read.
pub(crate) async fn roots(state: &AppState, project_id: Option<&str>) -> Vec<(String, PathBuf)> {
    let Some(project_id) = project_id else {
        return Vec::new();
    };
    match workspaces::roots(&state.db, project_id).await {
        Ok(roots) => roots,
        Err(err) => {
            tracing::warn!(error = %err, "cannot read the workspace");
            Vec::new()
        }
    }
}

/// `tools`, able also to read the other repositories in the project's
/// workspace.
pub(crate) async fn with_workspace(
    state: &AppState,
    project_id: Option<&str>,
    tools: ToolBox,
) -> ToolBox {
    let linked: Vec<LinkedRoot> = roots(state, project_id)
        .await
        .into_iter()
        .map(|(name, path)| LinkedRoot { name, path })
        .collect();
    if linked.is_empty() {
        tools
    } else {
        tools.with_linked(linked)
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
    async fn a_workspace_is_set_listed_and_gives_a_session_the_other_folders() {
        let state = app_state().await;
        let dir = std::env::temp_dir().join(format!("ig-workspace-routes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut ids = Vec::new();
        for name in ["app", "api"] {
            std::fs::create_dir_all(dir.join(name).join(".git")).unwrap();
            let folder = dir.join(name).to_string_lossy().into_owned();
            let project = services::projects::open_project(&state.db, &folder)
                .await
                .unwrap();
            ids.push(project.id);
        }
        let body = SetWorkspaceRequest {
            repository_ids: vec![ids[1].clone()],
        };
        let Json(saved) = replace(State(state.clone()), Path(ids[0].clone()), Json(body))
            .await
            .unwrap();
        assert_eq!(saved.len(), 1);
        let Json(listed) = list(State(state.clone()), Path(ids[0].clone()))
            .await
            .unwrap();
        assert_eq!(listed, saved);
        let tools = with_workspace(&state, Some(&ids[0]), ToolBox::new(dir.join("app"))).await;
        let names: Vec<_> = tools.linked().iter().map(|r| r.name.clone()).collect();
        assert_eq!(names, ["api"]);
        assert!(roots(&state, None).await.is_empty());
        let body = SetWorkspaceRequest {
            repository_ids: vec![ids[0].clone()],
        };
        let refused = replace(State(state.clone()), Path(ids[0].clone()), Json(body))
            .await
            .unwrap_err();
        assert_eq!(refused.into_response().status(), StatusCode::BAD_REQUEST);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
