//! HTTP API for scheduled chats (PRD §6.2 Scheduled chats).

use std::sync::Arc;

use agent::model::ModelError;
use api_types::{CreateScheduleRequest, Schedule, SessionModel, UpdateScheduleRequest};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use services::{
    projects::now_ms,
    schedules::{self, ScheduleError},
};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/schedules", get(list_schedules).post(create_schedule))
        .route(
            "/schedules/{id}",
            axum::routing::patch(update_schedule).delete(delete_schedule),
        )
}

impl From<ScheduleError> for ApiFailure {
    fn from(err: ScheduleError) -> Self {
        let status = match &err {
            ScheduleError::NotFound => StatusCode::NOT_FOUND,
            ScheduleError::Invalid(_) => StatusCode::BAD_REQUEST,
            ScheduleError::Db(e) => {
                tracing::error!(error = %e, "database error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiFailure::new(status, err.to_string())
    }
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

/// Refuses a model no configured provider can serve: a provider without a
/// key is a conflict the user fixes in Settings.
fn check_model(state: &AppState, model: &SessionModel) -> Result<(), ApiFailure> {
    state
        .agent
        .providers()
        .check_usable(&model.into())
        .map_err(|err| {
            let status = match err {
                ModelError::MissingApiKey { .. } | ModelError::NoProvider => StatusCode::CONFLICT,
                _ => StatusCode::BAD_REQUEST,
            };
            ApiFailure::new(status, err.to_string())
        })
}

async fn list_schedules(State(state): State<Arc<AppState>>) -> ApiResult<Vec<Schedule>> {
    Ok(Json(schedules::list_schedules(&state.db).await?))
}

async fn create_schedule(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateScheduleRequest>,
) -> ApiResult<Schedule> {
    check_model(&state, &body.model)?;
    let schedule =
        schedules::create_schedule(&state.db, &body, now_ms(), &schedules::local_zone()).await?;
    Ok(Json(schedule))
}

/// Edits a schedule; its next run is worked out again from now.
async fn update_schedule(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateScheduleRequest>,
) -> ApiResult<Schedule> {
    if let Some(model) = &body.model {
        check_model(&state, model)?;
    }
    let schedule =
        schedules::update_schedule(&state.db, &id, &body, now_ms(), &schedules::local_zone())
            .await?;
    Ok(Json(schedule))
}

/// Deletes a schedule and its history; the chats its runs created stay.
async fn delete_schedule(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    schedules::delete_schedule(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use agent::{
        model::{ModelClient, ModelEvent, ModelRequest},
        Agent,
    };
    use reqwest::StatusCode;
    use serde_json::{json, Value};
    use services::EventService;
    use tokio::sync::mpsc;

    use super::*;

    /// A model that answers every request with "done".
    pub(crate) struct Done;

    impl ModelClient for Done {
        fn stream(
            &self,
            _: ModelRequest,
        ) -> mpsc::Receiver<Result<ModelEvent, agent::model::ModelError>> {
            let (tx, rx) = mpsc::channel(4);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("done".into()))).await;
            });
            rx
        }
    }

    pub(crate) async fn state_with(model: Arc<dyn ModelClient>) -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(model, events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        })
    }

    pub(crate) async fn serve(state: Arc<AppState>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new().nest("/api", router()).with_state(state);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}/api")
    }

    pub(crate) fn model() -> Value {
        json!({ "provider": "default", "model": "default", "effort": "high" })
    }

    pub(crate) async fn send(
        method: reqwest::Method,
        url: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let res = reqwest::Client::new()
            .request(method, url)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = res.status();
        let text = res.text().await.unwrap();
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn schedules_are_created_listed_edited_and_deleted() {
        let api = serve(state_with(Arc::new(Done)).await).await;
        let before = now_ms();
        let (status, daily) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules"),
            json!({
                "name": " Morning digest ",
                "prompt": "Summarise the news",
                "rule": { "kind": "daily", "hour": 9, "minute": 0 },
                "model": model(),
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{daily}");
        assert_eq!(daily["name"], "Morning digest");
        assert_eq!(daily["paused"], false);
        let tz = schedules::local_zone();
        let rule = api_types::ScheduleRule::Daily { hour: 9, minute: 0 };
        let next = daily["next_run_at"].as_i64().unwrap();
        assert!(next > before);
        assert_eq!(next, schedules::next_run(&rule, before, &tz).unwrap());

        let (status, cron) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules"),
            json!({
                "name": "Half-hourly",
                "prompt": "Check the build",
                "rule": { "kind": "cron", "expression": "*/30 * * * *" },
                "model": model(),
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let next = cron["next_run_at"].as_i64().unwrap();
        assert!(next > before && next <= before + 30 * 60_000);
        assert_eq!(next % 60_000, 0, "runs on a whole minute");

        let (status, listed) = send(
            reqwest::Method::GET,
            &format!("{api}/schedules"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let names: Vec<&str> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Morning digest", "Half-hourly"]);

        let id = cron["id"].as_str().unwrap();
        let (status, edited) = send(
            reqwest::Method::PATCH,
            &format!("{api}/schedules/{id}"),
            json!({ "rule": { "kind": "hourly", "minute": 5 } }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(edited["rule"], json!({ "kind": "hourly", "minute": 5 }));
        assert_eq!(edited["prompt"], "Check the build");
        let next = edited["next_run_at"].as_i64().unwrap();
        assert_eq!(
            next,
            schedules::next_run(
                &api_types::ScheduleRule::Hourly { minute: 5 },
                next - 3_600_000,
                &tz
            )
            .unwrap()
        );

        let (status, _) = send(
            reqwest::Method::DELETE,
            &format!("{api}/schedules/{id}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(
            reqwest::Method::DELETE,
            &format!("{api}/schedules/{id}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_schedule_that_cannot_run_is_refused() {
        let api = serve(state_with(Arc::new(Done)).await).await;
        let url = format!("{api}/schedules");
        let body = |name: &str, rule: Value, model: Value| json!({ "name": name, "prompt": "go", "rule": rule, "model": model });
        let daily = json!({ "kind": "daily", "hour": 9, "minute": 0 });
        let cases = [
            (
                body(" ", daily.clone(), model()),
                StatusCode::BAD_REQUEST,
                "name",
            ),
            (
                body(
                    "x",
                    json!({ "kind": "cron", "expression": "* * *" }),
                    model(),
                ),
                StatusCode::BAD_REQUEST,
                "five fields",
            ),
            (
                body(
                    "x",
                    json!({ "kind": "daily", "hour": 24, "minute": 0 }),
                    model(),
                ),
                StatusCode::BAD_REQUEST,
                "out of range",
            ),
            (
                body(
                    "x",
                    daily,
                    json!({ "provider": "nope", "model": "x", "effort": "high" }),
                ),
                StatusCode::BAD_REQUEST,
                "nope",
            ),
        ];
        for (request, status, message) in cases {
            let (got, body) = send(reqwest::Method::POST, &url, request).await;
            assert_eq!(got, status, "{body}");
            assert!(body["error"].as_str().unwrap().contains(message), "{body}");
        }
        let (_, listed) = send(reqwest::Method::GET, &url, json!(null)).await;
        assert_eq!(listed, json!([]));
    }
}
