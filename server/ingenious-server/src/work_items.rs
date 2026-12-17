//! HTTP API for work items (PRD 2.0 §8.1): list, create, read, change and
//! delete them, and read what changed.

use std::sync::Arc;

use api_types::{CreateWorkItemRequest, UpdateWorkItemRequest, WorkItem, WorkItemActivity};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use services::work_items::{self, WorkItemError};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/work-items", get(list).post(create))
        .route("/work-items/{id}", get(read).patch(update).delete(delete))
        .route("/work-items/{id}/activity", get(activity))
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
}
