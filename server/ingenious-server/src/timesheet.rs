//! HTTP routes for the timesheet (PRD 2.0 §8.1, #497): logged time by item
//! and day, the approval flow, and CSV and Excel export.

use std::sync::Arc;

use api_types::{Timesheet, TimesheetRangeRequest, WorkLog};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::Response,
    routing::{get, post},
    Json, Router,
};
use services::timesheet::{self, Range};

use crate::{projects::ApiFailure, state::AppState};

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/timesheet", get(read))
        .route("/timesheet/submit", post(submit))
        .route("/timesheet/approve", post(approve_all))
        .route("/timesheet/export", get(export))
        .route("/worklogs/{id}/approve", post(approve))
        .route("/worklogs/{id}/send-back", post(send_back))
}

#[derive(Debug, serde::Deserialize)]
struct SheetQuery {
    from: String,
    to: String,
    #[serde(default)]
    offset: i32,
    #[serde(default)]
    format: Option<String>,
}

fn range_of(from: &str, to: &str, offset: i32) -> Result<Range, ApiFailure> {
    Ok(Range::parse(from, to, offset)?)
}

async fn read(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SheetQuery>,
) -> ApiResult<Timesheet> {
    let range = range_of(&query.from, &query.to, query.offset)?;
    Ok(Json(timesheet::timesheet(&state.db, &range).await?))
}

async fn submit(
    State(state): State<Arc<AppState>>,
    Json(body): Json<TimesheetRangeRequest>,
) -> ApiResult<Timesheet> {
    let range = range_of(&body.from, &body.to, body.offset)?;
    let now = services::projects::now_ms();
    Ok(Json(timesheet::submit(&state.db, &range, now).await?))
}

async fn approve_all(
    State(state): State<Arc<AppState>>,
    Json(body): Json<TimesheetRangeRequest>,
) -> ApiResult<Timesheet> {
    let range = range_of(&body.from, &body.to, body.offset)?;
    let now = services::projects::now_ms();
    Ok(Json(timesheet::approve_all(&state.db, &range, now).await?))
}

async fn approve(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> ApiResult<WorkLog> {
    let now = services::projects::now_ms();
    Ok(Json(timesheet::approve(&state.db, &id, now).await?))
}

async fn send_back(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<WorkLog> {
    let now = services::projects::now_ms();
    Ok(Json(timesheet::send_back(&state.db, &id, now).await?))
}

/// `GET /api/timesheet/export?from&to&offset&format=csv|xlsx`: a download.
async fn export(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SheetQuery>,
) -> Result<Response, ApiFailure> {
    let range = range_of(&query.from, &query.to, query.offset)?;
    let sheet = timesheet::timesheet(&state.db, &range).await?;
    let name = format!("timesheet-{}-{}", range.from, range.to);
    let (kind, file, bytes) = match query.format.as_deref().unwrap_or("csv") {
        "csv" => (
            "text/csv; charset=utf-8",
            format!("{name}.csv"),
            timesheet::csv(&range, &sheet).into_bytes(),
        ),
        "xlsx" => (
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            format!("{name}.xlsx"),
            timesheet::xlsx(&range, &sheet, services::projects::now_ms())
                .map_err(|e| ApiFailure::internal(e.to_string()))?,
        ),
        _ => {
            return Err(ApiFailure::new(
                StatusCode::BAD_REQUEST,
                "the format is csv or xlsx",
            ))
        }
    };
    Response::builder()
        .header(header::CONTENT_TYPE, kind)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{file}\""),
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(|e| ApiFailure::internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use api_types::{AddWorkLogRequest, CreateWorkItemRequest};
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

    fn week(format: Option<&str>) -> SheetQuery {
        SheetQuery {
            from: "2026-03-02".into(),
            to: "2026-03-08".into(),
            offset: 330,
            format: format.map(str::to_owned),
        }
    }

    #[tokio::test]
    async fn the_timesheet_reads_submits_and_downloads() {
        let state = state().await;
        let item = services::work_items::create(
            &state.db,
            CreateWorkItemRequest {
                title: "Ship".into(),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        let range = Range::parse("2026-03-02", "2026-03-08", 330).unwrap();
        services::worklogs::add(
            &state.db,
            &item.id,
            AddWorkLogRequest {
                minutes: 45,
                note: String::new(),
                started_at: Some(range.bounds().0 + 60_000),
            },
            1,
        )
        .await
        .unwrap();
        let Json(sheet) = read(State(state.clone()), Query(week(None))).await.unwrap();
        assert_eq!((sheet.total_minutes, sheet.draft), (45, 1));
        let body = TimesheetRangeRequest {
            from: "2026-03-02".into(),
            to: "2026-03-08".into(),
            offset: 330,
        };
        let Json(sent) = submit(State(state.clone()), Json(body.clone()))
            .await
            .unwrap();
        assert_eq!(sent.submitted, 1);
        let Json(done) = approve_all(State(state.clone()), Json(body)).await.unwrap();
        assert_eq!(done.approved, 1);
        let id = done.rows[0].entries[0].id.clone();
        let Json(back) = send_back(State(state.clone()), Path(id)).await.unwrap();
        assert_eq!(back.status, api_types::WorkLogStatus::Draft);

        let csv = export(State(state.clone()), Query(week(Some("csv"))))
            .await
            .unwrap();
        assert_eq!(
            csv.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"timesheet-2026-03-02-2026-03-08.csv\""
        );
        let xlsx = export(State(state.clone()), Query(week(Some("xlsx"))))
            .await
            .unwrap();
        assert!(xlsx.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .contains("spreadsheetml"));
        let wrong = export(State(state.clone()), Query(week(Some("pdf"))))
            .await
            .unwrap_err();
        assert_eq!(wrong.into_response().status(), StatusCode::BAD_REQUEST);
        let mut bad = week(None);
        bad.to = "2026-01-01".into();
        let refused = read(State(state), Query(bad)).await.unwrap_err();
        assert_eq!(refused.into_response().status(), StatusCode::BAD_REQUEST);
    }
}
