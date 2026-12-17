//! HTTP API for scratchpads (PRD 2.0 §7, issue #474): notes saved as
//! versions, each with a chat beside it that can read and add to it.

use std::sync::Arc;

use api_types::{
    CreateScratchpadRequest, CreateSessionRequest, Scratchpad, ScratchpadVersion, Session,
    UpdateScratchpadRequest,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use services::scratchpads::{self, ScratchpadError};

use crate::{projects::ApiFailure, state::AppState};

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/scratchpads", get(list).post(create))
        .route("/scratchpads/{id}", get(read).put(update).delete(delete))
        .route("/scratchpads/{id}/versions", get(versions))
        .route("/scratchpads/{id}/versions/{seq}/restore", post(restore))
        .route("/scratchpads/{id}/chat", post(open_chat))
}

impl From<ScratchpadError> for ApiFailure {
    fn from(err: ScratchpadError) -> Self {
        let message = err.to_string();
        match err {
            ScratchpadError::NotFound | ScratchpadError::VersionNotFound(_) => {
                ApiFailure::new(StatusCode::NOT_FOUND, message)
            }
            ScratchpadError::Changed => {
                ApiFailure::new(StatusCode::CONFLICT, message).code("scratchpad_changed")
            }
            ScratchpadError::TooLong => {
                ApiFailure::new(StatusCode::PAYLOAD_TOO_LARGE, message).code("scratchpad_too_long")
            }
            ScratchpadError::NothingToAdd => ApiFailure::new(StatusCode::BAD_REQUEST, message),
            ScratchpadError::Db(e) => {
                tracing::error!(error = %e, "database error");
                ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, message)
            }
        }
    }
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Vec<Scratchpad>> {
    Ok(Json(scratchpads::list(&state.db).await?))
}

async fn create(
    State(state): State<Arc<AppState>>,
    body: Option<Json<CreateScratchpadRequest>>,
) -> ApiResult<Scratchpad> {
    let body = body.map(|Json(body)| body).unwrap_or_default();
    Ok(Json(
        scratchpads::create(
            &state.db,
            body.title.as_deref(),
            body.body.as_deref(),
            body.template.as_deref(),
        )
        .await?,
    ))
}

async fn read(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> ApiResult<Scratchpad> {
    Ok(Json(scratchpads::get(&state.db, &id).await?))
}

async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateScratchpadRequest>,
) -> ApiResult<Scratchpad> {
    Ok(Json(
        scratchpads::update(&state.db, &id, &body.title, &body.body, body.base).await?,
    ))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    scratchpads::delete(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn versions(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<ScratchpadVersion>> {
    Ok(Json(scratchpads::versions(&state.db, &id).await?))
}

async fn restore(
    State(state): State<Arc<AppState>>,
    Path((id, seq)): Path<(String, i64)>,
) -> ApiResult<Scratchpad> {
    Ok(Json(scratchpads::restore(&state.db, &id, seq).await?))
}

/// The chat beside the scratchpad: the one it has, or a new one with the
/// default model, named after the scratchpad.
async fn open_chat(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Session> {
    let pad = scratchpads::get(&state.db, &id).await?;
    if let Some(chat_id) = pad.chat_id.as_deref() {
        if let Ok(session) = services::projects::get_session(&state.db, chat_id).await {
            return Ok(Json(session));
        }
    }
    let body = CreateSessionRequest::default();
    let (choice, approval_mode) = crate::projects::new_session_choices(&state, &body).await?;
    let (session, folder) = services::chats::create_chat_in(&state.db, Some(&choice), None).await?;
    scratchpads::set_chat(&state.db, &id, &session.id).await?;
    let title = if pad.title.is_empty() {
        "Scratchpad"
    } else {
        &pad.title
    };
    let session =
        services::projects::update_session(&state.db, &session.id, Some(title), None, None)
            .await
            .unwrap_or(session);
    let tools = crate::chat_folders::chat_tools(&state, &session.id, &folder).await;
    let session =
        crate::projects::start_session(&state, session, tools, &choice, approval_mode).await?;
    Ok(Json(
        crate::projects::in_default_work_mode(&state, session).await?,
    ))
}

#[cfg(test)]
mod tests {
    use std::{sync::Mutex, time::Duration};

    use agent::{
        model::{ModelClient, ModelError, ModelEvent, ModelRequest},
        Agent,
    };
    use reqwest::Method;
    use serde_json::{json, Value};
    use services::{log::SessionLog, EventService};
    use tokio::sync::mpsc;

    use super::*;

    /// Records the tools each request offers, and replies "ok".
    #[derive(Default)]
    struct RecordingModel(Mutex<Vec<Vec<String>>>);

    impl ModelClient for RecordingModel {
        fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            self.0
                .lock()
                .unwrap()
                .push(request.tools.iter().map(|t| t.name.to_string()).collect());
            let (tx, rx) = mpsc::channel(4);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("ok".into()))).await;
            });
            rx
        }
    }

    async fn start(model: Arc<RecordingModel>) -> (String, Arc<AppState>) {
        crate::test_support::chat_data_dir();
        let logs = std::env::temp_dir().join(format!(
            "ig-scratchpads-{}-{}",
            std::process::id(),
            next_id()
        ));
        let events = EventService::with_log(Arc::new(SessionLog::open(logs).unwrap()));
        let pool = db::connect(":memory:").await.unwrap();
        let state = Arc::new(AppState {
            agent: Agent::new(model, events.clone())
                .with_scratchpads(scratchpads::Pads::new(pool.clone())),
            db: pool,
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new()
            .nest("/api", crate::projects::router().merge(router()))
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api"), state)
    }

    fn next_id() -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    }

    async fn send(method: Method, url: &str, body: Value) -> (StatusCode, Value) {
        let res = reqwest::Client::new()
            .request(method, url)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = res.status();
        (status, res.json().await.unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn a_scratchpad_starts_from_a_template_and_keeps_its_versions() {
        let (api, _) = start(Arc::default()).await;
        let (status, pad) = send(
            Method::POST,
            &format!("{api}/scratchpads"),
            json!({ "title": " Standup ", "body": "## Done\n\n## Next", "template": "meeting" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(pad["title"], "Standup");
        assert_eq!(pad["template"], "meeting");
        let id = pad["id"].as_str().unwrap();
        let url = format!("{api}/scratchpads/{id}");

        // Two edits close together make one version.
        let (_, first) = send(
            Method::PUT,
            &url,
            json!({ "title": "Standup", "body": "## Done\n- a", "base": pad["updated_at"] }),
        )
        .await;
        let (status, second) = send(
            Method::PUT,
            &url,
            json!({ "title": "Standup", "body": "## Done\n- a\n- b", "base": first["updated_at"] }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (_, versions) = send(Method::GET, &format!("{url}/versions"), Value::Null).await;
        let versions = versions.as_array().unwrap();
        assert_eq!(versions.len(), 2, "{versions:?}");
        assert_eq!(versions[0]["source"], "edit");
        assert_eq!(versions[0]["body"], "## Done\n- a\n- b");
        assert_eq!(versions[1]["source"], "create");

        // A save made from a stale copy is refused.
        let (status, refused) = send(
            Method::PUT,
            &url,
            json!({ "title": "Standup", "body": "old", "base": pad["updated_at"] }),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(refused["code"], "scratchpad_changed");

        // Restoring the first version keeps the text it replaces.
        let (status, restored) = send(
            Method::POST,
            &format!("{url}/versions/1/restore"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(restored["body"], "## Done\n\n## Next");
        assert!(restored["updated_at"].as_i64() > second["updated_at"].as_i64());
        let (_, versions) = send(Method::GET, &format!("{url}/versions"), Value::Null).await;
        let sources: Vec<&str> = versions
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["source"].as_str().unwrap())
            .collect();
        assert_eq!(sources, ["restore", "edit", "create"]);

        let (status, _) = send(
            Method::POST,
            &format!("{url}/versions/9/restore"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = send(Method::DELETE, &url, Value::Null).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(Method::GET, &url, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn the_chat_beside_a_scratchpad_is_offered_its_tools() {
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start(model.clone()).await;
        let (_, pad) = send(Method::POST, &format!("{api}/scratchpads"), json!({})).await;
        let id = pad["id"].as_str().unwrap();
        let (status, chat) = send(
            Method::POST,
            &format!("{api}/scratchpads/{id}/chat"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{chat}");
        let chat_id = chat["id"].as_str().unwrap().to_owned();
        let (_, again) = send(
            Method::POST,
            &format!("{api}/scratchpads/{id}/chat"),
            Value::Null,
        )
        .await;
        assert_eq!(again["id"], chat_id.as_str());
        let (_, pad) = send(Method::GET, &format!("{api}/scratchpads/{id}"), Value::Null).await;
        assert_eq!(pad["chat_id"], chat_id.as_str());

        crate::routes::handle_client_message(
            &state,
            &json!({ "type": "send_message", "session_id": chat_id, "text": "hi" }).to_string(),
        )
        .await;
        for _ in 0..300 {
            if !model.0.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let tools = model.0.lock().unwrap()[0].clone();
        assert!(
            tools.iter().any(|t| t == agent::tools::SCRATCHPAD_INSERT),
            "{tools:?}"
        );
        assert!(
            tools.iter().any(|t| t == agent::tools::SCRATCHPAD_READ),
            "{tools:?}"
        );
    }
}
