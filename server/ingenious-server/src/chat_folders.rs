//! HTTP API for chat folders (PRD §6.2 Chats): folders that group chats
//! under a shared instruction. Starting a chat in a folder is
//! `POST /api/chats` with the folder's id.

use std::sync::Arc;

use api_types::{ChatFolder, CreateChatFolderRequest, UpdateChatFolderRequest};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use services::chat_folders::{self, ChatFolderError};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/chat-folders", get(list).post(create))
        .route(
            "/chat-folders/{id}",
            axum::routing::patch(update).delete(delete),
        )
}

impl From<ChatFolderError> for ApiFailure {
    fn from(err: ChatFolderError) -> Self {
        let status = match &err {
            ChatFolderError::NotFound => StatusCode::NOT_FOUND,
            ChatFolderError::BlankName => StatusCode::BAD_REQUEST,
            ChatFolderError::Db(e) => {
                tracing::error!(error = %e, "database error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiFailure::new(status, err.to_string())
    }
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

/// Every chat folder, by name.
async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Vec<ChatFolder>> {
    Ok(Json(chat_folders::list(&state.db).await?))
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateChatFolderRequest>,
) -> ApiResult<ChatFolder> {
    Ok(Json(
        chat_folders::create(&state.db, &body.name, &body.instruction).await?,
    ))
}

/// Renames a folder or changes its instruction; chats already started in
/// it keep the instruction they started with.
async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateChatFolderRequest>,
) -> ApiResult<ChatFolder> {
    Ok(Json(
        chat_folders::update(
            &state.db,
            &id,
            body.name.as_deref(),
            body.instruction.as_deref(),
        )
        .await?,
    ))
}

/// Deletes a folder; its chats stay, outside any folder.
async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    chat_folders::delete(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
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

    /// Records the system prompt of each request, and replies "ok".
    #[derive(Default)]
    struct RecordingModel(Mutex<Vec<String>>);

    impl ModelClient for RecordingModel {
        fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            self.0
                .lock()
                .unwrap()
                .push(request.system.unwrap_or_default());
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("ok".into()))).await;
            });
            rx
        }
    }

    async fn start(model: Arc<dyn ModelClient>) -> (String, Arc<AppState>) {
        crate::test_support::chat_data_dir();
        let logs = std::env::temp_dir().join(format!(
            "ig-chat-folders-{}-{}",
            std::process::id(),
            next_id()
        ));
        let events = EventService::with_log(Arc::new(SessionLog::open(logs).unwrap()));
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(model, events.clone()),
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

    /// Sends `text` in `id` and waits until the model has seen `count`
    /// requests in all.
    async fn say(state: &AppState, model: &RecordingModel, id: &str, count: usize) {
        crate::routes::handle_client_message(
            state,
            &json!({ "type": "send_message", "session_id": id, "text": "hi" }).to_string(),
        )
        .await;
        for _ in 0..300 {
            if model.0.lock().unwrap().len() >= count && !state.agent.is_running(id) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the model was not called");
    }

    #[tokio::test]
    async fn folders_are_created_listed_edited_and_deleted() {
        let (api, _) = start(Arc::new(RecordingModel::default())).await;
        let (status, folder) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "  Client A ", "instruction": "Answer in French.\n" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(folder["name"], "Client A");
        assert_eq!(folder["instruction"], "Answer in French.");
        let id = folder["id"].as_str().unwrap();

        let (status, _) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": " ", "instruction": "" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        let (status, edited) = send(
            Method::PATCH,
            &format!("{api}/chat-folders/{id}"),
            json!({ "instruction": "Answer in German." }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(edited["name"], "Client A");
        assert_eq!(edited["instruction"], "Answer in German.");

        let (_, listed) = send(Method::GET, &format!("{api}/chat-folders"), json!(null)).await;
        assert_eq!(listed, json!([edited]));

        let (status, _) = send(
            Method::PATCH,
            &format!("{api}/chat-folders/nope"),
            json!({ "name": "x" }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = send(
            Method::DELETE,
            &format!("{api}/chat-folders/{id}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(
            Method::DELETE,
            &format!("{api}/chat-folders/{id}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_chat_starts_with_its_folders_instruction_and_keeps_it_after_an_edit() {
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start(model.clone()).await;
        let (_, folder) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "French", "instruction": "Answer in French." }),
        )
        .await;
        let fid = folder["id"].as_str().unwrap();
        let (status, first) = send(
            Method::POST,
            &format!("{api}/chats"),
            json!({ "folder_id": fid }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(first["chat_folder_id"], fid);
        let first = first["id"].as_str().unwrap().to_string();

        say(&state, &model, &first, 1).await;
        assert!(model.0.lock().unwrap()[0].contains("Answer in French."));

        send(
            Method::PATCH,
            &format!("{api}/chat-folders/{fid}"),
            json!({ "instruction": "Answer in German." }),
        )
        .await;
        let (_, second) = send(
            Method::POST,
            &format!("{api}/chats"),
            json!({ "folder_id": fid }),
        )
        .await;
        let second = second["id"].as_str().unwrap().to_string();
        say(&state, &model, &second, 2).await;
        assert!(model.0.lock().unwrap()[1].contains("Answer in German."));

        // Reopened, as after a restart, the first chat keeps its instruction.
        state.agent.close_session(&first);
        say(&state, &model, &first, 3).await;
        let system = model.0.lock().unwrap()[2].clone();
        assert!(system.contains("Answer in French."), "{system}");
        assert!(!system.contains("German"), "{system}");
        let (_, events) = send(
            Method::GET,
            &format!("{api}/sessions/{first}/events"),
            json!(null),
        )
        .await;
        let logged: Vec<&str> = events
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"] == "system_prompt")
            .map(|e| e["text"].as_str().unwrap())
            .collect();
        assert!(!logged.is_empty());
        assert!(logged.iter().all(|text| text.contains("Answer in French.")));
    }

    #[tokio::test]
    async fn a_chat_cannot_start_in_an_unknown_folder() {
        let (api, _) = start(Arc::new(RecordingModel::default())).await;
        let (status, body) = send(
            Method::POST,
            &format!("{api}/chats"),
            json!({ "folder_id": "nope" }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"], "chat folder not found");
    }
}
