//! HTTP API for work item automations and templates (PRD 2.0 §8.1, #494),
//! and the hook that runs the rules after an item is created or changed.

use std::sync::Arc;

use api_types::{
    SaveWorkAutomationRequest, SaveWorkTemplateRequest, UseWorkTemplateRequest, WorkAutomation,
    WorkAutomationRun, WorkItem, WorkTemplate,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use services::work_automations::{self as automations, AutomationError, Change};

use crate::{projects::ApiFailure, state::AppState};

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/work-automations", get(list).post(create))
        .route("/work-automations/runs", get(runs))
        .route("/work-automations/{id}", put(replace).delete(remove))
        .route("/work-templates", get(templates).post(create_template))
        .route(
            "/work-templates/{id}",
            put(replace_template).delete(remove_template),
        )
        .route("/work-templates/{id}/items", post(use_template))
}

impl From<AutomationError> for ApiFailure {
    fn from(err: AutomationError) -> Self {
        match err {
            AutomationError::Item(e) => e.into(),
            AutomationError::NotFound => ApiFailure::new(StatusCode::NOT_FOUND, err.to_string()),
            AutomationError::Invalid(_) => {
                ApiFailure::new(StatusCode::BAD_REQUEST, err.to_string())
            }
            AutomationError::Db(e) => {
                tracing::error!(error = %e, "database error");
                ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
            }
        }
    }
}

/// Runs the rules `change` to item `id` sets off, and returns the item as
/// they left it. A rule that fails is logged with why; the item's own
/// change stands either way.
pub async fn after(state: &AppState, change: Change, id: &str) -> Result<WorkItem, ApiFailure> {
    let running = |session: &str| state.agent.is_running(session);
    let now = services::projects::now_ms();
    let (item, _) = automations::run(&state.db, change, id, now, &running).await?;
    Ok(item)
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkAutomation>> {
    Ok(Json(automations::list(&state.db).await?))
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveWorkAutomationRequest>,
) -> ApiResult<WorkAutomation> {
    let now = services::projects::now_ms();
    Ok(Json(automations::save(&state.db, None, body, now).await?))
}

async fn replace(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveWorkAutomationRequest>,
) -> ApiResult<WorkAutomation> {
    let now = services::projects::now_ms();
    Ok(Json(
        automations::save(&state.db, Some(&id), body, now).await?,
    ))
}

async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    automations::delete(&state.db, false, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct RunsQuery {
    limit: Option<i64>,
}

async fn runs(
    State(state): State<Arc<AppState>>,
    Query(query): Query<RunsQuery>,
) -> ApiResult<Vec<WorkAutomationRun>> {
    let limit = query.limit.unwrap_or(100).clamp(1, 1000);
    Ok(Json(automations::runs(&state.db, limit).await?))
}

async fn templates(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkTemplate>> {
    Ok(Json(automations::templates(&state.db).await?))
}

async fn create_template(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveWorkTemplateRequest>,
) -> ApiResult<WorkTemplate> {
    let now = services::projects::now_ms();
    Ok(Json(
        automations::save_template(&state.db, None, body, now).await?,
    ))
}

async fn replace_template(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveWorkTemplateRequest>,
) -> ApiResult<WorkTemplate> {
    let now = services::projects::now_ms();
    Ok(Json(
        automations::save_template(&state.db, Some(&id), body, now).await?,
    ))
}

async fn remove_template(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    automations::delete(&state.db, true, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Makes an item from the template; the rules for new items run on it.
async fn use_template(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UseWorkTemplateRequest>,
) -> ApiResult<WorkItem> {
    let now = services::projects::now_ms();
    let made = automations::use_template(&state.db, &id, body, now).await?;
    Ok(Json(after(&state, Change::Created, &made.id).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use api_types::{
        AutomationAction, AutomationCondition, AutomationField, AutomationTrigger,
        CreateWorkItemRequest, UpdateWorkItemRequest, WorkItemPriority, WorkItemState,
    };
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
    async fn moving_an_item_to_done_archives_its_sessions_and_logs_the_run() {
        let state = state().await;
        let folder = std::env::temp_dir().join(format!("ig-automation-{}", std::process::id()));
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        let project = services::projects::open_project(&state.db, folder.to_str().unwrap())
            .await
            .unwrap();
        let (session, _) = services::projects::create_session(&state.db, &project.id, None)
            .await
            .unwrap();
        let Json(rule) = create(
            State(state.clone()),
            Json(SaveWorkAutomationRequest {
                name: "Close its session".into(),
                enabled: true,
                trigger: AutomationTrigger::StateChanged,
                conditions: vec![AutomationCondition {
                    field: AutomationField::State,
                    value: "done".into(),
                }],
                actions: vec![AutomationAction::ArchiveSessions],
            }),
        )
        .await
        .unwrap();
        let Json(item) = crate::work_items::create(
            State(state.clone()),
            Json(CreateWorkItemRequest {
                title: "Fix login".into(),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        db::work_items::link_session(
            &state.db,
            &db::work_items::SessionLinkRow {
                work_item_id: item.id.clone(),
                session_id: session.id.clone(),
                parent_session_id: None,
                linked_at: 1,
            },
        )
        .await
        .unwrap();

        let _ = crate::work_items::update(
            State(state.clone()),
            Path(item.id.clone()),
            Json(UpdateWorkItemRequest {
                state: Some(WorkItemState::Done),
                ..Default::default()
            }),
        )
        .await
        .unwrap();

        let after = services::projects::get_session(&state.db, &session.id)
            .await
            .unwrap();
        assert!(after.archived);
        let Json(logged) = runs(State(state.clone()), Query(RunsQuery { limit: None }))
            .await
            .unwrap();
        assert_eq!(logged.len(), 1);
        assert_eq!(logged[0].automation_id, rule.id);
        assert_eq!(logged[0].archived_sessions, 1);
        assert_eq!(logged[0].error, None);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[tokio::test]
    async fn a_template_makes_an_item_and_the_new_item_rules_run_on_it() {
        let state = state().await;
        let _ = create(
            State(state.clone()),
            Json(SaveWorkAutomationRequest {
                name: "Triage".into(),
                enabled: true,
                trigger: AutomationTrigger::ItemCreated,
                conditions: Vec::new(),
                actions: vec![AutomationAction::AddLabel {
                    label: "triage".into(),
                }],
            }),
        )
        .await
        .unwrap();
        let Json(template) = create_template(
            State(state.clone()),
            Json(SaveWorkTemplateRequest {
                name: "Bug".into(),
                title: "Bug".into(),
                description: String::new(),
                priority: WorkItemPriority::High,
                labels: vec!["bug".into()],
                item_type: "task".into(),
            }),
        )
        .await
        .unwrap();
        let Json(made) = use_template(
            State(state.clone()),
            Path(template.id.clone()),
            Json(UseWorkTemplateRequest::default()),
        )
        .await
        .unwrap();
        assert_eq!(made.title, "Bug");
        assert_eq!(made.priority, WorkItemPriority::High);
        assert_eq!(made.labels, ["bug", "triage"]);

        let missing = use_template(
            State(state.clone()),
            Path("nope".into()),
            Json(UseWorkTemplateRequest::default()),
        )
        .await
        .unwrap_err();
        use axum::response::IntoResponse;
        assert_eq!(missing.into_response().status(), StatusCode::NOT_FOUND);
    }
}
