//! The host's OpenAI-compatible API (Issue #479): other apps list the
//! models at `GET /v1/models` and chat at `POST /v1/chat/completions` with
//! a key the user made in Settings → Local API. Each key has scopes and a
//! rate limit, and only a hash of it is kept. Answers and errors take
//! OpenAI's shapes, so existing clients work unchanged.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use agent::model::{ChatMessage, ContentBlock, ModelEvent, ModelRequest};
use agent::providers::ModelChoice;
use api_types::{ApiKey, ApiKeyScope, CreateApiKeyRequest, CreatedApiKey};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use db::api_keys::ApiKeyRow;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{projects::ApiFailure, state::AppState};

/// The key-management routes, under `/api`.
pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/settings/api-keys", get(list_keys).post(create_key))
        .route("/settings/api-keys/{id}", delete(revoke_key))
}

/// The OpenAI-compatible routes, at the host's root.
pub fn public_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/models", get(models))
        .route("/v1/chat/completions", post(chat))
}

// i18n: not translatable (key prefix)
const KEY_PREFIX: &str = "ing_";
const SHOWN: usize = 8;
const MAX_NAME: usize = 80;
const MAX_RATE: u32 = 10_000;

fn hash(key: &str) -> String {
    Sha256::digest(key.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn random_hex(bytes: usize) -> Result<String, ApiFailure> {
    use ring::rand::SecureRandom;
    let mut buf = vec![0u8; bytes];
    ring::rand::SystemRandom::new()
        .fill(&mut buf)
        .map_err(|_| ApiFailure::internal("cannot make a key"))?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

fn scopes_of(row: &ApiKeyRow) -> Vec<ApiKeyScope> {
    row.scopes
        .split(',')
        .filter_map(ApiKeyScope::parse)
        .collect()
}

fn described(row: &ApiKeyRow) -> ApiKey {
    ApiKey {
        id: row.id.clone(),
        name: row.name.clone(),
        prefix: row.prefix.clone(),
        scopes: scopes_of(row),
        rate_limit_per_minute: u32::try_from(row.rate_limit).unwrap_or(0),
        created_at: row.created_at,
        last_used_at: row.last_used_at,
    }
}

fn db_failure(e: impl std::fmt::Display) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

async fn list_keys(State(state): State<Arc<AppState>>) -> Result<Json<Vec<ApiKey>>, ApiFailure> {
    let rows = db::api_keys::list(&state.db).await.map_err(db_failure)?;
    Ok(Json(rows.iter().map(described).collect()))
}

async fn create_key(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateApiKeyRequest>,
) -> Result<Json<CreatedApiKey>, ApiFailure> {
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "give the key a name of up to 80 characters",
        )
        .code("api_key_bad_name"));
    }
    if body.scopes.is_empty() {
        return Err(
            ApiFailure::new(StatusCode::BAD_REQUEST, "a key needs at least one scope")
                .code("api_key_no_scope"),
        );
    }
    if body.rate_limit_per_minute == 0 || body.rate_limit_per_minute > MAX_RATE {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "the rate limit must be 1 to 10000 a minute",
        )
        .code("api_key_bad_rate"));
    }
    let mut scopes: Vec<&str> = body.scopes.iter().map(|s| s.as_str()).collect();
    scopes.sort_unstable();
    scopes.dedup();
    let key = format!("{KEY_PREFIX}{}", random_hex(24)?);
    let row = ApiKeyRow {
        id: random_hex(8)?,
        name: name.to_string(),
        prefix: key[..SHOWN].to_string(),
        scopes: scopes.join(","),
        rate_limit: i64::from(body.rate_limit_per_minute),
        created_at: services::projects::now_ms(),
        last_used_at: None,
    };
    db::api_keys::create(&state.db, &row, &hash(&key))
        .await
        .map_err(db_failure)?;
    Ok(Json(CreatedApiKey {
        key,
        record: described(&row),
    }))
}

async fn revoke_key(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    if db::api_keys::revoke(&state.db, &id)
        .await
        .map_err(db_failure)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiFailure::new(StatusCode::NOT_FOUND, "there is no such key").code("api_key_unknown"))
    }
}

/// An error in OpenAI's shape.
fn openai_error(status: StatusCode, kind: &str, message: impl Into<String>) -> Response {
    let body = json!({"error": {"message": message.into(), "type": kind, "code": kind}});
    (status, Json(body)).into_response()
}

/// Requests each key made in the current minute.
static WINDOWS: Mutex<Option<HashMap<String, (Instant, u32)>>> = Mutex::new(None);

/// Whether `id` may make one more request this minute; counts it if so.
fn within_rate(id: &str, limit: i64) -> bool {
    let mut windows = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let windows = windows.get_or_insert_with(HashMap::new);
    let now = Instant::now();
    let window = windows.entry(id.to_string()).or_insert((now, 0));
    if now.duration_since(window.0) >= Duration::from_secs(60) {
        *window = (now, 0);
    }
    if i64::from(window.1) >= limit {
        return false;
    }
    window.1 += 1;
    true
}

/// The key a request carries, if it is valid, has `scope` and is within
/// its rate limit.
pub(crate) async fn authorize(
    state: &AppState,
    headers: &HeaderMap,
    scope: ApiKeyScope,
) -> Result<ApiKeyRow, Response> {
    let presented = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|k| k.starts_with(KEY_PREFIX));
    let unauthorized = || {
        openai_error(
            StatusCode::UNAUTHORIZED,
            "invalid_api_key",
            "Provide a valid Ingenious API key as a Bearer token.",
        )
    };
    let Some(presented) = presented else {
        return Err(unauthorized());
    };
    let row = db::api_keys::by_hash(&state.db, &hash(presented))
        .await
        .map_err(|e| {
            openai_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "server_error",
                e.to_string(),
            )
        })?
        .ok_or_else(unauthorized)?;
    if !scopes_of(&row).contains(&scope) {
        return Err(openai_error(
            StatusCode::FORBIDDEN,
            "insufficient_scope",
            format!("This key may not use the {} scope.", scope.as_str()),
        ));
    }
    if !within_rate(&row.id, row.rate_limit) {
        return Err(openai_error(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limit_exceeded",
            format!("This key allows {} requests a minute.", row.rate_limit),
        ));
    }
    let _ = db::api_keys::touch(&state.db, &row.id, services::projects::now_ms()).await;
    Ok(row)
}

/// Every configured model, named `provider/model`.
async fn models(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(refused) = authorize(&state, &headers, ApiKeyScope::Models).await {
        return refused;
    }
    crate::settings::refresh_ollama(&state).await;
    let catalog = state.agent.providers().catalog();
    let data: Vec<Value> = catalog
        .providers
        .iter()
        .flat_map(|p| {
            p.models.iter().map(move |m| {
                json!({"id": format!("{}/{}", p.id, m.id), "object": "model", "created": 0, "owned_by": p.id})
            })
        })
        .collect();
    Json(json!({"object": "list", "data": data})).into_response()
}

#[derive(Deserialize)]
struct ChatBody {
    model: String,
    messages: Vec<IncomingMessage>,
    #[serde(default)]
    stream: bool,
    #[serde(default)]
    max_tokens: Option<u32>,
    #[serde(default)]
    max_completion_tokens: Option<u32>,
}

#[derive(Deserialize)]
struct IncomingMessage {
    role: String,
    #[serde(default)]
    content: Value,
}

/// The text of a message's content, a string or a list of text parts.
fn text_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// `provider/model`, or a bare model id the first configured provider
/// offering it serves.
pub(crate) fn choose(state: &AppState, model: &str) -> Option<ModelChoice> {
    let catalog = state.agent.providers().catalog();
    let pick = |provider: &str, id: &str| {
        catalog
            .providers
            .iter()
            .any(|p| p.id == provider && p.models.iter().any(|m| m.id == id))
            .then(|| ModelChoice {
                provider: provider.to_string(),
                model: id.to_string(),
                effort: None,
            })
    };
    if let Some(found) = model.split_once('/').and_then(|(p, id)| pick(p, id)) {
        return Some(found);
    }
    catalog
        .providers
        .iter()
        .find(|p| p.models.iter().any(|m| m.id == model))
        .and_then(|p| pick(&p.id, model))
}

async fn chat(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<ChatBody>, axum::extract::rejection::JsonRejection>,
) -> Response {
    if let Err(refused) = authorize(&state, &headers, ApiKeyScope::Chat).await {
        return refused;
    }
    let Ok(Json(body)) = body else {
        return openai_error(
            StatusCode::BAD_REQUEST,
            "invalid_request_error",
            "The body must be a chat completion request.",
        );
    };
    crate::settings::refresh_ollama(&state).await;
    let Some(choice) = choose(&state, &body.model) else {
        return openai_error(
            StatusCode::NOT_FOUND,
            "model_not_found",
            format!("No configured provider serves {}.", body.model),
        );
    };
    let client = match state.agent.providers().resolve(&choice) {
        Ok(client) => client,
        Err(e) => return openai_error(StatusCode::NOT_FOUND, "model_not_found", e.to_string()),
    };
    let mut system = Vec::new();
    let mut messages = Vec::new();
    for message in &body.messages {
        let text = text_of(&message.content);
        match message.role.as_str() {
            "system" | "developer" => system.push(text),
            "assistant" => messages.push(ChatMessage::assistant_text(text)),
            _ => messages.push(ChatMessage::user_text(text)),
        }
    }
    if messages.is_empty() {
        return openai_error(
            StatusCode::BAD_REQUEST,
            "invalid_request_error",
            "Send at least one user message.",
        );
    }
    let request = ModelRequest {
        messages,
        tools: Vec::new(),
        system: (!system.is_empty()).then(|| system.join("\n\n")),
        effort: None,
        max_tokens: body.max_completion_tokens.or(body.max_tokens),
    };
    let model = format!("{}/{}", choice.provider, choice.model);
    let replies = client.stream(request);
    let id = format!("chatcmpl-{}", random_hex(12).unwrap_or_default());
    let created = services::projects::now_ms() / 1000;
    if body.stream {
        stream_reply(replies, id, model, created)
    } else {
        whole_reply(replies, id, model, created).await
    }
}

type Replies = tokio::sync::mpsc::Receiver<Result<ModelEvent, agent::model::ModelError>>;

async fn whole_reply(mut replies: Replies, id: String, model: String, created: i64) -> Response {
    let mut text = String::new();
    let mut usage = None;
    while let Some(reply) = replies.recv().await {
        match reply {
            Ok(ModelEvent::TextDelta(delta)) => text.push_str(&delta),
            Ok(ModelEvent::Usage(u)) => usage = Some(u),
            Ok(ModelEvent::Message(blocks)) => {
                let whole: String = blocks
                    .iter()
                    .filter_map(|b| match b {
                        ContentBlock::Text { text } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                if !whole.is_empty() {
                    text = whole;
                }
            }
            Ok(_) => {}
            Err(e) => {
                return openai_error(StatusCode::BAD_GATEWAY, "upstream_error", e.to_string())
            }
        }
    }
    let mut answer = json!({
        "id": id,
        "object": "chat.completion",
        "created": created,
        "model": model,
        "choices": [{"index": 0, "message": {"role": "assistant", "content": text}, "finish_reason": "stop"}],
    });
    if let Some(u) = usage {
        answer["usage"] = json!({
            "prompt_tokens": u.input + u.cache_read + u.cache_write,
            "completion_tokens": u.output,
            "total_tokens": u.input + u.cache_read + u.cache_write + u.output,
        });
    }
    Json(answer).into_response()
}

fn stream_reply(replies: Replies, id: String, model: String, created: i64) -> Response {
    let chunk = move |delta: Value, finish: Option<&str>| {
        let body = json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": model,
            "choices": [{"index": 0, "delta": delta, "finish_reason": finish}],
        });
        format!("data: {body}\n\n")
    };
    let first = chunk(json!({"role": "assistant"}), None);
    let events = futures_util::stream::unfold(
        (replies, Some(first), false),
        move |(mut replies, pending, done)| {
            let chunk = chunk.clone();
            async move {
                if let Some(text) = pending {
                    return Some((
                        Ok::<_, std::convert::Infallible>(text),
                        (replies, None, done),
                    ));
                }
                if done {
                    return None;
                }
                loop {
                    match replies.recv().await {
                        Some(Ok(ModelEvent::TextDelta(delta))) => {
                            return Some((
                                Ok(chunk(json!({"content": delta}), None)),
                                (replies, None, false),
                            ));
                        }
                        Some(Ok(_)) => continue,
                        Some(Err(e)) => {
                            let error = json!({"error": {"message": e.to_string(), "type": "upstream_error"}});
                            return Some((
                                Ok(format!("data: {error}\n\ndata: [DONE]\n\n")),
                                (replies, None, true),
                            ));
                        }
                        None => {
                            let end = chunk(json!({}), Some("stop")) + "data: [DONE]\n\n";
                            return Some((Ok(end), (replies, None, true)));
                        }
                    }
                }
            }
        },
    );
    Response::builder()
        .header(header::CONTENT_TYPE, "text/event-stream")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from_stream(events))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::model::ModelClient;
    use agent::Agent;
    use services::EventService;

    struct Hello;
    impl ModelClient for Hello {
        fn stream(&self, request: ModelRequest) -> Replies {
            let (tx, rx) = tokio::sync::mpsc::channel(8);
            let said = request.system.unwrap_or_default();
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("Hel".into()))).await;
                let _ = tx
                    .send(Ok(ModelEvent::TextDelta(format!("lo{said}"))))
                    .await;
            });
            rx
        }
    }

    async fn start() -> String {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(Hello), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let app = Router::new()
            .nest("/api", router())
            .merge(public_router())
            .with_state(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    async fn new_key(base: &str, scopes: Value, rate: u32) -> CreatedApiKey {
        reqwest::Client::new()
            .post(format!("{base}/api/settings/api-keys"))
            .json(&json!({"name": "Editor", "scopes": scopes, "rate_limit_per_minute": rate}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }

    async fn chat(base: &str, key: &str, stream: bool) -> reqwest::Response {
        reqwest::Client::new()
            .post(format!("{base}/v1/chat/completions"))
            .bearer_auth(key)
            .json(&json!({
                "model": "default/default",
                "stream": stream,
                "messages": [{"role": "system", "content": "!"}, {"role": "user", "content": "Hi"}]
            }))
            .send()
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_client_with_a_key_lists_models_and_chats() {
        let base = start().await;
        let created = new_key(&base, json!(["chat", "models"]), 60).await;
        assert!(created.key.starts_with("ing_"));
        assert_eq!(created.record.prefix, &created.key[..8]);
        assert_eq!(
            created.record.scopes,
            [ApiKeyScope::Chat, ApiKeyScope::Models]
        );

        let models: Value = reqwest::Client::new()
            .get(format!("{base}/v1/models"))
            .bearer_auth(&created.key)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(models["data"][0]["id"], "default/default");

        let whole: Value = chat(&base, &created.key, false).await.json().await.unwrap();
        assert_eq!(whole["object"], "chat.completion");
        assert_eq!(whole["choices"][0]["message"]["content"], "Hello!");

        let streamed = chat(&base, &created.key, true).await;
        assert_eq!(streamed.headers()["content-type"], "text/event-stream");
        let text = streamed.text().await.unwrap();
        assert!(text.contains(r#""content":"Hel""#), "{text}");
        assert!(text.contains(r#""finish_reason":"stop""#), "{text}");
        assert!(text.trim_end().ends_with("data: [DONE]"), "{text}");

        let listed: Vec<ApiKey> = reqwest::get(format!("{base}/api/settings/api-keys"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(listed[0].last_used_at.is_some());
    }

    #[tokio::test]
    async fn keys_are_refused_without_a_scope_past_their_limit_or_once_revoked() {
        let base = start().await;
        assert_eq!(chat(&base, "ing_nope", false).await.status(), 401);
        let models_only = new_key(&base, json!(["models"]), 60).await;
        let refused = chat(&base, &models_only.key, false).await;
        assert_eq!(refused.status(), 403);
        let body: Value = refused.json().await.unwrap();
        assert_eq!(body["error"]["code"], "insufficient_scope");

        let once = new_key(&base, json!(["chat"]), 1).await;
        assert_eq!(chat(&base, &once.key, false).await.status(), 200);
        assert_eq!(chat(&base, &once.key, false).await.status(), 429);

        let gone = reqwest::Client::new()
            .delete(format!(
                "{base}/api/settings/api-keys/{}",
                models_only.record.id
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(gone.status(), 204);
        let after = reqwest::Client::new()
            .get(format!("{base}/v1/models"))
            .bearer_auth(&models_only.key)
            .send()
            .await
            .unwrap();
        assert_eq!(after.status(), 401);

        let bad = reqwest::Client::new()
            .post(format!("{base}/api/settings/api-keys"))
            .json(&json!({"name": " ", "scopes": ["chat"], "rate_limit_per_minute": 5}))
            .send()
            .await
            .unwrap();
        assert_eq!(bad.status(), 400);
    }
}
