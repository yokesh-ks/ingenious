//! Toolsets (PRD 2.0 §9, #526): the agent's tools grouped into named
//! toolsets that a bot or a session turns on, and the RPC tool bridge,
//! where a program on this machine registers tools of its own over
//! JSON-RPC.

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use agent::{extensions::rpc, toolsets};
use api_types::{Toolset, ToolsetChoice};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::{projects::ApiFailure, state::AppState};

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/toolsets", get(list))
        .route(
            "/sessions/{id}/toolsets",
            get(session_choice).put(save_session_choice),
        )
        .route("/bots/{id}/toolsets", get(bot_choice).put(save_bot_choice))
        .route("/tool-bridge", get(bridge))
        .route("/browser-bridge", get(browser_bridge))
}

/// Where the browser extension offers its tab to the agent (#583).
pub const BROWSER_BRIDGE_PATH: &str = "/api/browser-bridge";
/// The name the browser extension's bridge registers under.
pub const BROWSER_BRIDGE: &str = "browser";

fn internal(err: impl std::fmt::Display) -> ApiFailure {
    ApiFailure::internal(err.to_string())
}

/// What a toolset id names: its kind and a name to show.
fn described(id: &str) -> (String, String, String) {
    if let Some((_, description)) = toolsets::BUILT_IN.iter().find(|(known, _)| *known == id) {
        let mut name = id.to_string();
        name[..1].make_ascii_uppercase();
        return ("built_in".into(), name, (*description).into());
    }
    match id.split_once(':') {
        Some(("mcp", server)) => (
            "mcp".into(),
            server.into(),
            format!("Tools from the {server} MCP server"),
        ),
        Some(("plugin", plugin)) => (
            "plugin".into(),
            plugin.into(),
            format!("Tools from the {plugin} plugin"),
        ),
        Some(("rpc", bridge)) => (
            "rpc".into(),
            bridge.into(),
            format!("Tools that {bridge} registered over the tool bridge"),
        ),
        _ => ("built_in".into(), id.into(), String::new()),
    }
}

/// `GET /api/toolsets`: every toolset the agent can offer now, the
/// built-in ones first in their usual order, with the names of their tools.
async fn list(State(state): State<Arc<AppState>>) -> Json<Vec<Toolset>> {
    let (specs, extensions) = state.agent.every_tool();
    let mut grouped: BTreeMap<String, Vec<String>> = toolsets::BUILT_IN
        .iter()
        .map(|(id, _)| ((*id).to_string(), Vec::new()))
        .collect();
    for spec in &specs {
        grouped
            .entry(toolsets::toolset_of(spec.name, &extensions))
            .or_default()
            .push(spec.name.to_string());
    }
    let order = |id: &str| {
        toolsets::BUILT_IN
            .iter()
            .position(|(known, _)| *known == id)
            .unwrap_or(usize::MAX)
    };
    let mut out: Vec<Toolset> = grouped
        .into_iter()
        .map(|(id, mut tools)| {
            tools.sort();
            let (kind, name, description) = described(&id);
            Toolset {
                optional: id != toolsets::CORE,
                id,
                name,
                description,
                kind,
                tools,
            }
        })
        .collect();
    out.sort_by(|a, b| order(&a.id).cmp(&order(&b.id)).then(a.id.cmp(&b.id)));
    Json(out)
}

/// The ids checked and tidied: each a built-in toolset, or an MCP server's,
/// a plugin's or a tool bridge's, which may be offline just now.
pub(crate) fn checked(choice: ToolsetChoice) -> Result<Option<Vec<String>>, ApiFailure> {
    let Some(ids) = choice.toolsets else {
        return Ok(None);
    };
    let ids = toolsets::tidy(&ids);
    for id in &ids {
        let known = toolsets::BUILT_IN.iter().any(|(b, _)| b == id)
            || matches!(
                id.split_once(':'),
                Some(("mcp" | "plugin" | "rpc", rest)) if !rest.is_empty() && !rest.contains('\n')
            );
        if !known {
            return Err(ApiFailure::new(
                StatusCode::BAD_REQUEST,
                format!("{id:?} is not a toolset"),
            )
            .code("toolset_unknown")
            .param("toolset", id.clone()));
        }
    }
    Ok(Some(ids))
}

/// The toolsets a session runs with: its bot's for a bot's chat, otherwise
/// its own.
async fn effective(state: &AppState, session_id: &str) -> Result<Option<Vec<String>>, ApiFailure> {
    match crate::bot_chat::bot_of_chat(state, session_id).await {
        Some(bot) => db::toolsets::bot_toolsets(&state.db, &bot.id)
            .await
            .map_err(internal),
        None => db::toolsets::session_toolsets(&state.db, session_id)
            .await
            .map_err(internal),
    }
}

/// Gives an opened session the toolsets it was saved with.
pub(crate) async fn restore(state: &AppState, session_id: &str) {
    match effective(state, session_id).await {
        Ok(Some(on)) => {
            state.agent.set_toolsets(session_id, Some(on));
        }
        Ok(None) => {}
        Err(err) => tracing::warn!(err = %err.message(), %session_id, "cannot read the toolsets"),
    }
}

async fn session_exists(state: &AppState, id: &str) -> Result<(), ApiFailure> {
    services::projects::get_session(&state.db, id)
        .await
        .map(|_| ())
        .map_err(ApiFailure::from)
}

/// `GET /api/sessions/{id}/toolsets`: the toolsets the session has on.
async fn session_choice(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<ToolsetChoice> {
    session_exists(&state, &id).await?;
    Ok(Json(ToolsetChoice {
        toolsets: effective(&state, &id).await?,
    }))
}

/// `PUT /api/sessions/{id}/toolsets`: turns toolsets on and off for the
/// session from its next request. For a bot's chat this is the bot's
/// choice.
async fn save_session_choice(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<ToolsetChoice>,
) -> ApiResult<ToolsetChoice> {
    session_exists(&state, &id).await?;
    let on = checked(body)?;
    match crate::bot_chat::bot_of_chat(&state, &id).await {
        Some(bot) => db::toolsets::set_bot_toolsets(&state.db, &bot.id, on.as_deref()).await,
        None => db::toolsets::set_session_toolsets(&state.db, &id, on.as_deref()).await,
    }
    .map_err(internal)?;
    crate::routes::ensure_open(&state, &id).await;
    state.agent.set_toolsets(&id, on.clone());
    Ok(Json(ToolsetChoice { toolsets: on }))
}

/// `GET /api/bots/{id}/toolsets`: the toolsets the bot has on.
async fn bot_choice(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<ToolsetChoice> {
    let bot = crate::bots::found(&state, &id).await?;
    Ok(Json(ToolsetChoice {
        toolsets: db::toolsets::bot_toolsets(&state.db, &bot.id)
            .await
            .map_err(internal)?,
    }))
}

/// `PUT /api/bots/{id}/toolsets`: turns toolsets on and off for the bot,
/// in its chat too when that is open.
async fn save_bot_choice(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<ToolsetChoice>,
) -> ApiResult<ToolsetChoice> {
    let bot = crate::bots::found(&state, &id).await?;
    let on = checked(body)?;
    db::toolsets::set_bot_toolsets(&state.db, &bot.id, on.as_deref())
        .await
        .map_err(internal)?;
    if let Some(session_id) = &bot.session_id {
        state.agent.set_toolsets(session_id, on.clone());
    }
    Ok(Json(ToolsetChoice { toolsets: on }))
}

/// The largest message a tool bridge may send.
const MAX_BRIDGE_MESSAGE_BYTES: usize = 4 * 1024 * 1024;

/// `GET /api/tool-bridge`: a WebSocket where a program on this machine
/// registers tools with `register` and answers the agent's `call`s, in
/// JSON-RPC 2.0. Its tools last as long as the connection.
async fn bridge(upgrade: WebSocketUpgrade, State(state): State<Arc<AppState>>) -> Response {
    upgrade
        .max_message_size(MAX_BRIDGE_MESSAGE_BYTES)
        .on_upgrade(move |socket| serve_bridge(socket, state, None))
}

/// `GET /api/browser-bridge`: the tool bridge for the browser extension
/// (#583), which registers its tab's tools as `browser`. It needs a paired
/// device's token that may chat, even from this machine, and every action
/// the agent takes there is recorded with the device in the Remote Control
/// audit log.
async fn browser_bridge(
    upgrade: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let device = match crate::pairing::token_of(&headers, &uri) {
        Some(token) => crate::pairing::chat_device(&state, &token).await,
        None => None,
    };
    let Some(device) = device else {
        return ApiFailure::new(
            StatusCode::UNAUTHORIZED,
            "the browser bridge needs a paired device's token that may chat",
        )
        .code("token_required")
        .into_response();
    };
    upgrade
        .max_message_size(MAX_BRIDGE_MESSAGE_BYTES)
        .on_upgrade(move |socket| serve_bridge(socket, state, Some(device)))
}

/// What an action the agent took in the browser is recorded as: the tool
/// and the address it went to, if any.
fn action_of(call: &Value) -> Option<(u64, String)> {
    let id = call["id"].as_u64()?;
    let tool = call["params"]["tool"].as_str()?;
    let path = match call["params"]["arguments"]["url"].as_str() {
        Some(url) => format!("browser/{tool} {url}"),
        None => format!("browser/{tool}"),
    };
    Some((id, path))
}

/// The status an answer is recorded with: 200 when the action was done.
fn status_of(answer: &Value) -> u16 {
    if answer.get("error").is_some() || answer["result"]["is_error"].as_bool() == Some(true) {
        500
    } else {
        200
    }
}

fn rpc_result(id: &Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

fn rpc_error(id: &Value, code: i64, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}

/// What the program sent, answered: a reply to send back, if any.
fn take(
    state: &AppState,
    outgoing: &mpsc::UnboundedSender<String>,
    current: &mut Option<Arc<rpc::RpcBridge>>,
    only: Option<&str>,
    text: &str,
) -> Option<String> {
    let Ok(message) = serde_json::from_str::<Value>(text) else {
        return Some(rpc_error(&Value::Null, -32700, "the message is not JSON"));
    };
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // An answer to one of the agent's calls.
        if let Some(bridge) = current {
            bridge.answer(&message);
        }
        return None;
    };
    match method {
        "register" => match rpc::parse_register(&message["params"]) {
            // Connected apps register their own bridges (#534).
            Ok((name, _)) if name.starts_with(toolsets::APP_BRIDGE) => Some(rpc_error(
                &id,
                -32602,
                &format!(
                    "bridge names starting with {:?} are kept for connected apps",
                    toolsets::APP_BRIDGE
                ),
            )),
            Ok((name, _)) if only.is_some_and(|only| only != name) => Some(rpc_error(
                &id,
                -32602,
                &format!("this bridge registers as {:?}", only.unwrap_or_default()),
            )),
            Ok((name, defs)) => {
                let bridge = match current.take() {
                    Some(same) if same.name() == name => same,
                    other => {
                        if let Some(old) = other {
                            state.agent.extensions().remove_rpc(&old);
                        }
                        Arc::new(rpc::RpcBridge::new(&name, outgoing.clone()))
                    }
                };
                let names = state.agent.extensions().register_rpc(bridge.clone(), defs);
                tracing::info!(bridge = %name, tools = names.len(), "tool bridge registered");
                *current = Some(bridge);
                Some(rpc_result(
                    &id,
                    json!({ "toolset": toolsets::rpc(&name), "tools": names }),
                ))
            }
            Err(reason) => Some(rpc_error(&id, -32602, &reason)),
        },
        other => Some(rpc_error(
            &id,
            -32601,
            &format!("the tool bridge has no method {other:?}"),
        )),
    }
}

async fn serve_bridge(
    mut socket: WebSocket,
    state: Arc<AppState>,
    device: Option<db::devices::DeviceRow>,
) {
    let (outgoing, mut to_send) = mpsc::unbounded_channel::<String>();
    let mut current: Option<Arc<rpc::RpcBridge>> = None;
    let only = device.as_ref().map(|_| BROWSER_BRIDGE);
    // The browser's actions still waiting for an answer, to record.
    let mut acting: HashMap<u64, String> = HashMap::new();
    loop {
        tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    if let Some(device) = &device {
                        if let Ok(answer) = serde_json::from_str::<Value>(&text) {
                            let done = answer.get("method").is_none()
                                .then(|| answer["id"].as_u64())
                                .flatten()
                                .and_then(|id| acting.remove(&id));
                            if let Some(path) = done {
                                let method = axum::http::Method::from_bytes(b"ACT").unwrap();
                                crate::remote_control::audit(&state, device, &method, &path, status_of(&answer)).await;
                            }
                        }
                    }
                    if let Some(reply) = take(&state, &outgoing, &mut current, only, &text) {
                        if socket.send(Message::Text(reply.into())).await.is_err() {
                            break;
                        }
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            Some(call) = to_send.recv() => {
                if device.is_some() {
                    if let Some((id, path)) = serde_json::from_str(&call).ok().as_ref().and_then(action_of) {
                        acting.insert(id, path);
                    }
                }
                if socket.send(Message::Text(call.into())).await.is_err() {
                    break;
                }
            }
        }
    }
    if let Some(bridge) = current {
        state.agent.extensions().remove_rpc(&bridge);
        bridge.close();
        tracing::info!(bridge = %bridge.name(), "tool bridge disconnected");
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::Mutex, time::Duration};

    use agent::{
        extensions::ToolSource,
        model::{ModelClient, ModelError, ModelEvent, ModelRequest},
        Agent,
    };
    use futures_util::{SinkExt, StreamExt};
    use reqwest::Method;
    use services::{log::SessionLog, EventService};
    use tokio_tungstenite::tungstenite::Message as WsMessage;

    use super::*;

    /// Records the tools each request offers and replies "ok".
    #[derive(Default)]
    struct ToolsModel(Mutex<Vec<Vec<String>>>);

    impl ToolsModel {
        fn last(&self) -> Vec<String> {
            self.0.lock().unwrap().last().cloned().unwrap()
        }
    }

    impl ModelClient for ToolsModel {
        fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            self.0
                .lock()
                .unwrap()
                .push(request.tools.iter().map(|t| t.name.to_string()).collect());
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("ok".into()))).await;
            });
            rx
        }
    }

    async fn start(model: Arc<ToolsModel>) -> (String, Arc<AppState>) {
        crate::test_support::chat_data_dir();
        let logs = std::env::temp_dir().join(format!("ig-toolsets-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&logs);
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
            .nest(
                "/api",
                crate::projects::router()
                    .merge(crate::bots::router())
                    .merge(crate::bot_chat::router())
                    .merge(router()),
            )
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("{addr}"), state)
    }

    async fn send(method: Method, url: &str, body: Value) -> (reqwest::StatusCode, Value) {
        let res = reqwest::Client::new()
            .request(method, url)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = res.status();
        (status, res.json().await.unwrap_or(Value::Null))
    }

    async fn say(state: &AppState, model: &ToolsModel, id: &str, count: usize) {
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
    async fn the_built_in_toolsets_are_listed_with_core_always_on() {
        let (addr, _) = start(Arc::default()).await;
        let (status, listed) = send(
            Method::GET,
            &format!("http://{addr}/api/toolsets"),
            Value::Null,
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK);
        let ids: Vec<&str> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap())
            .collect();
        assert_eq!(&ids[..3], &["core", "files", "shell"]);
        assert_eq!(listed[0]["optional"], false);
        assert_eq!(listed[1]["optional"], true);
        assert_eq!(listed[1]["name"], "Files");
        assert!(listed[1]["tools"]
            .as_array()
            .unwrap()
            .contains(&json!("read")));
        assert!(listed[2]["tools"]
            .as_array()
            .unwrap()
            .contains(&json!("bash")));
    }

    #[tokio::test]
    async fn a_chat_offers_only_the_toolsets_it_turned_on() {
        let model = Arc::new(ToolsModel::default());
        let (addr, state) = start(model.clone()).await;
        let api = format!("http://{addr}/api");
        let (_, chat) = send(Method::POST, &format!("{api}/chats"), json!({})).await;
        let id = chat["id"].as_str().expect("a chat").to_string();

        say(&state, &model, &id, 1).await;
        assert!(model.last().contains(&"bash".to_string()));

        let (status, saved) = send(
            Method::PUT,
            &format!("{api}/sessions/{id}/toolsets"),
            json!({ "toolsets": ["files", "files", "core"] }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK, "{saved}");
        assert_eq!(saved["toolsets"], json!(["files"]));
        say(&state, &model, &id, 2).await;
        let offered = model.last();
        assert!(offered.contains(&"read".to_string()), "{offered:?}");
        assert!(!offered.contains(&"bash".to_string()), "{offered:?}");

        // The choice is kept and comes back when the chat opens again.
        state.agent.close_session(&id);
        let (_, shown) = send(
            Method::GET,
            &format!("{api}/sessions/{id}/toolsets"),
            Value::Null,
        )
        .await;
        assert_eq!(shown["toolsets"], json!(["files"]));
        say(&state, &model, &id, 3).await;
        assert!(!model.last().contains(&"bash".to_string()));

        let (status, _) = send(
            Method::PUT,
            &format!("{api}/sessions/{id}/toolsets"),
            json!({ "toolsets": ["everything"] }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::BAD_REQUEST);
        let (status, _) = send(
            Method::PUT,
            &format!("{api}/sessions/{id}/toolsets"),
            json!({ "toolsets": null }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK);
        say(&state, &model, &id, 4).await;
        assert!(model.last().contains(&"bash".to_string()));
    }

    #[tokio::test]
    async fn a_bot_keeps_its_toolsets_in_its_chat() {
        let model = Arc::new(ToolsModel::default());
        let (addr, state) = start(model.clone()).await;
        let api = format!("http://{addr}/api");
        let folder = std::env::temp_dir().join(format!("ig-toolsets-bot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (_, bot) = send(
            Method::POST,
            &format!("{api}/bots"),
            json!({ "name": "Ada", "folder": folder }),
        )
        .await;
        let bot_id = bot["id"].as_str().expect("a bot").to_string();
        let (status, _) = send(
            Method::PUT,
            &format!("{api}/bots/{bot_id}/toolsets"),
            json!({ "toolsets": ["web"] }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK);

        let (_, chat) = send(
            Method::POST,
            &format!("{api}/bots/{bot_id}/chat"),
            json!({}),
        )
        .await;
        let id = chat["id"].as_str().expect("a chat").to_string();
        say(&state, &model, &id, 1).await;
        let offered = model.last();
        assert!(offered.contains(&"web_fetch".to_string()), "{offered:?}");
        assert!(!offered.contains(&"read".to_string()), "{offered:?}");

        // Turning toolsets on in the bot's chat is the bot's choice.
        send(
            Method::PUT,
            &format!("{api}/sessions/{id}/toolsets"),
            json!({ "toolsets": ["files"] }),
        )
        .await;
        let (_, shown) = send(
            Method::GET,
            &format!("{api}/bots/{bot_id}/toolsets"),
            Value::Null,
        )
        .await;
        assert_eq!(shown["toolsets"], json!(["files"]));
        say(&state, &model, &id, 2).await;
        assert!(model.last().contains(&"read".to_string()));
        let _ = std::fs::remove_dir_all(&folder);
    }

    type Socket = tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >;

    async fn next(ws: &mut Socket) -> Value {
        loop {
            if let WsMessage::Text(text) = ws.next().await.unwrap().unwrap() {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    #[tokio::test]
    async fn a_program_registers_tools_over_the_bridge_and_answers_calls() {
        let (addr, state) = start(Arc::default()).await;
        let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/api/tool-bridge"))
            .await
            .unwrap();
        ws.send(WsMessage::Text(
            json!({ "jsonrpc": "2.0", "id": 1, "method": "register", "params": { "name": "Bad Name", "tools": [] } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        let refused = next(&mut ws).await;
        assert_eq!(refused["error"]["code"], -32602, "{refused}");

        ws.send(WsMessage::Text(
            json!({
                "jsonrpc": "2.0", "id": 2, "method": "register",
                "params": { "name": "notes", "tools": [{
                    "name": "add_note",
                    "description": "Add a note",
                    "input_schema": { "type": "object", "properties": { "text": { "type": "string" } } }
                }] }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
        let registered = next(&mut ws).await;
        assert_eq!(registered["result"]["toolset"], "rpc:notes", "{registered}");
        let name = registered["result"]["tools"][0]
            .as_str()
            .unwrap()
            .to_string();

        // The bridge's tools join the registry as a toolset of their own.
        let (_, listed) = send(
            Method::GET,
            &format!("http://{addr}/api/toolsets"),
            Value::Null,
        )
        .await;
        let notes = listed
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == "rpc:notes")
            .expect("the bridge's toolset");
        assert_eq!(notes["kind"], "rpc");
        assert_eq!(notes["tools"], json!([name.clone()]));

        // A call reaches the program, and its answer comes back.
        let tools = state.agent.extensions().tools();
        let ToolSource::Rpc { bridge, tool } = &tools.get(&name).unwrap().source else {
            panic!("not a bridge tool");
        };
        let (_keep, cancelled) = tokio::sync::watch::channel(false);
        let call = tokio::spawn({
            let bridge = bridge.clone();
            let tool = tool.clone();
            async move {
                bridge
                    .call_tool(&tool, json!({ "text": "milk" }), cancelled)
                    .await
            }
        });
        let asked = next(&mut ws).await;
        assert_eq!(asked["method"], "call");
        assert_eq!(asked["params"]["tool"], "add_note");
        assert_eq!(asked["params"]["arguments"]["text"], "milk");
        ws.send(WsMessage::Text(
            json!({ "jsonrpc": "2.0", "id": asked["id"], "result": { "output": "saved" } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        let outcome = call.await.unwrap();
        assert_eq!(outcome.output, "saved");
        assert!(!outcome.is_error);

        // The tools go when the program does.
        ws.close(None).await.unwrap();
        for _ in 0..200 {
            if state.agent.extensions().tools().get(&name).is_none() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the bridge's tools stayed after it disconnected");
    }

    #[tokio::test]
    async fn the_browser_bridge_needs_a_chat_device_and_records_each_action() {
        let (addr, state) = start(Arc::default()).await;
        let url = format!("ws://{addr}/api/browser-bridge");
        assert!(
            tokio_tungstenite::connect_async(url.clone()).await.is_err(),
            "the browser bridge opened without a token"
        );

        let token = "browser-token";
        let hash = crate::pairing::token_hash(token);
        db::devices::add_device(&state.db, "d1", "Chrome", "extension", &hash, 1)
            .await
            .unwrap();
        assert!(
            tokio_tungstenite::connect_async(format!("{url}?access_token={token}"))
                .await
                .is_err(),
            "a device that may not chat opened the browser bridge"
        );
        db::devices::set_capabilities(&state.db, "d1", "chat")
            .await
            .unwrap();
        let (mut ws, _) = tokio_tungstenite::connect_async(format!("{url}?access_token={token}"))
            .await
            .unwrap();

        // It registers only as the browser.
        let register = |id: u64, name: &str| {
            WsMessage::Text(
                json!({
                    "jsonrpc": "2.0", "id": id, "method": "register",
                    "params": { "name": name, "tools": [{
                        "name": "navigate",
                        "description": "Open an address in the tab",
                        "always_ask": true,
                        "input_schema": { "type": "object", "properties": { "url": { "type": "string" } } }
                    }] }
                })
                .to_string()
                .into(),
            )
        };
        ws.send(register(1, "notes")).await.unwrap();
        let refused = next(&mut ws).await;
        assert_eq!(refused["error"]["code"], -32602, "{refused}");
        ws.send(register(2, BROWSER_BRIDGE)).await.unwrap();
        let registered = next(&mut ws).await;
        assert_eq!(
            registered["result"]["toolset"], "rpc:browser",
            "{registered}"
        );
        let name = registered["result"]["tools"][0]
            .as_str()
            .unwrap()
            .to_string();
        let tools = state.agent.extensions().tools();
        let tool = tools.get(&name).unwrap();
        assert!(tool.always_ask, "navigating should ask every time");
        let ToolSource::Rpc { bridge, tool } = &tool.source else {
            panic!("not a bridge tool");
        };

        let (_keep, cancelled) = tokio::sync::watch::channel(false);
        let call = tokio::spawn({
            let bridge = bridge.clone();
            let tool = tool.clone();
            async move {
                bridge
                    .call_tool(&tool, json!({ "url": "https://example.com/" }), cancelled)
                    .await
            }
        });
        let asked = next(&mut ws).await;
        ws.send(WsMessage::Text(
            json!({ "jsonrpc": "2.0", "id": asked["id"], "result": { "output": "opened" } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        assert_eq!(call.await.unwrap().output, "opened");

        let mut audit = Vec::new();
        for _ in 0..200 {
            audit = db::devices::recent_audit(&state.db, 10).await.unwrap();
            if !audit.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let entry = audit.first().expect("the action was recorded");
        assert_eq!(entry.device_id, "d1");
        assert_eq!(entry.method, "ACT");
        assert_eq!(entry.path, "browser/navigate https://example.com/");
        assert_eq!(entry.status, 200);
        ws.close(None).await.unwrap();
    }
}
