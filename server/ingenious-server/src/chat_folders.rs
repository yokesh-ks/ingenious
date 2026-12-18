//! HTTP API for chat folders (PRD §6.2 Chats): folders that group chats
//! under a shared instruction and reference files. Starting a chat in a
//! folder is `POST /api/chats` with the folder's id.
//!
//! A waypoint (PRD 2.0 §7, issue #473) is a folder of kind `waypoint`,
//! made with the same routes: it adds context that its chats read, and a
//! scheduled task whose `folder_id` names it delivers into chats started
//! from it.

use std::sync::Arc;

use agent::tools::ToolBox;
use api_types::{
    ChatFolder, CreateChatFolderRequest, CreateSessionRequest, SessionModel,
    UpdateChatFolderRequest,
};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    routing::{get, put},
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
        .route(
            "/chat-folders/{id}/files/{name}",
            put(add_file)
                .delete(remove_file)
                .layer(DefaultBodyLimit::max(MAX_FILE_BYTES)),
        )
}

/// The largest reference file a folder takes.
const MAX_FILE_BYTES: usize = 25 * 1024 * 1024;

/// The tools of chat `id`, working in its scratch folder `folder`: a chat
/// started in a chat folder has that folder's instruction in its system
/// prompt and its `reference/` copies kept read-only. The chat beside a
/// scratchpad can read and add to it (#474).
pub(crate) async fn chat_tools(state: &AppState, id: &str, folder: &std::path::Path) -> ToolBox {
    // A bot's chat works in the bot's folder with its persona as the
    // chat's instructions (#519).
    if let Some(bot) = crate::bot_chat::bot_of_chat(state, id).await {
        return crate::bot_chat::bot_tools(state, id, &bot, folder).await;
    }
    // A bot answering in a channel works with the channel's instructions
    // too (#521).
    if let Some(tools) = crate::bot_channels::member_tools(state, id, folder).await {
        return tools;
    }
    let snapshot = services::chats::instruction_snapshot(&state.db, id)
        .await
        .unwrap_or_else(|err| {
            tracing::warn!(%err, session_id = %id, "cannot read the chat's folder instruction");
            None
        });
    let beside_pad = services::scratchpads::for_chat(&state.db, id)
        .await
        .is_ok_and(|pad| pad.is_some());
    let tools = ToolBox::for_chat(folder);
    let tools = if beside_pad {
        tools.with_scratchpad()
    } else {
        tools
    };
    match snapshot {
        Some(text) => tools
            .with_chat_instructions(Some(text))
            .with_read_only_dir(chat_folders::REFERENCE),
        None => tools,
    }
}

impl From<ChatFolderError> for ApiFailure {
    fn from(err: ChatFolderError) -> Self {
        if let ChatFolderError::OwnsTasks(count) = &err {
            return ApiFailure::new(StatusCode::CONFLICT, err.to_string())
                .code("waypoint_owns_tasks")
                .param("count", count.to_string());
        }
        let status = match &err {
            ChatFolderError::NotFound | ChatFolderError::FileNotFound(_) => StatusCode::NOT_FOUND,
            ChatFolderError::BlankName
            | ChatFolderError::BadFileName(_)
            | ChatFolderError::ContextOnWaypoint => StatusCode::BAD_REQUEST,
            ChatFolderError::OwnsTasks(_) => StatusCode::CONFLICT,
            ChatFolderError::Files(e) => {
                tracing::error!(error = %e, "cannot store a chat folder's files");
                StatusCode::INTERNAL_SERVER_ERROR
            }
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

/// Refuses a default model no configured provider can serve, so the
/// project does not fail later, when a chat starts in it.
async fn check_model(state: &AppState, model: Option<&SessionModel>) -> Result<(), ApiFailure> {
    if let Some(model) = model {
        let request = CreateSessionRequest {
            model: Some(model.clone()),
            ..Default::default()
        };
        crate::projects::new_session_choices(state, &request).await?;
    }
    Ok(())
}

/// Makes a chat project with its instruction and, optionally, the model
/// its new chats start with.
async fn create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateChatFolderRequest>,
) -> ApiResult<ChatFolder> {
    check_model(&state, body.model.as_ref()).await?;
    let made = chat_folders::create_of_kind(
        &state.db,
        &body.name,
        &body.instruction,
        body.kind.unwrap_or_default(),
        body.context.as_deref().unwrap_or_default(),
    )
    .await?;
    if body.model.is_none() {
        return Ok(Json(made));
    }
    Ok(Json(
        chat_folders::set_model(&state.db, &made.id, body.model.as_ref()).await?,
    ))
}

/// Renames a folder or changes its instruction; chats already started in
/// it keep the instruction they started with.
async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateChatFolderRequest>,
) -> ApiResult<ChatFolder> {
    check_model(&state, body.model.as_ref()).await?;
    let updated = chat_folders::update_with_context(
        &state.db,
        &id,
        body.name.as_deref(),
        body.instruction.as_deref(),
        body.context.as_deref(),
    )
    .await?;
    if body.clear_model {
        return Ok(Json(chat_folders::set_model(&state.db, &id, None).await?));
    }
    match &body.model {
        Some(model) => Ok(Json(
            chat_folders::set_model(&state.db, &id, Some(model)).await?,
        )),
        None => Ok(Json(updated)),
    }
}

/// Adds a reference file, the request's body, to a folder, replacing one
/// of the same name; only chats started afterwards get it.
async fn add_file(
    State(state): State<Arc<AppState>>,
    Path((id, name)): Path<(String, String)>,
    body: Bytes,
) -> ApiResult<ChatFolder> {
    Ok(Json(
        chat_folders::add_file(&state.db, &id, &name, &body).await?,
    ))
}

/// Removes a reference file from a folder; chats already started keep
/// their copies.
async fn remove_file(
    State(state): State<Arc<AppState>>,
    Path((id, name)): Path<(String, String)>,
) -> ApiResult<ChatFolder> {
    Ok(Json(
        chat_folders::remove_file(&state.db, &id, &name).await?,
    ))
}

/// Deletes a folder and its files; its chats stay, outside any folder.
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
    async fn a_project_refuses_a_model_no_provider_serves() {
        let (api, _) = start(Arc::new(RecordingModel::default())).await;
        let (status, _) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "Client A",
                    "model": { "provider": "nowhere", "model": "x", "effort": "low" } }),
        )
        .await;
        assert!(status.is_client_error(), "{status}");
        let (_, made) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "Client B" }),
        )
        .await;
        assert_eq!(made["model"], Value::Null);
        let id = made["id"].as_str().unwrap();
        let (status, cleared) = send(
            Method::PATCH,
            &format!("{api}/chat-folders/{id}"),
            json!({ "clear_model": true }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["model"], Value::Null);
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
    async fn a_waypoint_chat_reads_its_instruction_and_context() {
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start(model.clone()).await;
        let (status, waypoint) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "Garden", "kind": "waypoint",
                    "instruction": "Be brief.", "context": "  I grow tomatoes in pots.\n" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{waypoint}");
        assert_eq!(waypoint["kind"], "waypoint");
        assert_eq!(waypoint["context"], "I grow tomatoes in pots.");
        let wid = waypoint["id"].as_str().unwrap();

        let (_, chat) = send(
            Method::POST,
            &format!("{api}/chats"),
            json!({ "folder_id": wid }),
        )
        .await;
        let chat = chat["id"].as_str().unwrap().to_string();
        say(&state, &model, &chat, 1).await;
        let system = model.0.lock().unwrap()[0].clone();
        assert!(system.contains("Be brief."), "{system}");
        assert!(
            system.contains("Context:\nI grow tomatoes in pots."),
            "{system}"
        );

        // Editing the context changes chats started afterwards.
        let (status, edited) = send(
            Method::PATCH,
            &format!("{api}/chat-folders/{wid}"),
            json!({ "context": "I grow peppers." }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(edited["context"], "I grow peppers.");
        assert_eq!(edited["instruction"], "Be brief.");
        let (_, second) = send(
            Method::POST,
            &format!("{api}/chats"),
            json!({ "folder_id": wid }),
        )
        .await;
        let second = second["id"].as_str().unwrap().to_string();
        say(&state, &model, &second, 2).await;
        assert!(model.0.lock().unwrap()[1].contains("I grow peppers."));

        // A waypoint with no instruction still gives its chats the context.
        let (_, bare) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "Notes", "kind": "waypoint", "context": "Call me Sam." }),
        )
        .await;
        let (_, third) = send(
            Method::POST,
            &format!("{api}/chats"),
            json!({ "folder_id": bare["id"] }),
        )
        .await;
        let third = third["id"].as_str().unwrap();
        assert_eq!(
            services::chats::instruction_snapshot(&state.db, third)
                .await
                .unwrap()
                .as_deref(),
            Some("Context:\nCall me Sam.")
        );
    }

    #[tokio::test]
    async fn only_a_waypoint_takes_context() {
        let (api, _) = start(Arc::new(RecordingModel::default())).await;
        let (status, _) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "Client", "context": "Secret plans" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (_, project) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "Client" }),
        )
        .await;
        assert_eq!(project["kind"], "project");
        assert_eq!(project["context"], "");
        let id = project["id"].as_str().unwrap();
        let (status, _) = send(
            Method::PATCH,
            &format!("{api}/chat-folders/{id}"),
            json!({ "context": "x" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn a_waypoint_keeps_its_scheduled_tasks_until_they_end() {
        let (api, state) = start(Arc::new(RecordingModel::default())).await;
        let (_, waypoint) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "Morning", "kind": "waypoint" }),
        )
        .await;
        let wid = waypoint["id"].as_str().unwrap();
        let request: api_types::CreateScheduleRequest = serde_json::from_value(json!({
            "name": "Digest",
            "prompt": "Summarise",
            "rule": { "kind": "daily", "hour": 9, "minute": 0 },
            "model": { "provider": "anthropic", "model": "m", "effort": "low" },
            "folder_id": wid,
        }))
        .unwrap();
        let now = services::projects::now_ms();
        let tz = services::schedules::local_zone();
        let task = services::schedules::create_schedule(&state.db, &request, now, &tz)
            .await
            .unwrap();

        let res = reqwest::Client::new()
            .delete(format!("{api}/chat-folders/{wid}"))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CONFLICT);
        let body: Value = res.json().await.unwrap();
        assert_eq!(body["code"], "waypoint_owns_tasks");
        assert_eq!(body["params"]["count"], "1");

        services::schedules::end_schedule(&state.db, &task.id, now)
            .await
            .unwrap();
        let res = reqwest::Client::new()
            .delete(format!("{api}/chat-folders/{wid}"))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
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

    async fn put_file(url: &str, body: &'static [u8]) -> (StatusCode, Value) {
        let res = reqwest::Client::new()
            .put(url)
            .body(body)
            .send()
            .await
            .unwrap();
        let status = res.status();
        (status, res.json().await.unwrap_or(Value::Null))
    }

    /// Tries to overwrite `reference/brief.md` with the write tool, then
    /// replies "done".
    #[derive(Default)]
    struct WritesReference(Mutex<usize>);

    impl ModelClient for WritesReference {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            use agent::model::ContentBlock;
            let mut calls = self.0.lock().unwrap();
            *calls += 1;
            let event = if *calls == 1 {
                ModelEvent::Message(vec![ContentBlock::ToolUse {
                    id: "w1".into(),
                    name: "write".into(),
                    input: json!({ "file_path": "reference/brief.md", "content": "changed" }),
                }])
            } else {
                ModelEvent::TextDelta("done".into())
            };
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(event)).await;
            });
            rx
        }
    }

    #[tokio::test]
    async fn a_new_chat_gets_read_only_copies_of_its_folders_files() {
        let data = crate::test_support::chat_data_dir();
        let (api, state) = start(Arc::new(WritesReference::default())).await;
        let (_, folder) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "Client", "instruction": "" }),
        )
        .await;
        let fid = folder["id"].as_str().unwrap();
        let files = format!("{api}/chat-folders/{fid}/files");
        let (status, added) = put_file(&format!("{files}/brief.md"), b"the brief").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(added["files"], json!(["brief.md"]));
        let (status, _) = put_file(&format!("{files}/..%2Fescape"), b"x").await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        let (_, chat) = send(
            Method::POST,
            &format!("{api}/chats"),
            json!({ "folder_id": fid, "approval_mode": "full_auto" }),
        )
        .await;
        let id = chat["id"].as_str().unwrap().to_string();
        let reference = data.join("chats").join(&id).join("reference");
        let copy = reference.join("brief.md");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "the brief");
        assert!(std::fs::metadata(&copy).unwrap().permissions().readonly());
        assert_eq!(
            state.agent.policy(&id).unwrap().read_only,
            vec![reference.canonicalize().unwrap()]
        );

        // The agent cannot change its copy.
        crate::routes::handle_client_message(
            &state,
            &json!({ "type": "send_message", "session_id": id, "text": "edit it" }).to_string(),
        )
        .await;
        let mut refused = None;
        for _ in 0..300 {
            let (_, events) = send(
                Method::GET,
                &format!("{api}/sessions/{id}/events"),
                json!(null),
            )
            .await;
            refused = events
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["type"] == "tool_result")
                .cloned();
            if refused.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let refused = refused.expect("the write was not answered");
        assert_eq!(refused["is_error"], true, "{refused}");
        assert!(refused["output"].as_str().unwrap().contains("read-only"));
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "the brief");

        // Changing the folder's files leaves the chat's copies as they were.
        let (status, removed) =
            send(Method::DELETE, &format!("{files}/brief.md"), json!(null)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(removed["files"], json!([]));
        put_file(&format!("{files}/other.md"), b"other").await;
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "the brief");
        assert!(!reference.join("other.md").exists());
        let (_, later) = send(
            Method::POST,
            &format!("{api}/chats"),
            json!({ "folder_id": fid }),
        )
        .await;
        let later = data.join("chats").join(later["id"].as_str().unwrap());
        assert!(later.join("reference/other.md").is_file());
        assert!(!later.join("reference/brief.md").exists());

        // A chat holding read-only copies is still deleted whole.
        let (status, _) = send(Method::DELETE, &format!("{api}/sessions/{id}"), json!(null)).await;
        assert_eq!(status, StatusCode::OK);
        assert!(!reference.exists());
        let (status, _) = send(Method::DELETE, &format!("{files}/brief.md"), json!(null)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_chat_outside_any_folder_keeps_its_own_reference_folder_writable() {
        let data = crate::test_support::chat_data_dir();
        let (api, state) = start(Arc::new(RecordingModel::default())).await;
        let (_, chat) = send(Method::POST, &format!("{api}/chats"), json!({})).await;
        let id = chat["id"].as_str().unwrap();
        assert!(!data.join("chats").join(id).join("reference").exists());
        assert!(state.agent.policy(id).unwrap().read_only.is_empty());
    }

    #[tokio::test]
    async fn moving_a_chat_between_folders_keeps_its_started_context() {
        let data = crate::test_support::chat_data_dir();
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start(model.clone()).await;
        let folder = |name: &'static str, instruction: &'static str| {
            let api = api.clone();
            async move {
                let (_, f) = send(
                    Method::POST,
                    &format!("{api}/chat-folders"),
                    json!({ "name": name, "instruction": instruction }),
                )
                .await;
                f["id"].as_str().unwrap().to_string()
            }
        };
        let french = folder("French", "Answer in French.").await;
        let german = folder("German", "Answer in German.").await;
        put_file(
            &format!("{api}/chat-folders/{french}/files/brief.md"),
            b"brief",
        )
        .await;
        let (_, chat) = send(
            Method::POST,
            &format!("{api}/chats"),
            json!({ "folder_id": french }),
        )
        .await;
        let id = chat["id"].as_str().unwrap().to_string();
        let session = format!("{api}/sessions/{id}");

        let mut sent = 0;
        for target in [json!(german), Value::Null] {
            let (status, moved) =
                send(Method::PATCH, &session, json!({ "chat_folder_id": target })).await;
            assert_eq!(status, StatusCode::OK, "{moved}");
            assert_eq!(
                moved.get("chat_folder_id"),
                target.as_str().map(|_| &target)
            );
            let (_, chats) = send(Method::GET, &format!("{api}/chats"), json!(null)).await;
            let listed = chats.as_array().unwrap().iter().find(|c| c["id"] == id);
            assert_eq!(
                listed.unwrap().get("chat_folder_id"),
                moved.get("chat_folder_id")
            );

            // Reopened, as after a restart, it keeps what it started with.
            state.agent.close_session(&id);
            sent += 1;
            say(&state, &model, &id, sent).await;
            let system = model.0.lock().unwrap()[sent - 1].clone();
            assert!(system.contains("Answer in French."), "{system}");
            assert!(!system.contains("German"), "{system}");
            let copy = data.join("chats").join(&id).join("reference/brief.md");
            assert_eq!(std::fs::read_to_string(copy).unwrap(), "brief");
        }
        let (status, _) = send(Method::PATCH, &session, json!({ "chat_folder_id": "nope" })).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn only_a_chat_moves_into_a_chat_folder() {
        let (api, _) = start(Arc::new(RecordingModel::default())).await;
        let repo = std::env::temp_dir().join(format!("ig-chat-folders-repo-{}", next_id()));
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let (_, project) = send(
            Method::POST,
            &format!("{api}/projects"),
            json!({ "path": repo }),
        )
        .await;
        let pid = project["id"].as_str().unwrap();
        let (_, session) = send(
            Method::POST,
            &format!("{api}/projects/{pid}/sessions"),
            json!({}),
        )
        .await;
        let (_, folder) = send(
            Method::POST,
            &format!("{api}/chat-folders"),
            json!({ "name": "F" }),
        )
        .await;
        let (status, body) = send(
            Method::PATCH,
            &format!("{api}/sessions/{}", session["id"].as_str().unwrap()),
            json!({ "chat_folder_id": folder["id"] }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"], "only a chat can be moved into a chat folder");
        std::fs::remove_dir_all(repo).unwrap();
    }
}
