//! HTTP API for work items (PRD 2.0 §8.1): list, create, read, change and
//! delete them, and read what changed; and each repository's workflow of
//! states (#484).

use std::sync::Arc;

use api_types::{
    CreateWorkItemRequest, CreateWorkStateRequest, ReorderWorkStatesRequest, UpdateWorkItemRequest,
    UpdateWorkStateRequest, WorkItem, WorkItemActivity, WorkState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, patch, put},
    Json, Router,
};
use services::work_items::{self, WorkItemError};
use services::work_states::{self, WorkStateError};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/work-items", get(list).post(create))
        .route("/work-items/{id}", get(read).patch(update).delete(delete))
        .route("/work-items/{id}/activity", get(activity))
        .route(
            "/projects/{id}/work-states",
            get(list_states).post(create_state),
        )
        .route("/projects/{id}/work-states/order", put(reorder_states))
        .route("/work-states/{id}", patch(update_state))
}

impl From<WorkStateError> for ApiFailure {
    fn from(err: WorkStateError) -> Self {
        let status = match &err {
            WorkStateError::NotFound | WorkStateError::NoRepository => StatusCode::NOT_FOUND,
            WorkStateError::Invalid(_) => StatusCode::BAD_REQUEST,
            WorkStateError::Db(e) => {
                tracing::error!(error = %e, "database error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiFailure::new(status, err.to_string())
    }
}

impl From<WorkItemError> for ApiFailure {
    fn from(err: WorkItemError) -> Self {
        let status = match &err {
            WorkItemError::NotFound => StatusCode::NOT_FOUND,
            WorkItemError::Invalid(_) => StatusCode::BAD_REQUEST,
            WorkItemError::Db(e) => {
                tracing::error!(error = %e, "database error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiFailure::new(status, err.to_string())
    }
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

/// Every work item, most recently changed first.
async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkItem>> {
    Ok(Json(work_items::list(&state.db).await?))
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateWorkItemRequest>,
) -> ApiResult<WorkItem> {
    Ok(Json(
        work_items::create(&state.db, body, services::projects::now_ms()).await?,
    ))
}

async fn read(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> ApiResult<WorkItem> {
    Ok(Json(work_items::get(&state.db, &id).await?))
}

async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateWorkItemRequest>,
) -> ApiResult<WorkItem> {
    Ok(Json(
        work_items::update(&state.db, &id, body, services::projects::now_ms()).await?,
    ))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_items::delete(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What changed in the item, oldest first.
async fn activity(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<WorkItemActivity>> {
    Ok(Json(work_items::activity(&state.db, &id).await?))
}

/// The repository's workflow in order; the default one on first read.
async fn list_states(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<WorkState>> {
    Ok(Json(
        work_states::list(&state.db, &id, services::projects::now_ms()).await?,
    ))
}

async fn create_state(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<CreateWorkStateRequest>,
) -> ApiResult<WorkState> {
    Ok(Json(
        work_states::create(&state.db, &id, body, services::projects::now_ms()).await?,
    ))
}

async fn update_state(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateWorkStateRequest>,
) -> ApiResult<WorkState> {
    Ok(Json(work_states::update(&state.db, &id, body).await?))
}

async fn reorder_states(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<ReorderWorkStatesRequest>,
) -> ApiResult<Vec<WorkState>> {
    Ok(Json(
        work_states::reorder(&state.db, &id, body, services::projects::now_ms()).await?,
    ))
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

    #[tokio::test]
    async fn the_api_creates_reads_changes_and_deletes_an_item() {
        let state = state().await;
        let Json(created) = create(
            State(state.clone()),
            Json(CreateWorkItemRequest {
                title: "Plan the release".into(),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        let Json(listed) = list(State(state.clone())).await.unwrap();
        assert_eq!(listed, vec![created.clone()]);
        let patch: UpdateWorkItemRequest =
            serde_json::from_str(r#"{"priority": "urgent"}"#).unwrap();
        let Json(changed) = update(State(state.clone()), Path(created.id.clone()), Json(patch))
            .await
            .unwrap();
        assert_eq!(changed.priority, api_types::WorkItemPriority::Urgent);
        let Json(log) = activity(State(state.clone()), Path(created.id.clone()))
            .await
            .unwrap();
        assert_eq!(
            log.iter().map(|a| a.field.as_str()).collect::<Vec<_>>(),
            vec!["created", "priority"]
        );
        assert_eq!(
            delete(State(state.clone()), Path(created.id.clone()))
                .await
                .unwrap(),
            StatusCode::NO_CONTENT
        );
        let missing = read(State(state.clone()), Path(created.id))
            .await
            .unwrap_err();
        assert_eq!(missing.into_response().status(), StatusCode::NOT_FOUND);
        let blank = create(State(state), Json(CreateWorkItemRequest::default()))
            .await
            .unwrap_err();
        assert_eq!(blank.into_response().status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn the_api_reads_and_changes_a_workflow() {
        let state = state().await;
        let project = db::upsert_project(&state.db, "/tmp/flow", "flow", 1)
            .await
            .unwrap()
            .id;
        let Json(states) = list_states(State(state.clone()), Path(project.clone()))
            .await
            .unwrap();
        assert_eq!(states.len(), 5);
        let Json(added) = create_state(
            State(state.clone()),
            Path(project.clone()),
            Json(CreateWorkStateRequest {
                name: "QA".into(),
                group: api_types::WorkStateGroup::Started,
            }),
        )
        .await
        .unwrap();
        let patch: UpdateWorkStateRequest = serde_json::from_str(r#"{"name": "Testing"}"#).unwrap();
        let Json(renamed) = update_state(State(state.clone()), Path(added.id.clone()), Json(patch))
            .await
            .unwrap();
        assert_eq!(renamed.name, "Testing");
        let mut ids: Vec<String> = states.iter().map(|s| s.id.clone()).collect();
        ids.insert(0, added.id.clone());
        let Json(ordered) = reorder_states(
            State(state.clone()),
            Path(project.clone()),
            Json(ReorderWorkStatesRequest { ids }),
        )
        .await
        .unwrap();
        assert_eq!(ordered[0].id, added.id);
        let missing = list_states(State(state.clone()), Path("nope".into()))
            .await
            .unwrap_err();
        assert_eq!(missing.into_response().status(), StatusCode::NOT_FOUND);
        let bad = update_state(
            State(state),
            Path(added.id),
            Json(UpdateWorkStateRequest {
                name: Some(" ".into()),
                group: None,
            }),
        )
        .await
        .unwrap_err();
        assert_eq!(bad.into_response().status(), StatusCode::BAD_REQUEST);
    }
}
