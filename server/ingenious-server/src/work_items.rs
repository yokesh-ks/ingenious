//! HTTP API for work items (PRD 2.0 §8.1): list, create, read, change and
//! delete them, and read what changed; and each repository's workflow of
//! states (#484); filtered queries and saved Views (#487); and the kinds of
//! item with their custom properties (#485).

use std::sync::Arc;

use api_types::{
    AddWorkGroupItemRequest, CreateWorkCycleRequest, CreateWorkModuleRequest, WorkCycle, WorkModule,
};
use api_types::{AddWorkLogRequest, UpdateWorkLogRequest, WorkLogs};
use api_types::{
    AddWorkRelationRequest, SetWorkItemParentRequest, WorkItemRelations, WorkRelationKind,
};
use api_types::{CreateWikiPageRequest, UpdateWikiPageRequest, WikiPage};
use api_types::{
    CreateWorkItemRequest, CreateWorkStateRequest, CreateWorkViewRequest, ReorderWorkStatesRequest,
    SessionEvent, StartWorkSessionRequest, UpdateWorkItemRequest, UpdateWorkStateRequest,
    UpdateWorkViewRequest, WorkItem, WorkItemActivity, WorkItemPullRequest, WorkItemQuery,
    WorkItemSession, WorkState, WorkView,
};
use api_types::{
    CreateWorkItemTypeRequest, CreateWorkPropertyRequest, WorkItemProperty, WorkItemType,
};
use api_types::{CreateWorkPlanRequest, WorkInitiative, WorkRelease};
use api_types::{SaveWorkDashboardRequest, WorkAnalytics, WorkBurnup, WorkDashboard};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, patch, post, put},
    Json, Router,
};
use services::wiki;
use services::work_analytics;
use services::work_groups;
use services::work_items::{self, WorkItemError};
use services::work_plans;
use services::work_relations;
use services::work_states::{self, WorkStateError};
use services::work_types;
use services::work_views::{self, WorkViewError};
use services::worklogs;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/work-items", get(list).post(create))
        .route("/work-items/{id}", get(read).patch(update).delete(delete))
        .route("/work-items/archived", get(list_archived))
        .route("/work-items/trash", get(list_trash).delete(empty_trash))
        .route("/work-items/{id}/archive", post(archive))
        .route("/work-items/{id}/restore", post(restore))
        .route(
            "/work-items/{id}/forever",
            axum::routing::delete(delete_forever),
        )
        .route("/work-items/{id}/activity", get(activity))
        .route(
            "/work-items/{id}/sessions",
            get(item_sessions).post(start_session),
        )
        .route("/work-items/{id}/pull-request", get(item_pull_request))
        .route("/work-item-sessions", get(all_sessions))
        .route(
            "/projects/{id}/work-states",
            get(list_states).post(create_state),
        )
        .route("/projects/{id}/work-states/order", put(reorder_states))
        .route("/work-states/{id}", patch(update_state))
        .route("/work-items/query", post(query))
        .route("/work-views", get(list_views).post(create_view))
        .route(
            "/work-views/{id}",
            get(read_view).patch(update_view).delete(delete_view),
        )
        .route("/work-item-types", get(list_types).post(create_type))
        .route("/work-item-types/{key}", axum::routing::delete(delete_type))
        .route("/work-item-types/{key}/properties", post(add_property))
        .route(
            "/work-item-properties/{id}",
            axum::routing::delete(delete_property),
        )
        .route(
            "/work-items/{id}/relations",
            get(read_relations).post(add_relation),
        )
        .route("/work-items/{id}/parent", put(set_parent))
        .route(
            "/work-items/{id}/relations/{kind}/{other}",
            axum::routing::delete(remove_relation),
        )
        .route("/work-cycles", get(list_cycles).post(create_cycle))
        .route("/work-cycles/{id}", axum::routing::delete(delete_cycle))
        .route("/work-cycles/{id}/items", post(add_to_cycle))
        .route(
            "/work-cycles/{id}/items/{item}",
            axum::routing::delete(remove_from_cycle),
        )
        .route("/work-modules", get(list_modules).post(create_module))
        .route("/work-modules/{id}", axum::routing::delete(delete_module))
        .route("/work-modules/{id}/items", post(add_to_module))
        .route(
            "/work-modules/{id}/items/{item}",
            axum::routing::delete(remove_from_module),
        )
        .route(
            "/work-initiatives",
            get(list_initiatives).post(create_initiative),
        )
        .route(
            "/work-initiatives/{id}",
            axum::routing::delete(delete_initiative),
        )
        .route("/work-initiatives/{id}/items", post(add_to_initiative))
        .route(
            "/work-initiatives/{id}/items/{item}",
            axum::routing::delete(remove_from_initiative),
        )
        .route("/work-analytics", get(analytics))
        .route("/work-cycles/{id}/burnup", get(burnup))
        .route(
            "/work-dashboards",
            get(list_dashboards).post(create_dashboard),
        )
        .route(
            "/work-dashboards/{id}",
            put(save_dashboard).delete(delete_dashboard),
        )
        .route("/work-releases", get(list_releases).post(create_release))
        .route("/work-releases/{id}", axum::routing::delete(delete_release))
        .route("/work-releases/{id}/items", post(add_to_release))
        .route(
            "/work-releases/{id}/items/{item}",
            axum::routing::delete(remove_from_release),
        )
        .route("/wiki-pages", get(list_pages).post(create_page))
        .route(
            "/wiki-pages/{id}",
            get(read_page).patch(update_page).delete(delete_page),
        )
        .route(
            "/work-items/{id}/worklogs",
            get(list_worklogs).post(add_worklog),
        )
        .route("/work-items/{id}/timer/start", post(start_timer))
        .route("/work-items/{id}/timer/stop", post(stop_timer))
        .route(
            "/worklogs/{id}",
            patch(update_worklog).delete(delete_worklog),
        )
}

async fn list_worklogs(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<WorkLogs> {
    Ok(Json(worklogs::list(&state.db, &id).await?))
}

async fn add_worklog(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<AddWorkLogRequest>,
) -> ApiResult<WorkLogs> {
    let now = services::projects::now_ms();
    Ok(Json(worklogs::add(&state.db, &id, body, now).await?))
}

async fn start_timer(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<WorkLogs> {
    let now = services::projects::now_ms();
    Ok(Json(worklogs::start(&state.db, &id, now).await?))
}

async fn stop_timer(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<WorkLogs> {
    let now = services::projects::now_ms();
    Ok(Json(worklogs::stop(&state.db, &id, now).await?))
}

async fn update_worklog(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateWorkLogRequest>,
) -> ApiResult<WorkLogs> {
    let now = services::projects::now_ms();
    Ok(Json(worklogs::update(&state.db, &id, body, now).await?))
}

async fn delete_worklog(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<WorkLogs> {
    Ok(Json(worklogs::delete(&state.db, &id).await?))
}

async fn list_pages(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WikiPage>> {
    Ok(Json(wiki::list(&state.db).await?))
}

async fn create_page(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateWikiPageRequest>,
) -> ApiResult<WikiPage> {
    let now = services::projects::now_ms();
    Ok(Json(wiki::create(&state.db, body, now).await?))
}

async fn read_page(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<WikiPage> {
    Ok(Json(wiki::get(&state.db, &id).await?))
}

async fn update_page(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateWikiPageRequest>,
) -> ApiResult<WikiPage> {
    let now = services::projects::now_ms();
    Ok(Json(wiki::update(&state.db, &id, body, now).await?))
}

async fn delete_page(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    wiki::delete(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_cycles(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkCycle>> {
    Ok(Json(work_groups::cycles(&state.db).await?))
}

async fn create_cycle(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateWorkCycleRequest>,
) -> ApiResult<WorkCycle> {
    let now = services::projects::now_ms();
    Ok(Json(work_groups::create_cycle(&state.db, body, now).await?))
}

async fn delete_cycle(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_groups::delete_cycle(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_to_cycle(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<AddWorkGroupItemRequest>,
) -> ApiResult<WorkCycle> {
    Ok(Json(
        work_groups::add_to_cycle(&state.db, &id, body.number).await?,
    ))
}

async fn remove_from_cycle(
    State(state): State<Arc<AppState>>,
    Path((id, item)): Path<(String, String)>,
) -> ApiResult<WorkCycle> {
    Ok(Json(
        work_groups::remove_from_cycle(&state.db, &id, &item).await?,
    ))
}

async fn list_modules(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkModule>> {
    Ok(Json(work_groups::modules(&state.db).await?))
}

async fn create_module(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateWorkModuleRequest>,
) -> ApiResult<WorkModule> {
    let now = services::projects::now_ms();
    Ok(Json(
        work_groups::create_module(&state.db, body, now).await?,
    ))
}

async fn delete_module(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_groups::delete_module(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_to_module(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<AddWorkGroupItemRequest>,
) -> ApiResult<WorkModule> {
    Ok(Json(
        work_groups::add_to_module(&state.db, &id, body.number).await?,
    ))
}

async fn remove_from_module(
    State(state): State<Arc<AppState>>,
    Path((id, item)): Path<(String, String)>,
) -> ApiResult<WorkModule> {
    Ok(Json(
        work_groups::remove_from_module(&state.db, &id, &item).await?,
    ))
}

async fn list_initiatives(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkInitiative>> {
    Ok(Json(work_plans::initiatives(&state.db).await?))
}

async fn create_initiative(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateWorkPlanRequest>,
) -> ApiResult<WorkInitiative> {
    let now = services::projects::now_ms();
    Ok(Json(
        work_plans::create_initiative(&state.db, body, now).await?,
    ))
}

async fn delete_initiative(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_plans::delete_initiative(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_to_initiative(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<AddWorkGroupItemRequest>,
) -> ApiResult<WorkInitiative> {
    Ok(Json(
        work_plans::add_to_initiative(&state.db, &id, body.number).await?,
    ))
}

async fn remove_from_initiative(
    State(state): State<Arc<AppState>>,
    Path((id, item)): Path<(String, String)>,
) -> ApiResult<WorkInitiative> {
    Ok(Json(
        work_plans::remove_from_initiative(&state.db, &id, &item).await?,
    ))
}

#[derive(Debug, serde::Deserialize)]
struct AnalyticsQuery {
    days: Option<u32>,
}

async fn analytics(
    State(state): State<Arc<AppState>>,
    Query(query): Query<AnalyticsQuery>,
) -> ApiResult<WorkAnalytics> {
    let now = services::projects::now_ms();
    let days = query.days.unwrap_or(work_analytics::DEFAULT_DAYS);
    Ok(Json(work_analytics::analytics(&state.db, now, days).await?))
}

async fn burnup(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<WorkBurnup> {
    let now = services::projects::now_ms();
    Ok(Json(work_analytics::burnup(&state.db, &id, now).await?))
}

async fn list_dashboards(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkDashboard>> {
    Ok(Json(work_analytics::dashboards(&state.db).await?))
}

async fn create_dashboard(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveWorkDashboardRequest>,
) -> ApiResult<WorkDashboard> {
    let now = services::projects::now_ms();
    Ok(Json(
        work_analytics::create_dashboard(&state.db, body, now).await?,
    ))
}

async fn save_dashboard(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveWorkDashboardRequest>,
) -> ApiResult<WorkDashboard> {
    let now = services::projects::now_ms();
    Ok(Json(
        work_analytics::save_dashboard(&state.db, &id, body, now).await?,
    ))
}

async fn delete_dashboard(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_analytics::delete_dashboard(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_releases(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkRelease>> {
    Ok(Json(work_plans::releases(&state.db).await?))
}

async fn create_release(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateWorkPlanRequest>,
) -> ApiResult<WorkRelease> {
    let now = services::projects::now_ms();
    Ok(Json(
        work_plans::create_release(&state.db, body, now).await?,
    ))
}

async fn delete_release(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_plans::delete_release(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_to_release(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<AddWorkGroupItemRequest>,
) -> ApiResult<WorkRelease> {
    Ok(Json(
        work_plans::add_to_release(&state.db, &id, body.number).await?,
    ))
}

async fn remove_from_release(
    State(state): State<Arc<AppState>>,
    Path((id, item)): Path<(String, String)>,
) -> ApiResult<WorkRelease> {
    Ok(Json(
        work_plans::remove_from_release(&state.db, &id, &item).await?,
    ))
}

async fn read_relations(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<WorkItemRelations> {
    Ok(Json(work_relations::get(&state.db, &id).await?))
}

async fn set_parent(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SetWorkItemParentRequest>,
) -> ApiResult<WorkItemRelations> {
    let now = services::projects::now_ms();
    Ok(Json(
        work_relations::set_parent(&state.db, &id, body.number, now).await?,
    ))
}

async fn add_relation(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<AddWorkRelationRequest>,
) -> ApiResult<WorkItemRelations> {
    let now = services::projects::now_ms();
    Ok(Json(
        work_relations::add(&state.db, &id, body.kind, body.number, now).await?,
    ))
}

async fn remove_relation(
    State(state): State<Arc<AppState>>,
    Path((id, kind, other)): Path<(String, String, String)>,
) -> ApiResult<WorkItemRelations> {
    let kind = WorkRelationKind::parse(&kind)
        .ok_or_else(|| ApiFailure::new(StatusCode::BAD_REQUEST, "unknown relation kind"))?;
    let now = services::projects::now_ms();
    Ok(Json(
        work_relations::remove(&state.db, &id, kind, &other, now).await?,
    ))
}

async fn list_types(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkItemType>> {
    Ok(Json(work_types::list(&state.db).await?))
}

async fn create_type(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateWorkItemTypeRequest>,
) -> ApiResult<WorkItemType> {
    Ok(Json(
        work_types::create(&state.db, body, services::projects::now_ms()).await?,
    ))
}

async fn delete_type(
    State(state): State<Arc<AppState>>,
    Path(key): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_types::delete(&state.db, &key).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_property(
    State(state): State<Arc<AppState>>,
    Path(key): Path<String>,
    Json(body): Json<CreateWorkPropertyRequest>,
) -> ApiResult<WorkItemProperty> {
    Ok(Json(
        work_types::add_property(&state.db, &key, body, services::projects::now_ms()).await?,
    ))
}

async fn delete_property(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_types::delete_property(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

impl From<WorkViewError> for ApiFailure {
    fn from(err: WorkViewError) -> Self {
        let status = match &err {
            WorkViewError::NotFound => StatusCode::NOT_FOUND,
            WorkViewError::Invalid(_) => StatusCode::BAD_REQUEST,
            WorkViewError::Db(e) => {
                tracing::error!(error = %e, "database error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiFailure::new(status, err.to_string())
    }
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

pub(crate) type ApiResult<T> = Result<Json<T>, ApiFailure>;

/// Every work item, most recently changed first.
async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkItem>> {
    Ok(Json(work_items::list(&state.db).await?))
}

/// Creates an item; the rules for new items then run on it (#494).
pub(crate) async fn create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateWorkItemRequest>,
) -> ApiResult<WorkItem> {
    let made = work_items::create(&state.db, body, services::projects::now_ms()).await?;
    Ok(Json(
        crate::work_automations::after(
            &state,
            services::work_automations::Change::Created,
            &made.id,
        )
        .await?,
    ))
}

async fn read(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> ApiResult<WorkItem> {
    Ok(Json(work_items::get(&state.db, &id).await?))
}

/// Changes an item; the rules its change sets off then run (#494).
pub(crate) async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateWorkItemRequest>,
) -> ApiResult<WorkItem> {
    let before = work_items::get(&state.db, &id).await?;
    let after = work_items::update(&state.db, &id, body, services::projects::now_ms()).await?;
    match services::work_automations::Change::between(&before, &after) {
        Some(change) => Ok(Json(
            crate::work_automations::after(&state, change, &id).await?,
        )),
        None => Ok(Json(after)),
    }
}

/// Deleting an item moves it to Trash (#500).
async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_items::trash(&state.db, &id, services::projects::now_ms()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_forever(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_items::delete_forever(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn archive(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_items::archive(&state.db, &id, services::projects::now_ms()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn restore(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_items::restore(&state.db, &id, services::projects::now_ms()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_archived(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<api_types::BinnedWorkItem>> {
    Ok(Json(work_items::archived(&state.db).await?))
}

async fn list_trash(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<api_types::BinnedWorkItem>> {
    Ok(Json(
        work_items::trashed(&state.db, services::projects::now_ms()).await?,
    ))
}

async fn empty_trash(State(state): State<Arc<AppState>>) -> Result<StatusCode, ApiFailure> {
    work_items::empty_trash(&state.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What changed in the item, oldest first.
async fn activity(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<WorkItemActivity>> {
    Ok(Json(work_items::activity(&state.db, &id).await?))
}

/// The sessions started from the items in `links`, as their cards show
/// them. A session that can no longer be read is left out.
async fn linked(
    state: &AppState,
    links: Vec<db::work_items::SessionLinkRow>,
) -> Result<Vec<WorkItemSession>, ApiFailure> {
    let mut items: std::collections::HashMap<String, WorkItem> = Default::default();
    let mut out = Vec::with_capacity(links.len());
    for link in links {
        if !items.contains_key(&link.work_item_id) {
            let item = work_items::get(&state.db, &link.work_item_id).await?;
            items.insert(link.work_item_id.clone(), item);
        }
        let item = &items[&link.work_item_id];
        let Ok(mut session) = services::projects::get_session(&state.db, &link.session_id).await
        else {
            continue;
        };
        session.running = state.agent.is_running(&session.id);
        session.awaiting_approval = state.agent.is_awaiting_approval(&session.id);
        let has_pull_request = db::session_pull_request(&state.db, &session.id)
            .await
            .map_err(|e| ApiFailure::internal(e.to_string()))?
            .is_some();
        out.push(WorkItemSession {
            status: work_items::session_status(item, &session, has_pull_request),
            work_item_id: link.work_item_id,
            session,
            parent_session_id: link.parent_session_id,
            linked_at: link.linked_at,
        });
    }
    Ok(out)
}

/// The sessions started from the item, oldest first.
async fn item_sessions(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<WorkItemSession>> {
    work_items::get(&state.db, &id).await?;
    let links = db::work_items::session_links(&state.db, Some(&id))
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(linked(&state, links).await?))
}

/// Every session started from a work item, for the board's cards.
async fn all_sessions(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkItemSession>> {
    let links = db::work_items::session_links(&state.db, None)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(linked(&state, links).await?))
}

/// Starts a session on the item's repository, links it to the item and
/// sends it the item as its first message (PRD 2.0 §8.2). With a parent,
/// the new session is a sub-session of that one.
async fn start_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    body: Option<Json<StartWorkSessionRequest>>,
) -> ApiResult<WorkItemSession> {
    let body = body.map(|Json(body)| body).unwrap_or_default();
    let item = work_items::get(&state.db, &id).await?;
    let Some(project_id) = item.project_id.clone() else {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "choose a repository for this work item before starting a session",
        ));
    };
    if let Some(parent) = &body.parent_session_id {
        let links = db::work_items::session_links(&state.db, Some(&id))
            .await
            .map_err(|e| ApiFailure::internal(e.to_string()))?;
        if !links.iter().any(|link| &link.session_id == parent) {
            return Err(ApiFailure::new(
                StatusCode::BAD_REQUEST,
                "a sub-session starts under a session of the same work item",
            ));
        }
    }
    let Json(session) =
        crate::projects::create_session(State(state.clone()), Path(project_id), None).await?;
    let now = services::projects::now_ms();
    db::work_items::link_session(
        &state.db,
        &db::work_items::SessionLinkRow {
            work_item_id: id.clone(),
            session_id: session.id.clone(),
            parent_session_id: body.parent_session_id.clone(),
            linked_at: now,
        },
    )
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))?;
    let item = match (&item.agent, &session.model) {
        (None, Some(model)) => {
            let patch = UpdateWorkItemRequest {
                agent: Some(Some(model.model.clone())),
                ..Default::default()
            };
            work_items::update(&state.db, &id, patch, now).await?
        }
        _ => item,
    };
    let message = body
        .message
        .filter(|text| !text.trim().is_empty())
        .unwrap_or_else(|| work_items::session_message(&item));
    if let Err(err) = services::projects::record_message(&state.db, &session.id, &message).await {
        tracing::warn!(%err, session = %session.id, "cannot record a work item session's message");
    }
    if let Err(err) = state.agent.send_message(&session.id, &message) {
        state.events.publish(SessionEvent::Error {
            session_id: session.id.clone(),
            message: format!("The session could not start: {err}"),
        });
    }
    let mut out = linked(
        &state,
        vec![db::work_items::SessionLinkRow {
            work_item_id: id,
            session_id: session.id,
            parent_session_id: body.parent_session_id,
            linked_at: now,
        }],
    )
    .await?;
    out.pop()
        .map(Json)
        .ok_or_else(|| ApiFailure::internal("the new session cannot be read"))
}

/// The item's pull request as GitHub reports it now, with its checks: its
/// own link, or else the one opened from one of its sessions; `null` when
/// it has neither.
async fn item_pull_request(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Option<WorkItemPullRequest>> {
    let item = work_items::get(&state.db, &id).await?;
    let mut target = item
        .pull_request
        .as_deref()
        .and_then(crate::github::parse_pull_request_link);
    if target.is_none() {
        let links = db::work_items::session_links(&state.db, Some(&id))
            .await
            .map_err(|e| ApiFailure::internal(e.to_string()))?;
        for link in links.iter().rev() {
            if let Some(pr) = db::session_pull_request(&state.db, &link.session_id)
                .await
                .map_err(|e| ApiFailure::internal(e.to_string()))?
            {
                target = Some((pr.owner, pr.repo, pr.number));
                break;
            }
        }
    }
    let Some((owner, repo, number)) = target else {
        return Ok(Json(None));
    };
    Ok(Json(Some(
        crate::github::pull_request_with_checks(&state, &owner, &repo, number).await?,
    )))
}

/// The items that pass the filters, in the order asked for.
async fn query(
    State(state): State<Arc<AppState>>,
    Json(body): Json<WorkItemQuery>,
) -> ApiResult<Vec<WorkItem>> {
    Ok(Json(work_items::query(&state.db, body).await?))
}

async fn list_views(State(state): State<Arc<AppState>>) -> ApiResult<Vec<WorkView>> {
    Ok(Json(work_views::list(&state.db).await?))
}

async fn read_view(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<WorkView> {
    Ok(Json(work_views::get(&state.db, &id).await?))
}

async fn create_view(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateWorkViewRequest>,
) -> ApiResult<WorkView> {
    Ok(Json(
        work_views::create(&state.db, body, services::projects::now_ms()).await?,
    ))
}

async fn update_view(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateWorkViewRequest>,
) -> ApiResult<WorkView> {
    Ok(Json(
        work_views::update(&state.db, &id, body, services::projects::now_ms()).await?,
    ))
}

async fn delete_view(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    work_views::delete(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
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

    /// A stand-in for GitHub with pull request 12 on acme/widgets, whose
    /// head has one passing and one running check.
    async fn fake_github() -> String {
        use axum::routing::get;
        let app = Router::new()
            .route(
                "/repos/acme/widgets/pulls/12",
                get(|| async {
                    Json(serde_json::json!({
                        "number": 12,
                        "html_url": "https://github.com/acme/widgets/pull/12",
                        "title": "Fix login",
                        "state": "open",
                        "head": { "sha": "abc" },
                    }))
                }),
            )
            .route(
                "/repos/acme/widgets/commits/abc/check-runs",
                get(|| async {
                    Json(serde_json::json!({ "check_runs": [
                        { "status": "completed", "conclusion": "success" },
                        { "status": "in_progress", "conclusion": null },
                    ]}))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn a_work_item_starts_linked_sessions_and_reads_its_pull_request() {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(NoModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: crate::settings::Settings {
                github_api: Some(fake_github().await),
                ..Default::default()
            },
        });
        let folder = std::env::temp_dir().join(format!("ig-work-sessions-{}", std::process::id()));
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        let project = services::projects::open_project(&state.db, folder.to_str().unwrap())
            .await
            .unwrap();

        let Json(loose) = create(
            State(state.clone()),
            Json(CreateWorkItemRequest {
                title: "Somewhere".into(),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        let refused = start_session(State(state.clone()), Path(loose.id), None)
            .await
            .unwrap_err();
        assert_eq!(refused.into_response().status(), StatusCode::BAD_REQUEST);

        let Json(item) = create(
            State(state.clone()),
            Json(CreateWorkItemRequest {
                title: "Fix login".into(),
                project_id: Some(project.id.clone()),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        let Json(main) = start_session(State(state.clone()), Path(item.id.clone()), None)
            .await
            .unwrap();
        assert_eq!(main.work_item_id, item.id);
        assert_eq!(
            main.session.project_id.as_deref(),
            Some(project.id.as_str())
        );
        assert_eq!(main.parent_session_id, None);

        let Json(sub) = start_session(
            State(state.clone()),
            Path(item.id.clone()),
            Some(Json(StartWorkSessionRequest {
                parent_session_id: Some(main.session.id.clone()),
                message: Some("Review the fix".into()),
            })),
        )
        .await
        .unwrap();
        assert_eq!(
            sub.parent_session_id.as_deref(),
            Some(main.session.id.as_str())
        );
        let stranger = start_session(
            State(state.clone()),
            Path(item.id.clone()),
            Some(Json(StartWorkSessionRequest {
                parent_session_id: Some("nope".into()),
                message: None,
            })),
        )
        .await
        .unwrap_err();
        assert_eq!(stranger.into_response().status(), StatusCode::BAD_REQUEST);

        let Json(listed) = item_sessions(State(state.clone()), Path(item.id.clone()))
            .await
            .unwrap();
        assert_eq!(
            listed
                .iter()
                .map(|s| s.session.id.clone())
                .collect::<Vec<_>>(),
            vec![main.session.id.clone(), sub.session.id.clone()]
        );
        let Json(all) = all_sessions(State(state.clone())).await.unwrap();
        assert_eq!(all.len(), 2);

        let Json(none) = item_pull_request(State(state.clone()), Path(item.id.clone()))
            .await
            .unwrap();
        assert_eq!(none, None);
        let patch: UpdateWorkItemRequest = serde_json::from_value(serde_json::json!({
            "pull_request": "https://github.com/acme/widgets/pull/12",
        }))
        .unwrap();
        let _ = update(State(state.clone()), Path(item.id.clone()), Json(patch))
            .await
            .unwrap();
        let Json(pr) = item_pull_request(State(state.clone()), Path(item.id.clone()))
            .await
            .unwrap();
        let pr = pr.unwrap();
        assert_eq!(pr.pull_request.number, 12);
        assert_eq!(pr.pull_request.title, "Fix login");
        assert_eq!(pr.checks, Some(api_types::ChecksState::Pending));
        let Json(listed) = item_sessions(State(state.clone()), Path(item.id.clone()))
            .await
            .unwrap();
        assert!(listed.iter().all(|s| matches!(
            s.status,
            api_types::WorkSessionStatus::Review | api_types::WorkSessionStatus::Running
        )));
        std::fs::remove_dir_all(folder).ok();
    }

    #[tokio::test]
    async fn items_go_to_archives_and_trash_and_come_back() {
        let state = state().await;
        let make = |title: &str| CreateWorkItemRequest {
            title: title.into(),
            ..Default::default()
        };
        let Json(kept) = create(State(state.clone()), Json(make("Kept")))
            .await
            .unwrap();
        let Json(old) = create(State(state.clone()), Json(make("Old")))
            .await
            .unwrap();
        archive(State(state.clone()), Path(kept.id.clone()))
            .await
            .unwrap();
        delete(State(state.clone()), Path(old.id.clone()))
            .await
            .unwrap();
        let Json(board) = list(State(state.clone())).await.unwrap();
        assert!(board.is_empty());
        let Json(archived) = list_archived(State(state.clone())).await.unwrap();
        assert_eq!(archived[0].item.id, kept.id);
        let Json(trashed) = list_trash(State(state.clone())).await.unwrap();
        assert_eq!(trashed[0].item.id, old.id);
        let gone = read(State(state.clone()), Path(old.id.clone())).await;
        assert_eq!(
            gone.unwrap_err().into_response().status(),
            StatusCode::NOT_FOUND
        );
        assert!(read(State(state.clone()), Path(kept.id.clone()))
            .await
            .is_ok());

        restore(State(state.clone()), Path(old.id.clone()))
            .await
            .unwrap();
        let Json(board) = list(State(state.clone())).await.unwrap();
        assert_eq!(board.len(), 1);
        delete(State(state.clone()), Path(old.id.clone()))
            .await
            .unwrap();
        delete_forever(State(state.clone()), Path(old.id.clone()))
            .await
            .unwrap();
        let Json(trashed) = list_trash(State(state.clone())).await.unwrap();
        assert!(trashed.is_empty());
        delete(State(state.clone()), Path(kept.id.clone()))
            .await
            .unwrap();
        empty_trash(State(state.clone())).await.unwrap();
        let missing = restore(State(state.clone()), Path(kept.id)).await;
        assert_eq!(
            missing.unwrap_err().into_response().status(),
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn the_timer_and_hand_entries_log_time_on_an_item() {
        let state = state().await;
        let Json(item) = create(
            State(state.clone()),
            Json(CreateWorkItemRequest {
                title: "Ship".into(),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        let Json(running) = start_timer(State(state.clone()), Path(item.id.clone()))
            .await
            .unwrap();
        assert!(running.entries[0].running);
        let Json(stopped) = stop_timer(State(state.clone()), Path(item.id.clone()))
            .await
            .unwrap();
        assert_eq!(stopped.total_minutes, 1);
        let again = stop_timer(State(state.clone()), Path(item.id.clone())).await;
        assert_eq!(
            again.unwrap_err().into_response().status(),
            StatusCode::BAD_REQUEST
        );
        let Json(added) = add_worklog(
            State(state.clone()),
            Path(item.id.clone()),
            Json(AddWorkLogRequest {
                minutes: 30,
                note: "Review".into(),
                started_at: None,
            }),
        )
        .await
        .unwrap();
        assert_eq!(added.total_minutes, 31);
        let review = added
            .entries
            .iter()
            .find(|e| e.note == "Review")
            .unwrap()
            .id
            .clone();
        let Json(edited) = update_worklog(
            State(state.clone()),
            Path(review.clone()),
            Json(UpdateWorkLogRequest {
                minutes: Some(10),
                note: None,
            }),
        )
        .await
        .unwrap();
        assert_eq!(edited.total_minutes, 11);
        let Json(left) = delete_worklog(State(state.clone()), Path(review))
            .await
            .unwrap();
        assert_eq!(left.entries.len(), 1);
        let missing = list_worklogs(State(state.clone()), Path("nope".into())).await;
        assert_eq!(
            missing.unwrap_err().into_response().status(),
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn wiki_pages_nest_and_name_items() {
        let state = state().await;
        let Json(item) = create(
            State(state.clone()),
            Json(CreateWorkItemRequest {
                title: "Ship".into(),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        let Json(top) = create_page(
            State(state.clone()),
            Json(CreateWikiPageRequest {
                title: "Plan".into(),
                parent_id: None,
                body: String::new(),
            }),
        )
        .await
        .unwrap();
        let Json(child) = create_page(
            State(state.clone()),
            Json(CreateWikiPageRequest {
                title: "Notes".into(),
                parent_id: Some(top.id.clone()),
                body: format!("Covers #{}.", item.number),
            }),
        )
        .await
        .unwrap();
        assert_eq!(child.mentions[0].id, item.id);
        let Json(renamed) = update_page(
            State(state.clone()),
            Path(child.id.clone()),
            Json(UpdateWikiPageRequest {
                title: Some("Renamed".into()),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        assert_eq!(renamed.parent_id.as_deref(), Some(top.id.as_str()));
        let blank = create_page(
            State(state.clone()),
            Json(CreateWikiPageRequest {
                title: " ".into(),
                parent_id: None,
                body: String::new(),
            }),
        )
        .await;
        assert_eq!(
            blank.unwrap_err().into_response().status(),
            StatusCode::BAD_REQUEST
        );
        delete_page(State(state.clone()), Path(top.id.clone()))
            .await
            .unwrap();
        let gone = read_page(State(state.clone()), Path(child.id.clone())).await;
        assert_eq!(
            gone.unwrap_err().into_response().status(),
            StatusCode::NOT_FOUND
        );
        let Json(left) = list_pages(State(state.clone())).await.unwrap();
        assert!(left.is_empty());
    }

    #[tokio::test]
    async fn dashboards_and_analytics_read_live_work() {
        let state = state().await;
        let new = |title: &str| CreateWorkItemRequest {
            title: title.into(),
            ..Default::default()
        };
        let _ = create(State(state.clone()), Json(new("One")))
            .await
            .unwrap();
        let _ = create(State(state.clone()), Json(new("Two")))
            .await
            .unwrap();
        let Json(stats) = analytics(
            State(state.clone()),
            Query(AnalyticsQuery { days: Some(7) }),
        )
        .await
        .unwrap();
        assert_eq!((stats.total, stats.open), (2, 2));
        assert_eq!(stats.trend.len(), 7);
        assert_eq!(stats.trend.last().unwrap().created, 2);
        let Json(board) = create_dashboard(
            State(state.clone()),
            Json(SaveWorkDashboardRequest {
                name: "Team".into(),
                widgets: vec![],
            }),
        )
        .await
        .unwrap();
        let Json(listed) = list_dashboards(State(state.clone())).await.unwrap();
        assert_eq!(listed, std::slice::from_ref(&board));
        let missing = burnup(State(state.clone()), Path("nope".into()))
            .await
            .unwrap_err();
        assert_eq!(missing.into_response().status(), StatusCode::NOT_FOUND);
        delete_dashboard(State(state.clone()), Path(board.id))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn initiatives_hold_epics_and_releases_write_notes() {
        let state = state().await;
        let new = |title: &str, kind: &str| CreateWorkItemRequest {
            title: title.into(),
            item_type: Some(kind.into()),
            ..Default::default()
        };
        let Json(epic) = create(State(state.clone()), Json(new("Billing", "epic")))
            .await
            .unwrap();
        let Json(task) = create(State(state.clone()), Json(new("Invoices", "task")))
            .await
            .unwrap();
        db::work_relations::set_parent(&state.db, &task.id, Some(&epic.id))
            .await
            .unwrap();
        let plan = |name: &str| CreateWorkPlanRequest {
            name: name.into(),
            description: String::new(),
            target_date: None,
        };
        let Json(goal) = create_initiative(State(state.clone()), Json(plan("Get paid")))
            .await
            .unwrap();
        let not_epic = add_to_initiative(
            State(state.clone()),
            Path(goal.id.clone()),
            Json(AddWorkGroupItemRequest {
                number: task.number,
            }),
        )
        .await;
        assert_eq!(
            not_epic.unwrap_err().into_response().status(),
            StatusCode::BAD_REQUEST
        );
        let Json(goal) = add_to_initiative(
            State(state.clone()),
            Path(goal.id.clone()),
            Json(AddWorkGroupItemRequest {
                number: epic.number,
            }),
        )
        .await
        .unwrap();
        assert_eq!(goal.epics[0].item.id, epic.id);
        assert_eq!((goal.done, goal.total), (0, 1));

        let Json(version) = create_release(State(state.clone()), Json(plan("2.1")))
            .await
            .unwrap();
        let Json(version) = add_to_release(
            State(state.clone()),
            Path(version.id.clone()),
            Json(AddWorkGroupItemRequest {
                number: task.number,
            }),
        )
        .await
        .unwrap();
        assert_eq!(version.items.len(), 1);
        assert!(version.notes.contains("Nothing finished yet."));
        let Json(listed) = list_releases(State(state.clone())).await.unwrap();
        assert_eq!(listed.len(), 1);
        let Json(version) = remove_from_release(
            State(state.clone()),
            Path((version.id.clone(), task.id.clone())),
        )
        .await
        .unwrap();
        assert!(version.items.is_empty());
        assert_eq!(
            delete_initiative(State(state.clone()), Path(version.id.clone()))
                .await
                .unwrap_err()
                .into_response()
                .status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            delete_release(State(state.clone()), Path(version.id))
                .await
                .unwrap(),
            StatusCode::NO_CONTENT
        );
    }

    #[tokio::test]
    async fn cycles_and_modules_hold_items_by_number() {
        let state = state().await;
        let Json(item) = create(
            State(state.clone()),
            Json(CreateWorkItemRequest {
                title: "Ship".into(),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        let Json(sprint) = create_cycle(
            State(state.clone()),
            Json(CreateWorkCycleRequest {
                name: "Sprint 1".into(),
                start_date: "2027-01-01".into(),
                end_date: "2027-01-14".into(),
            }),
        )
        .await
        .unwrap();
        let backwards = create_cycle(
            State(state.clone()),
            Json(CreateWorkCycleRequest {
                name: "Back".into(),
                start_date: "2027-01-14".into(),
                end_date: "2027-01-01".into(),
            }),
        )
        .await;
        assert_eq!(
            backwards.unwrap_err().into_response().status(),
            StatusCode::BAD_REQUEST
        );
        let Json(sprint) = add_to_cycle(
            State(state.clone()),
            Path(sprint.id.clone()),
            Json(AddWorkGroupItemRequest {
                number: item.number,
            }),
        )
        .await
        .unwrap();
        assert_eq!(sprint.items[0].id, item.id);
        let Json(module) = create_module(
            State(state.clone()),
            Json(CreateWorkModuleRequest {
                name: "Billing".into(),
                description: String::new(),
            }),
        )
        .await
        .unwrap();
        let Json(added) = add_to_module(
            State(state.clone()),
            Path(module.id.clone()),
            Json(AddWorkGroupItemRequest {
                number: item.number,
            }),
        )
        .await
        .unwrap();
        assert_eq!(added.done, 0);
        let Json(modules) = list_modules(State(state.clone())).await.unwrap();
        assert_eq!(modules[0].items.len(), 1);
        let Json(left) = remove_from_cycle(
            State(state.clone()),
            Path((sprint.id.clone(), item.id.clone())),
        )
        .await
        .unwrap();
        assert!(left.items.is_empty());
        assert_eq!(
            delete_module(State(state.clone()), Path(module.id.clone()))
                .await
                .unwrap(),
            StatusCode::NO_CONTENT
        );
        let gone = delete_module(State(state.clone()), Path(module.id.clone())).await;
        assert_eq!(
            gone.unwrap_err().into_response().status(),
            StatusCode::NOT_FOUND
        );
        let Json(cycles) = list_cycles(State(state.clone())).await.unwrap();
        assert_eq!(cycles.len(), 1);
    }

    #[tokio::test]
    async fn items_link_into_parents_and_relations_both_ways() {
        let state = state().await;
        let make = |title: &str| CreateWorkItemRequest {
            title: title.into(),
            ..Default::default()
        };
        let Json(epic) = create(State(state.clone()), Json(make("Epic")))
            .await
            .unwrap();
        let Json(child) = create(State(state.clone()), Json(make("Child")))
            .await
            .unwrap();
        let Json(under) = set_parent(
            State(state.clone()),
            Path(child.id.clone()),
            Json(SetWorkItemParentRequest {
                number: Some(epic.number),
            }),
        )
        .await
        .unwrap();
        assert_eq!(under.parent.unwrap().id, epic.id);
        let Json(top) = read_relations(State(state.clone()), Path(epic.id.clone()))
            .await
            .unwrap();
        assert_eq!(top.children.len(), 1);
        let loop_back = set_parent(
            State(state.clone()),
            Path(epic.id.clone()),
            Json(SetWorkItemParentRequest {
                number: Some(child.number),
            }),
        )
        .await;
        assert_eq!(
            loop_back.unwrap_err().into_response().status(),
            StatusCode::BAD_REQUEST
        );

        let Json(added) = add_relation(
            State(state.clone()),
            Path(epic.id.clone()),
            Json(AddWorkRelationRequest {
                kind: WorkRelationKind::Blocks,
                number: child.number,
            }),
        )
        .await
        .unwrap();
        assert_eq!(added.relations.len(), 1);
        let Json(other_side) = read_relations(State(state.clone()), Path(child.id.clone()))
            .await
            .unwrap();
        assert_eq!(other_side.relations[0].kind, WorkRelationKind::BlockedBy);
        let Json(gone) = remove_relation(
            State(state.clone()),
            Path((child.id.clone(), "blocked_by".into(), epic.id.clone())),
        )
        .await
        .unwrap();
        assert!(gone.relations.is_empty());
        let bad = remove_relation(
            State(state.clone()),
            Path((child.id.clone(), "nope".into(), epic.id.clone())),
        )
        .await;
        assert_eq!(
            bad.unwrap_err().into_response().status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn items_of_a_type_store_its_properties_and_filters_use_them() {
        let state = state().await;
        let Json(story) = create_type(
            State(state.clone()),
            Json(CreateWorkItemTypeRequest {
                name: "Story".into(),
            }),
        )
        .await
        .unwrap();
        let Json(size) = add_property(
            State(state.clone()),
            Path(story.key.clone()),
            Json(CreateWorkPropertyRequest {
                name: "Size".into(),
                kind: api_types::WorkPropertyKind::Select,
                options: vec!["S".into(), "L".into()],
            }),
        )
        .await
        .unwrap();
        let make = |title: &str| CreateWorkItemRequest {
            title: title.into(),
            item_type: Some("story".into()),
            ..Default::default()
        };
        let Json(big) = create(State(state.clone()), Json(make("Big")))
            .await
            .unwrap();
        let Json(small) = create(State(state.clone()), Json(make("Small")))
            .await
            .unwrap();
        let set = |value: &str| -> UpdateWorkItemRequest {
            serde_json::from_value(serde_json::json!({"properties": {size.id.clone(): value}}))
                .unwrap()
        };
        let Json(big) = update(State(state.clone()), Path(big.id.clone()), Json(set("l")))
            .await
            .unwrap();
        assert_eq!(big.properties[&size.id], "L");
        let Json(small) = update(State(state.clone()), Path(small.id.clone()), Json(set("S")))
            .await
            .unwrap();
        assert_eq!(small.properties[&size.id], "S");
        let wrong = update(
            State(state.clone()),
            Path(small.id.clone()),
            Json(set("XL")),
        )
        .await
        .unwrap_err();
        assert_eq!(wrong.into_response().status(), StatusCode::BAD_REQUEST);

        let filtered: WorkItemQuery = serde_json::from_value(serde_json::json!({
            "filters": {"properties": [{"property_id": size.id, "value": "L"}]}
        }))
        .unwrap();
        let Json(found) = query(State(state.clone()), Json(filtered)).await.unwrap();
        assert_eq!(
            found.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(),
            ["Big"]
        );
        let Json(log) = activity(State(state.clone()), Path(big.id.clone()))
            .await
            .unwrap();
        assert_eq!(log.last().unwrap().field, "property:Size");

        let as_task: UpdateWorkItemRequest =
            serde_json::from_str(r#"{"item_type": "task"}"#).unwrap();
        let Json(moved) = update(State(state.clone()), Path(big.id.clone()), Json(as_task))
            .await
            .unwrap();
        assert!(
            moved.properties.is_empty(),
            "a new type drops the old values"
        );

        let Json(types) = list_types(State(state.clone())).await.unwrap();
        assert_eq!(types.len(), 4);
        let built_in = delete_type(State(state.clone()), Path("task".into()))
            .await
            .unwrap_err();
        assert_eq!(built_in.into_response().status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            delete_property(State(state.clone()), Path(size.id.clone()))
                .await
                .unwrap(),
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            delete_type(State(state), Path(story.key)).await.unwrap(),
            StatusCode::NO_CONTENT
        );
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

    #[tokio::test]
    async fn the_api_queries_items_and_keeps_views() {
        let state = state().await;
        for title in ["Write docs", "Fix bug"] {
            let _ = create(
                State(state.clone()),
                Json(CreateWorkItemRequest {
                    title: title.into(),
                    item_type: Some(if title.contains("bug") { "bug" } else { "task" }.into()),
                    ..Default::default()
                }),
            )
            .await
            .unwrap();
        }
        let body: WorkItemQuery =
            serde_json::from_str(r#"{"filters": {"item_types": ["bug"]}, "order_by": "number"}"#)
                .unwrap();
        let Json(found) = query(State(state.clone()), Json(body)).await.unwrap();
        assert_eq!(
            found.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(),
            vec!["Fix bug"]
        );

        let made: CreateWorkViewRequest = serde_json::from_str(
            r#"{"name": "Bugs", "filters": {"item_types": ["bug"]}, "display": {"group_by": "state"}}"#,
        )
        .unwrap();
        let Json(view) = create_view(State(state.clone()), Json(made)).await.unwrap();
        let Json(views) = list_views(State(state.clone())).await.unwrap();
        assert_eq!(views, vec![view.clone()]);
        let Json(read) = read_view(State(state.clone()), Path(view.id.clone()))
            .await
            .unwrap();
        assert_eq!(read.display.group_by, api_types::WorkGroupBy::State);
        let patch: UpdateWorkViewRequest = serde_json::from_str(r#"{"name": "All bugs"}"#).unwrap();
        let Json(renamed) = update_view(State(state.clone()), Path(view.id.clone()), Json(patch))
            .await
            .unwrap();
        assert_eq!(renamed.name, "All bugs");
        assert_eq!(
            delete_view(State(state.clone()), Path(view.id.clone()))
                .await
                .unwrap(),
            StatusCode::NO_CONTENT
        );
        let gone = read_view(State(state), Path(view.id)).await.unwrap_err();
        assert_eq!(gone.into_response().status(), StatusCode::NOT_FOUND);
    }
}
