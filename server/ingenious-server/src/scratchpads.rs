//! HTTP API for scratchpads (PRD 2.0 §7, issue #474): notes saved as
//! versions, each with a chat beside it that can read and add to it.

use std::sync::Arc;

use api_types::{
    CreateScratchpadRequest, CreateSessionRequest, Scratchpad, ScratchpadVersion, Session,
    UpdateScratchpadRequest,
};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, StatusCode},
    response::Response,
    routing::{get, post},
    Json, Router,
};
use services::scratchpad_promotion::{self, PromoteError};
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
        .route("/scratchpads/{id}/presentation", get(presentation))
        .route("/scratchpads/{id}/promote/wiki", post(promote_to_wiki))
        .route("/scratchpads/{id}/promote/artifact", post(publish_artifact))
}

impl From<PromoteError> for ApiFailure {
    fn from(err: PromoteError) -> Self {
        let message = err.to_string();
        match err {
            PromoteError::Untitled => {
                ApiFailure::new(StatusCode::BAD_REQUEST, message).code("scratchpad_untitled")
            }
            PromoteError::Empty => {
                ApiFailure::new(StatusCode::BAD_REQUEST, message).code("scratchpad_empty")
            }
            PromoteError::Scratchpad(e) => e.into(),
            PromoteError::Wiki(e) => e.into(),
            PromoteError::Artifact(e) => e.into(),
            PromoteError::Db(e) => {
                tracing::error!(error = %e, "database error");
                ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, message)
            }
        }
    }
}

/// `POST /api/scratchpads/{id}/promote/wiki`: makes the scratchpad a Work
/// Wiki page, or updates the page it became (#614).
async fn promote_to_wiki(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Scratchpad> {
    let now = services::projects::now_ms();
    Ok(Json(
        scratchpad_promotion::to_wiki(&state.db, &id, now).await?,
    ))
}

/// `POST /api/scratchpads/{id}/promote/artifact`: publishes the scratchpad
/// as a document artifact, or as the next version of the one it became.
async fn publish_artifact(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Scratchpad> {
    let pad = scratchpads::get(&state.db, &id).await?;
    let now = services::projects::now_ms();
    let stored = crate::artifacts::blocking(move || {
        scratchpad_promotion::publish(&services::artifacts::default_root(), &pad, now)
    })
    .await??;
    Ok(Json(
        scratchpad_promotion::record_artifact(&state.db, &id, &stored).await?,
    ))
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

/// A name safe in a download header: letters, digits, spaces and dashes.
fn file_name(title: &str) -> String {
    let name: String = title
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-");
    let name: String = name.chars().take(60).collect();
    if name.is_empty() || !name.is_ascii() {
        "presentation".into()
    } else {
        name
    }
}

/// `GET /api/scratchpads/{id}/presentation`: the scratchpad as a `.pptx`
/// download (#475, Beta), written by the slide-deck skill's script.
async fn presentation(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, ApiFailure> {
    let pad = scratchpads::get(&state.db, &id).await?;
    let outline = services::presentations::outline(&pad.title, &pad.body).ok_or_else(|| {
        ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "the scratchpad has nothing to put on slides",
        )
        .code("presentation_empty")
    })?;
    let unavailable = |why: String| {
        tracing::warn!(%why, "cannot write the presentation");
        ApiFailure::new(
            StatusCode::SERVICE_UNAVAILABLE,
            format!("presentations cannot be made here: {why}"),
        )
        .code("presentation_unavailable")
    };
    let script = state
        .agent
        .skill_folders()
        .builtin
        .as_ref()
        .map(|dir| dir.join("slide-deck/scripts/build-deck.mjs"))
        .ok_or_else(|| unavailable("the built-in skills are not installed".into()))?;
    let bytes = services::presentations::build(&script, &outline)
        .await
        .map_err(unavailable)?;
    Response::builder()
        .header(
            header::CONTENT_TYPE,
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        )
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}.pptx\"", file_name(&pad.title)),
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(|e| ApiFailure::internal(e.to_string()))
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
            .nest(
                "/api",
                crate::projects::router()
                    .merge(router())
                    .merge(crate::artifacts::api_router()),
            )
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
    async fn a_scratchpad_is_promoted_to_the_wiki_and_published_as_an_artifact() {
        let (api, _) = start(Arc::default()).await;
        let (_, pad) = send(
            Method::POST,
            &format!("{api}/scratchpads"),
            json!({ "title": "Launch notes", "body": "# Launch\n- ship it" }),
        )
        .await;
        let id = pad["id"].as_str().unwrap();
        let (status, promoted) = send(
            Method::POST,
            &format!("{api}/scratchpads/{id}/promote/wiki"),
            json!({}),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let page = promoted["wiki_page_id"].as_str().unwrap().to_owned();
        let (status, published) = send(
            Method::POST,
            &format!("{api}/scratchpads/{id}/promote/artifact"),
            json!({}),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(published["wiki_page_id"], page.as_str());
        let artifact = published["artifact_id"].as_str().unwrap();
        let (status, listed) = send(Method::GET, &format!("{api}/artifacts"), Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert!(listed
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == artifact && a["kind"] == "doc"));

        let (_, untitled) = send(
            Method::POST,
            &format!("{api}/scratchpads"),
            json!({ "title": "", "body": "text" }),
        )
        .await;
        let blank = untitled["id"].as_str().unwrap();
        let (status, refused) = send(
            Method::POST,
            &format!("{api}/scratchpads/{blank}/promote/wiki"),
            json!({}),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(refused["code"], "scratchpad_untitled");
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

    #[tokio::test]
    async fn a_scratchpad_downloads_as_a_slide_deck() {
        crate::test_support::chat_data_dir();
        let builtin = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/launcher/skills/builtin");
        let events = EventService::new();
        let pool = db::connect(":memory:").await.unwrap();
        let state = Arc::new(AppState {
            agent: Agent::new(Arc::new(RecordingModel::default()), events.clone()).with_skills(
                agent::skills::SkillFolders {
                    builtin: Some(builtin),
                    ..Default::default()
                },
            ),
            db: pool,
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let empty = scratchpads::create(&state.db, Some("Blank"), None, None)
            .await
            .unwrap();
        let refused = presentation(State(state.clone()), Path(empty.id))
            .await
            .unwrap_err();
        assert_eq!(refused.code, Some("presentation_empty"));

        let pad = scratchpads::create(
            &state.db,
            Some("Q3 plan: web"),
            Some("# Goals\n- Launch web\n  - in May\n\nWe agreed.\n\n# Risks\n- Budget"),
            None,
        )
        .await
        .unwrap();
        let res = presentation(State(state.clone()), Path(pad.id))
            .await
            .unwrap();
        assert_eq!(
            res.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"Q3-plan-web.pptx\""
        );
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(bytes.starts_with(b"PK"), "a zip package");
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            text.contains("ppt/slides/slide3.xml"),
            "title slide and two more"
        );
        assert!(!text.contains("ppt/slides/slide4.xml"));

        // Without the built-in skills the host says it cannot.
        let bare = Arc::new(AppState {
            agent: Agent::new(Arc::new(RecordingModel::default()), state.events.clone()),
            db: state.db.clone(),
            events: state.events.clone(),
            terminals: Default::default(),
            settings: Default::default(),
        });
        let missing = presentation(State(bare), Path(pad_id(&state).await))
            .await
            .unwrap_err();
        assert_eq!(missing.code, Some("presentation_unavailable"));
    }

    async fn pad_id(state: &AppState) -> String {
        scratchpads::list(&state.db)
            .await
            .unwrap()
            .into_iter()
            .find(|p| p.title == "Q3 plan: web")
            .unwrap()
            .id
    }
}
