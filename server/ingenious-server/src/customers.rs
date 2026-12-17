//! HTTP API for customers and their links to work items (PRD 2.0 §8.1,
//! #495).

use std::sync::Arc;

use api_types::{Customer, LinkCustomerRequest, SaveCustomerRequest};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, put},
    Json, Router,
};
use services::customers::{self, CustomerError};

use crate::{projects::ApiFailure, state::AppState};

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/customers", get(list).post(create))
        .route("/customers/{id}", put(replace).delete(remove))
        .route("/work-items/{id}/customers", get(of_item).post(link))
        .route("/work-items/{id}/customers/{customer}", delete(unlink))
}

impl From<CustomerError> for ApiFailure {
    fn from(err: CustomerError) -> Self {
        match err {
            CustomerError::NotFound | CustomerError::ItemNotFound => {
                ApiFailure::new(StatusCode::NOT_FOUND, err.to_string())
            }
            CustomerError::Invalid(_) => ApiFailure::new(StatusCode::BAD_REQUEST, err.to_string()),
            CustomerError::Db(e) => {
                tracing::error!(error = %e, "database error");
                ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
            }
        }
    }
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Vec<Customer>> {
    Ok(Json(customers::list(&state.db).await?))
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveCustomerRequest>,
) -> ApiResult<Customer> {
    let now = services::projects::now_ms();
    Ok(Json(customers::save(&state.db, None, body, now).await?))
}

async fn replace(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveCustomerRequest>,
) -> ApiResult<Customer> {
    let now = services::projects::now_ms();
    Ok(Json(
        customers::save(&state.db, Some(&id), body, now).await?,
    ))
}

async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    customers::delete(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn of_item(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<Customer>> {
    Ok(Json(customers::of_item(&state.db, &id).await?))
}

async fn link(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<LinkCustomerRequest>,
) -> ApiResult<Vec<Customer>> {
    let now = services::projects::now_ms();
    Ok(Json(
        customers::link(&state.db, &id, &body.customer_id, now).await?,
    ))
}

async fn unlink(
    State(state): State<Arc<AppState>>,
    Path((id, customer)): Path<(String, String)>,
) -> ApiResult<Vec<Customer>> {
    Ok(Json(customers::unlink(&state.db, &id, &customer).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use api_types::CreateWorkItemRequest;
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
    async fn a_customer_is_made_linked_to_an_item_and_unlinked() {
        let state = state().await;
        let Json(ada) = create(
            State(state.clone()),
            Json(SaveCustomerRequest {
                name: "Ada".into(),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        let item = services::work_items::create(
            &state.db,
            CreateWorkItemRequest {
                title: "Invoice export".into(),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        let Json(linked) = link(
            State(state.clone()),
            Path(item.id.clone()),
            Json(LinkCustomerRequest {
                customer_id: ada.id.clone(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(linked.len(), 1);
        let Json(all) = list(State(state.clone())).await.unwrap();
        assert_eq!(all[0].item_count, 1);
        let Json(left) = unlink(
            State(state.clone()),
            Path((item.id.clone(), ada.id.clone())),
        )
        .await
        .unwrap();
        assert!(left.is_empty());
        let missing = link(
            State(state.clone()),
            Path(item.id.clone()),
            Json(LinkCustomerRequest {
                customer_id: "nope".into(),
            }),
        )
        .await
        .unwrap_err();
        assert_eq!(missing.into_response().status(), StatusCode::NOT_FOUND);
        let blank = create(State(state), Json(SaveCustomerRequest::default()))
            .await
            .unwrap_err();
        assert_eq!(blank.into_response().status(), StatusCode::BAD_REQUEST);
    }
}
