//! Ingenious as an MCP server (Issue #481, PRD 2.0 §7): other agents ask
//! its models, search its sessions and read or add work items through the
//! Model Context Protocol. `ingenious mcp --stdio` speaks newline-delimited
//! JSON-RPC on stdin and stdout; the running host also answers Streamable
//! HTTP at `POST /mcp` and the older SSE transport at `GET /mcp/sse` with
//! `POST /mcp/messages`. Both web transports need a local API key with the
//! `mcp` scope.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use agent::model::{ChatMessage, ContentBlock, ModelEvent, ModelRequest};
use agent::providers::ModelChoice;
use api_types::{ApiKeyScope, CreateSessionRequest, CreateWorkItemRequest, WorkItemState};
use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

use crate::state::AppState;

/// The protocol version this server speaks when a client names none it
/// knows.
// i18n: not translatable (protocol identifiers)
const PROTOCOL: &str = "2025-06-18";
// i18n: not translatable (protocol identifiers)
const KNOWN: [&str; 3] = ["2024-11-05", "2025-03-26", "2025-06-18"];
const SEARCH_LIMIT: usize = 5;
const MAX_SEARCH: usize = 20;
const LIST_LIMIT: usize = 50;
const MAX_LIST: usize = 200;

/// The web transports, at the host's root.
pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/mcp", post(http_call))
        .route("/mcp/sse", get(sse_open))
        .route("/mcp/messages", post(sse_message))
}

/// `ingenious mcp`: serve MCP over stdio.
#[derive(clap::Args, Debug, Clone)]
pub struct McpArgs {
    /// Speak MCP over stdin and stdout, for agents that start Ingenious
    /// themselves
    #[arg(long)]
    pub stdio: bool,
}

/// Runs `ingenious mcp`; the exit code.
pub async fn main(
    db_path: &str,
    builtin_skills_dir: Option<std::path::PathBuf>,
    args: &McpArgs,
) -> i32 {
    if !args.stdio {
        // i18n: not translatable (CLI output)
        eprintln!(
            "Pass --stdio to serve MCP on stdin and stdout. The running host serves it over HTTP at /mcp and SSE at /mcp/sse with a key that has the mcp scope."
        );
        return 2;
    }
    let state = match crate::build_state(db_path, builtin_skills_dir).await {
        Ok(state) => Arc::new(state),
        Err(e) => {
            eprintln!("error: {e:#}");
            return 1;
        }
    };
    match serve_stdio(state, tokio::io::stdin(), tokio::io::stdout()).await {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

/// Answers each line of `input` on `output` until `input` ends. Requests
/// run side by side, so a ping answers while a long `ask` runs.
pub async fn serve_stdio<R, W>(state: Arc<AppState>, input: R, mut output: W) -> std::io::Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(32);
    let writer = tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            output.write_all(line.as_bytes()).await?;
            output.write_all(b"\n").await?;
            output.flush().await?;
        }
        Ok::<_, std::io::Error>(())
    });
    let mut lines = tokio::io::BufReader::new(input).lines();
    let mut running = tokio::task::JoinSet::new();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let state = state.clone();
        let tx = tx.clone();
        running.spawn(async move {
            if let Some(answer) = handle_text(&state, &line).await {
                let _ = tx.send(answer.to_string()).await;
            }
        });
    }
    while running.join_next().await.is_some() {}
    drop(tx);
    writer.await.unwrap_or(Ok(()))
}

/// The answer to one JSON-RPC text: a message or a batch.
pub async fn handle_text(state: &Arc<AppState>, text: &str) -> Option<Value> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(batch)) if !batch.is_empty() => {
            let mut answers = Vec::new();
            for message in batch {
                if let Some(answer) = handle(state, message).await {
                    answers.push(answer);
                }
            }
            (!answers.is_empty()).then_some(Value::Array(answers))
        }
        Ok(Value::Array(_)) => Some(failure(Value::Null, -32600, "Empty batch.")),
        Ok(message) => handle(state, message).await,
        Err(_) => Some(failure(Value::Null, -32700, "The message isn't JSON.")),
    }
}

fn failure(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn success(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// The answer to one JSON-RPC message; none for a notification.
pub async fn handle(state: &Arc<AppState>, message: Value) -> Option<Value> {
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // A response from the client, or nonsense: a response needs no
        // answer; anything else with an id gets one.
        return message
            .get("id")
            .filter(|_| message.get("result").is_none() && message.get("error").is_none())
            .map(|id| failure(id.clone(), -32600, "A request needs a method."));
    };
    let id = message.get("id").cloned()?;
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    Some(match method {
        "initialize" => success(id, initialize(&params)),
        "ping" => success(id, json!({})),
        "tools/list" => success(id, json!({"tools": tools()})),
        "tools/call" => match call(state, &params).await {
            Ok(result) => success(id, result),
            Err((code, message)) => failure(id, code, &message),
        },
        _ => failure(id, -32601, "Unknown method."),
    })
}

fn initialize(params: &Value) -> Value {
    let asked = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .filter(|v| KNOWN.contains(v))
        .unwrap_or(PROTOCOL);
    json!({
        "protocolVersion": asked,
        "capabilities": {"tools": {"listChanged": false}},
        "serverInfo": {"name": "ingenious", "version": env!("CARGO_PKG_VERSION")},
        "instructions": "Ask Ingenious's models, search its earlier sessions, and list or add work items.",
    })
}

fn tools() -> Value {
    json!([
        {
            "name": "ask",
            "description": "Ask one of Ingenious's models a question and get its answer. Uses the default model unless `model` names one as provider/model.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "prompt": {"type": "string", "description": "The question or task."},
                    "model": {"type": "string", "description": "provider/model, or a bare model id."},
                    "system": {"type": "string", "description": "Instructions sent ahead of the prompt."}
                },
                "required": ["prompt"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        },
        {
            "name": "search",
            "description": "Search the messages of earlier Ingenious sessions. Returns each matching session with excerpts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Words to look for."},
                    "limit": {"type": "integer", "minimum": 1, "maximum": MAX_SEARCH}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "list_work_items",
            "description": "List work items, most recently changed first, optionally by state or by words in the title.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "state": {"type": "string", "enum": WorkItemState::ALL.map(|s| s.as_str())},
                    "text": {"type": "string", "description": "Words the title or description contains."},
                    "limit": {"type": "integer", "minimum": 1, "maximum": MAX_LIST}
                }
            },
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "create_work_item",
            "description": "Add a work item. It starts in the backlog unless `state` says otherwise.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": {"type": "string"},
                    "description": {"type": "string"},
                    "state": {"type": "string", "enum": WorkItemState::ALL.map(|s| s.as_str())}
                },
                "required": ["title"]
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false}
        }
    ])
}

/// A tool's text result.
fn text_result(text: impl Into<String>, is_error: bool) -> Value {
    json!({"content": [{"type": "text", "text": text.into()}], "isError": is_error})
}

fn string_arg<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    args.get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn limit_arg(args: &Value, default: usize, most: usize) -> usize {
    args.get("limit")
        .and_then(Value::as_u64)
        .map(|n| (n as usize).clamp(1, most))
        .unwrap_or(default)
}

type CallResult = Result<Value, (i64, String)>;

async fn call(state: &Arc<AppState>, params: &Value) -> CallResult {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((-32602, "Name the tool to call.".to_string()))?;
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    let missing = |field: &str| (-32602, format!("{name} needs {field}."));
    match name {
        "ask" => {
            let prompt = string_arg(&args, "prompt").ok_or_else(|| missing("prompt"))?;
            Ok(ask(
                state,
                prompt,
                string_arg(&args, "model"),
                string_arg(&args, "system"),
            )
            .await)
        }
        "search" => {
            let query = string_arg(&args, "query").ok_or_else(|| missing("query"))?;
            Ok(search(state, query, limit_arg(&args, SEARCH_LIMIT, MAX_SEARCH)).await)
        }
        "list_work_items" => list_work_items(state, &args).await,
        "create_work_item" => {
            let title = string_arg(&args, "title").ok_or_else(|| missing("title"))?;
            create_work_item(state, title, &args).await
        }
        _ => Err((-32602, format!("There is no tool named {name}."))),
    }
}

async fn ask(state: &AppState, prompt: &str, model: Option<&str>, system: Option<&str>) -> Value {
    crate::settings::refresh_ollama(state).await;
    let choice = match model {
        Some(model) => match crate::local_api::choose(state, model) {
            Some(choice) => choice,
            None => return text_result(format!("No configured provider serves {model}."), true),
        },
        None => match crate::projects::new_session_choices(state, &CreateSessionRequest::default())
            .await
        {
            Ok((model, _)) => ModelChoice::from(&model),
            Err(e) => return text_result(e.message(), true),
        },
    };
    let client = match state.agent.providers().resolve(&choice) {
        Ok(client) => client,
        Err(e) => return text_result(e.to_string(), true),
    };
    let mut replies = client.stream(ModelRequest {
        messages: vec![ChatMessage::user_text(prompt.to_string())],
        tools: Vec::new(),
        system: system.map(str::to_string),
        effort: None,
        max_tokens: None,
    });
    let mut text = String::new();
    while let Some(reply) = replies.recv().await {
        match reply {
            Ok(ModelEvent::TextDelta(delta)) => text.push_str(&delta),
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
            Err(e) => return text_result(e.to_string(), true),
        }
    }
    text_result(text, false)
}

async fn search(state: &AppState, query: &str, limit: usize) -> Value {
    let Some(log) = state.events.log().cloned() else {
        return text_result("Session search isn't available on this host.", true);
    };
    let recall = services::session_search::Recall::new(state.db.clone(), log);
    match recall.text(query, limit, "").await {
        Ok(text) => text_result(text, false),
        Err(e) => text_result(e, true),
    }
}

fn parse_state(args: &Value) -> Result<Option<WorkItemState>, (i64, String)> {
    match string_arg(args, "state") {
        None => Ok(None),
        Some(text) => WorkItemState::parse(text)
            .map(Some)
            .ok_or((-32602, format!("{text} isn't a work item state."))),
    }
}

/// A work item as the tools show it: the fields an agent needs.
fn brief(item: &api_types::WorkItem) -> Value {
    json!({
        "id": item.id,
        "number": item.number,
        "title": item.title,
        "state": item.state.as_str(),
        "priority": item.priority,
        "labels": item.labels,
        "due_date": item.due_date,
        "description": item.description,
    })
}

async fn list_work_items(state: &AppState, args: &Value) -> CallResult {
    let wanted = parse_state(args)?;
    let text = string_arg(args, "text").map(str::to_lowercase);
    let limit = limit_arg(args, LIST_LIMIT, MAX_LIST);
    let items = match services::work_items::list(&state.db).await {
        Ok(items) => items,
        Err(e) => return Ok(text_result(e.to_string(), true)),
    };
    let found: Vec<Value> = items
        .iter()
        .filter(|i| wanted.is_none_or(|w| i.state == w))
        .filter(|i| {
            text.as_deref().is_none_or(|t| {
                i.title.to_lowercase().contains(t) || i.description.to_lowercase().contains(t)
            })
        })
        .take(limit)
        .map(brief)
        .collect();
    Ok(text_result(
        serde_json::to_string_pretty(&found).unwrap_or_default(),
        false,
    ))
}

async fn create_work_item(state: &Arc<AppState>, title: &str, args: &Value) -> CallResult {
    let request = CreateWorkItemRequest {
        title: title.to_string(),
        description: string_arg(args, "description").map(str::to_string),
        state: parse_state(args)?,
        ..Default::default()
    };
    // Made as the Work page makes items, so its rules for new items run.
    match crate::work_items::create(State(state.clone()), Json(request)).await {
        Ok(Json(item)) => Ok(text_result(
            serde_json::to_string_pretty(&brief(&item)).unwrap_or_default(),
            false,
        )),
        Err(e) => Ok(text_result(e.message(), true)),
    }
}

/// Streamable HTTP: one JSON-RPC message or batch in, its answer out.
async fn http_call(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: String,
) -> Response {
    if let Err(refused) = crate::local_api::authorize(&state, &headers, ApiKeyScope::Mcp).await {
        return refused;
    }
    match handle_text(&state, &body).await {
        Some(answer) => Json(answer).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

/// The open SSE streams, by session id.
static STREAMS: Mutex<Option<HashMap<String, tokio::sync::mpsc::Sender<Value>>>> = Mutex::new(None);

fn streams<T>(f: impl FnOnce(&mut HashMap<String, tokio::sync::mpsc::Sender<Value>>) -> T) -> T {
    let mut guard = STREAMS.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(HashMap::new))
}

/// Forgets a stream once its client goes.
struct Forget(String);

impl Drop for Forget {
    fn drop(&mut self) {
        streams(|s| s.remove(&self.0));
    }
}

fn new_session_id() -> String {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    let _ = ring::rand::SystemRandom::new().fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The older SSE transport: the first event names where to post messages;
/// each answer then arrives on this stream.
async fn sse_open(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(refused) = crate::local_api::authorize(&state, &headers, ApiKeyScope::Mcp).await {
        return refused;
    }
    let id = new_session_id();
    let (tx, rx) = tokio::sync::mpsc::channel::<Value>(32);
    streams(|s| s.insert(id.clone(), tx));
    let endpoint = format!("/mcp/messages?session_id={id}");
    let first = Event::default().event("endpoint").data(endpoint);
    let events = futures_util::stream::unfold(
        (rx, Some(first), Forget(id)),
        |(mut rx, pending, forget)| async move {
            if let Some(event) = pending {
                return Some((Ok::<_, Infallible>(event), (rx, None, forget)));
            }
            let answer = rx.recv().await?;
            let event = Event::default().event("message").data(answer.to_string());
            Some((Ok(event), (rx, None, forget)))
        },
    );
    Sse::new(events)
        .keep_alive(KeepAlive::default())
        .into_response()
}

#[derive(Deserialize)]
struct SessionQuery {
    session_id: String,
}

/// A message for an open SSE stream; its answer goes down that stream.
async fn sse_message(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<SessionQuery>,
    body: String,
) -> Response {
    if let Err(refused) = crate::local_api::authorize(&state, &headers, ApiKeyScope::Mcp).await {
        return refused;
    }
    let Some(stream) = streams(|s| s.get(&query.session_id).cloned()) else {
        return (StatusCode::NOT_FOUND, "No such MCP session.").into_response();
    };
    tokio::spawn(async move {
        if let Some(answer) = handle_text(&state, &body).await {
            let _ = stream.send(answer).await;
        }
    });
    StatusCode::ACCEPTED.into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::model::ModelClient;
    use agent::Agent;
    use services::EventService;

    struct Hello;
    impl ModelClient for Hello {
        fn stream(
            &self,
            request: ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<ModelEvent, agent::model::ModelError>> {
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

    async fn state() -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(Hello), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        })
    }

    async fn start() -> String {
        let app = Router::new()
            .nest("/api", crate::local_api::router())
            .merge(router())
            .with_state(state().await);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    async fn new_key(base: &str, scopes: Value) -> String {
        let made: Value = reqwest::Client::new()
            .post(format!("{base}/api/settings/api-keys"))
            .json(&json!({"name": "Agent", "scopes": scopes, "rate_limit_per_minute": 1000}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        made["key"].as_str().unwrap().to_string()
    }

    fn rpc(id: i64, method: &str, params: Value) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
    }

    fn tool_text(answer: &Value) -> &str {
        answer["result"]["content"][0]["text"].as_str().unwrap()
    }

    #[tokio::test]
    async fn it_introduces_itself_and_lists_its_tools() {
        let state = state().await;
        let hello = handle(
            &state,
            rpc(
                1,
                "initialize",
                json!({"protocolVersion": "2025-03-26", "capabilities": {}}),
            ),
        )
        .await
        .unwrap();
        assert_eq!(hello["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(hello["result"]["serverInfo"]["name"], "ingenious");
        assert!(hello["result"]["capabilities"]["tools"].is_object());
        let newer = handle(
            &state,
            rpc(2, "initialize", json!({"protocolVersion": "2099-01-01"})),
        )
        .await
        .unwrap();
        assert_eq!(newer["result"]["protocolVersion"], PROTOCOL);

        let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert!(handle(&state, note).await.is_none());

        let listed = handle(&state, rpc(3, "tools/list", json!({})))
            .await
            .unwrap();
        let names: Vec<&str> = listed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            ["ask", "search", "list_work_items", "create_work_item"]
        );

        let unknown = handle(&state, rpc(4, "resources/list", json!({})))
            .await
            .unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
        let broken = handle_text(&state, "{nope").await.unwrap();
        assert_eq!(broken["error"]["code"], -32700);
    }

    #[tokio::test]
    async fn tools_ask_search_and_keep_work_items() {
        let state = state().await;
        let call = |id, name: &str, arguments: Value| {
            rpc(
                id,
                "tools/call",
                json!({"name": name, "arguments": arguments}),
            )
        };
        let asked = handle(
            &state,
            call(1, "ask", json!({"prompt": "hi", "system": "!"})),
        )
        .await
        .unwrap();
        assert_eq!(asked["result"]["isError"], false, "{asked}");
        assert_eq!(tool_text(&asked), "Hello!");
        let unknown_model = handle(
            &state,
            call(2, "ask", json!({"prompt": "hi", "model": "x/none"})),
        )
        .await
        .unwrap();
        assert_eq!(unknown_model["result"]["isError"], true);

        let made = handle(
            &state,
            call(
                3,
                "create_work_item",
                json!({"title": "Fix the login page", "state": "todo"}),
            ),
        )
        .await
        .unwrap();
        let item: Value = serde_json::from_str(tool_text(&made)).unwrap();
        assert_eq!(item["title"], "Fix the login page");
        assert_eq!(item["state"], "todo");
        handle(
            &state,
            call(4, "create_work_item", json!({"title": "Write docs"})),
        )
        .await
        .unwrap();

        let found = handle(&state, call(5, "list_work_items", json!({"text": "login"})))
            .await
            .unwrap();
        let found: Vec<Value> = serde_json::from_str(tool_text(&found)).unwrap();
        assert_eq!(found.len(), 1);
        let backlog = handle(
            &state,
            call(6, "list_work_items", json!({"state": "backlog"})),
        )
        .await
        .unwrap();
        let backlog: Vec<Value> = serde_json::from_str(tool_text(&backlog)).unwrap();
        assert_eq!(backlog[0]["title"], "Write docs");

        let bad_state = handle(&state, call(7, "list_work_items", json!({"state": "soon"})))
            .await
            .unwrap();
        assert_eq!(bad_state["error"]["code"], -32602);
        let no_title = handle(&state, call(8, "create_work_item", json!({})))
            .await
            .unwrap();
        assert_eq!(no_title["error"]["code"], -32602);

        let searched = handle(&state, call(9, "search", json!({"query": "login"})))
            .await
            .unwrap();
        assert!(
            searched["result"]["content"][0]["text"].is_string(),
            "{searched}"
        );
    }

    #[tokio::test]
    async fn http_needs_a_key_with_the_mcp_scope() {
        let base = start().await;
        let client = reqwest::Client::new();
        let body = rpc(1, "initialize", json!({}));
        let anonymous = client
            .post(format!("{base}/mcp"))
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), 401);
        let chat_only = new_key(&base, json!(["chat"])).await;
        let refused = client
            .post(format!("{base}/mcp"))
            .bearer_auth(&chat_only)
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(refused.status(), 403);

        let key = new_key(&base, json!(["mcp"])).await;
        let answer: Value = client
            .post(format!("{base}/mcp"))
            .bearer_auth(&key)
            .json(&body)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(answer["result"]["serverInfo"]["name"], "ingenious");
        let note = client
            .post(format!("{base}/mcp"))
            .bearer_auth(&key)
            .json(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .send()
            .await
            .unwrap();
        assert_eq!(note.status(), 202);
    }

    #[tokio::test]
    async fn sse_sends_the_endpoint_then_each_answer() {
        let base = start().await;
        let client = reqwest::Client::new();
        let anonymous = client.get(format!("{base}/mcp/sse")).send().await.unwrap();
        assert_eq!(anonymous.status(), 401);
        let key = new_key(&base, json!(["mcp"])).await;
        let opened = client
            .get(format!("{base}/mcp/sse"))
            .bearer_auth(&key)
            .send()
            .await
            .unwrap();
        assert_eq!(opened.status(), 200);
        let mut opened = opened;
        let mut seen = String::new();
        let next_event = |seen: &mut String| {
            let end = seen.find("\n\n")?;
            let event: String = seen.drain(..end + 2).collect();
            Some(event)
        };
        let mut read = async || loop {
            if let Some(event) = next_event(&mut seen) {
                if !event.starts_with(':') {
                    return event;
                }
                continue;
            }
            let chunk = opened.chunk().await.unwrap().unwrap();
            seen.push_str(&String::from_utf8_lossy(&chunk));
        };
        let first = read().await;
        assert!(first.contains("event: endpoint"), "{first}");
        let path = first
            .lines()
            .find_map(|l| l.strip_prefix("data: "))
            .unwrap()
            .trim()
            .to_string();
        assert!(path.starts_with("/mcp/messages?session_id="), "{path}");

        let posted = client
            .post(format!("{base}{path}"))
            .bearer_auth(&key)
            .json(&rpc(7, "ping", json!({})))
            .send()
            .await
            .unwrap();
        assert_eq!(posted.status(), 202);
        let answer = read().await;
        assert!(answer.contains("event: message"), "{answer}");
        assert!(answer.contains("\"id\":7"), "{answer}");

        let lost = client
            .post(format!("{base}/mcp/messages?session_id=nope"))
            .bearer_auth(&key)
            .json(&rpc(8, "ping", json!({})))
            .send()
            .await
            .unwrap();
        assert_eq!(lost.status(), 404);
    }

    #[tokio::test]
    async fn stdio_answers_each_line() {
        let state = state().await;
        let input = [
            rpc(1, "initialize", json!({})).to_string(),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
            String::new(),
            rpc(2, "tools/list", json!({})).to_string(),
        ]
        .join("\n")
            + "\n";
        let (out_write, mut out_read) = tokio::io::duplex(1 << 16);
        serve_stdio(state, input.as_bytes(), out_write)
            .await
            .unwrap();
        let mut written = String::new();
        tokio::io::AsyncReadExt::read_to_string(&mut out_read, &mut written)
            .await
            .unwrap();
        let mut ids: Vec<i64> = written
            .lines()
            .map(|l| {
                serde_json::from_str::<Value>(l).unwrap()["id"]
                    .as_i64()
                    .unwrap()
            })
            .collect();
        ids.sort();
        assert_eq!(ids, [1, 2], "{written}");
    }
}
