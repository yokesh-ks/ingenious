use std::{collections::HashSet, sync::Arc};

use agent::tools::ToolBox;
use api_types::{BrowserControlAction, ClientMessage, ServerMessage, SessionEvent, TitleSource};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Request, State,
    },
    http::Uri,
    response::{IntoResponse, Response},
    routing::{any, get},
    Router,
};
use tokio::sync::broadcast;
use tower::ServiceExt;

use crate::state::AppState;

/// The API and WebSocket routes, without the static SPA fallback.
pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .nest("/api", api())
        .route(REPOSITORIES, any(repositories_alias))
        .route(
            &format!("{REPOSITORIES}/{{*rest}}"),
            any(repositories_alias),
        )
        .route("/ws", get(ws_handler))
        .merge(crate::preview::router())
        .merge(crate::artifacts::router())
        .merge(crate::local_api::public_router())
        .merge(crate::mcp_server::router())
}

/// Projects are called Repositories (PRD 2.0 §8.1, #499): every
/// `/api/projects` address also answers at `/api/repositories`.
const REPOSITORIES: &str = "/api/repositories";

/// The same address with `/api/repositories` read as `/api/projects`.
fn as_projects(uri: &Uri) -> Option<Uri> {
    let path = uri.path();
    let rest = path.strip_prefix(REPOSITORIES)?;
    if !(rest.is_empty() || rest.starts_with('/')) {
        return None;
    }
    let mut renamed = format!("/api/projects{rest}");
    if let Some(query) = uri.query() {
        renamed.push('?');
        renamed.push_str(query);
    }
    renamed.parse().ok()
}

/// Answers a `/api/repositories` request with the `/api/projects` route
/// it names. The request has already been through every layer, so the
/// pairing guard judged it by the same segments either way.
async fn repositories_alias(State(state): State<Arc<AppState>>, mut req: Request) -> Response {
    let Some(uri) = as_projects(req.uri()) else {
        return axum::http::StatusCode::NOT_FOUND.into_response();
    };
    *req.uri_mut() = uri;
    static API: std::sync::OnceLock<Router<Arc<AppState>>> = std::sync::OnceLock::new();
    let api = API
        .get_or_init(|| Router::new().nest("/api", api()))
        .clone();
    match api.with_state(state).oneshot(req).await {
        Ok(response) => response,
        Err(never) => match never {},
    }
}

/// Everything under `/api`.
fn api() -> Router<Arc<AppState>> {
    crate::projects::router()
        .merge(crate::agent_events::router())
        .merge(crate::logs::router())
        .merge(crate::settings::router())
        .merge(crate::github::router())
        .merge(crate::gitlab::router())
        .merge(crate::security::router())
        .merge(crate::security_bot::router())
        .merge(crate::bots::router())
        .merge(crate::bot_chat::router())
        .merge(crate::bot_channels::router())
        .merge(crate::gateways::router())
        .merge(crate::bot_computer::router())
        .merge(crate::bot_memory::router())
        .merge(crate::bot_audit::router())
        .merge(crate::connectors::router())
        .merge(crate::speech::router())
        .merge(crate::whatsapp::router())
        .merge(crate::bot_routines::router())
        .merge(crate::toolsets::router())
        .merge(crate::inbox::router())
        .merge(crate::captures::router())
        .merge(crate::artifacts::api_router())
        .merge(crate::artifact_tools::api_router())
        .merge(crate::artifact_shares::router())
        .merge(crate::local_api::router())
        .merge(crate::openapi::router())
        .merge(crate::skills::router())
        .merge(crate::extensions::router())
        .merge(crate::package_grants::router())
        .merge(crate::plugin_catalogue::router())
        .merge(crate::schedules::router())
        .merge(crate::chat_folders::router())
        .merge(crate::scratchpads::router())
        .merge(crate::checkpoints::router())
        .merge(crate::web_fetch::router())
        .merge(crate::widgets::router())
        .merge(crate::search_engines::router())
        .merge(crate::search_history::router())
        .merge(crate::discover::router())
        .merge(crate::model_stats::router())
        .merge(crate::code_index::router())
        .merge(crate::work_items::router())
        .merge(crate::timesheet::router())
        .merge(crate::inspect::router())
        .merge(crate::work_automations::router())
        .merge(crate::customers::router())
        .merge(crate::workspaces::router())
        .merge(crate::execution::router())
        .merge(crate::branches::router())
        .merge(crate::search_settings::router())
        .merge(crate::chat_documents::router())
        .merge(crate::agents::router())
        .merge(crate::onboarding::router())
        .merge(crate::playbook_runs::router())
        .merge(crate::sample_project::router())
        .merge(crate::remote::router())
        .merge(crate::share::router())
}

/// The largest message the browser may send: room for a message's images
/// at their largest, base64-encoded (PRD §6.1 Image input).
const MAX_CLIENT_MESSAGE_BYTES: usize = 96 * 1024 * 1024;

pub async fn ws_handler(ws: WebSocketUpgrade, State(state): State<Arc<AppState>>) -> Response {
    ws.max_message_size(MAX_CLIENT_MESSAGE_BYTES)
        .max_frame_size(MAX_CLIENT_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: Arc<AppState>) {
    tracing::info!("WebSocket connected");
    let mut rx = state.events.subscribe();
    let mut inbox = services::inbox::subscribe();
    let mut interface = services::interface::subscribe();
    let mut frames = state.agent.browser_frames();
    // The sessions whose browser this socket watches (PRD §6.2 Workspace
    // panel); frames of any other session are not sent.
    let mut watching = HashSet::<String>::new();
    loop {
        tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    let Some(message) = parse_client_message(&text) else {
                        continue;
                    };
                    match message {
                        ClientMessage::BrowserAttach { session_id } => {
                            if watching.is_empty() {
                                // Start from now: frames sent while nothing
                                // was watched are stale.
                                frames = state.agent.browser_frames();
                            }
                            if watching.insert(session_id.clone()) {
                                let last = state.agent.attach_browser(&session_id);
                                if let Some(frame) = last {
                                    if !send_json(&mut socket, &ServerMessage::from(frame)).await {
                                        break;
                                    }
                                }
                            }
                        }
                        ClientMessage::BrowserDetach { session_id } => {
                            if watching.remove(&session_id) {
                                state.agent.detach_browser(&session_id);
                            }
                        }
                        message => handle_message(&state, message).await,
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            event = rx.recv() => match event {
                Ok(event) => {
                    if !send_json(&mut socket, &event).await {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "WebSocket client fell behind; events dropped");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            },
            event = inbox.recv() => match event {
                Ok(event) => {
                    if !send_json(&mut socket, &ServerMessage::InboxEvent { event }).await {
                        break;
                    }
                }
                // The inbox list holds what a slow tab missed.
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            },
            preferences = interface.recv() => match preferences {
                Ok(preferences) => {
                    let message = ServerMessage::InterfaceChanged { preferences };
                    if !send_json(&mut socket, &message).await {
                        break;
                    }
                }
                // A surface that missed a change reads the saved ones.
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            },
            // Frames are read only while watching, so an idle socket does
            // not copy every frame.
            frame = frames.recv(), if !watching.is_empty() => match frame {
                Ok(frame) => {
                    if watching.contains(&frame.session_id)
                        && !send_json(&mut socket, &ServerMessage::from(frame)).await
                    {
                        break;
                    }
                }
                // A frame that came too late is replaced by the next one.
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            },
        }
    }
    // A closed tab stops watching; the agent and its browser go on.
    for session_id in watching {
        state.agent.detach_browser(&session_id);
    }
    tracing::info!("WebSocket disconnected");
}

/// Sends `value` as JSON; false when the socket is gone.
async fn send_json(socket: &mut WebSocket, value: &impl serde::Serialize) -> bool {
    let Ok(payload) = serde_json::to_string(value) else {
        tracing::warn!("failed to serialize a WebSocket message");
        return true;
    };
    socket.send(Message::Text(payload.into())).await.is_ok()
}

/// Opens a session the agent has not seen since the server started, such as
/// one created before a restart.
pub(crate) async fn ensure_open(state: &AppState, session_id: &str) {
    if state.agent.is_open(session_id) {
        return;
    }
    // A session that runs on another machine is never opened here; its
    // events come from that machine's server (PRD §6.2 Remote execution).
    if let Some(row) = crate::remote::remote_row(state, session_id).await {
        crate::remote::reconnect_in_background(state, row);
        return;
    }
    let (mode, work_mode, chat, agent, project_id) =
        match services::projects::get_session(&state.db, session_id).await {
            Ok(session) => (
                session.approval_mode,
                session.work_mode,
                session.kind == api_types::SessionKind::Chat,
                session.agent,
                session.project_id,
            ),
            Err(_) => return,
        };
    let project_id = project_id.as_deref();
    let tools_in = |folder: &std::path::Path| {
        let folder = folder.to_path_buf();
        async move {
            if chat {
                crate::chat_folders::chat_tools(state, session_id, &folder).await
            } else {
                crate::workspaces::with_workspace(state, project_id, ToolBox::new(folder)).await
            }
        }
    };
    match services::projects::session_settings(&state.db, session_id).await {
        Ok(Some((folder, Some(model)))) => {
            let tools = tools_in(&folder).await;
            if let Err(err) =
                state
                    .agent
                    .open_session_with(session_id, tools.clone(), &(&model).into())
            {
                // The model is no longer offered: fall back to the default.
                tracing::warn!(%err, %session_id, "cannot open session with its model");
                state.agent.open_session(session_id, tools);
            }
            crate::projects::apply_project_network(state, session_id, &folder).await;
            if let Some(agent) = &agent {
                crate::agents::restore(state, session_id, agent, &folder).await;
            }
        }
        Ok(Some((folder, None))) => {
            state
                .agent
                .open_session(session_id, tools_in(&folder).await);
            crate::projects::apply_project_network(state, session_id, &folder).await;
            if let Some(agent) = &agent {
                crate::agents::restore(state, session_id, agent, &folder).await;
            }
        }
        Ok(None) => {}
        Err(err) => tracing::warn!(%err, %session_id, "cannot look up session"),
    }
    state.agent.set_approval_mode(session_id, mode);
    state.agent.set_work_mode(session_id, work_mode);
    crate::toolsets::restore(state, session_id).await;
    if chat {
        crate::search_settings::restore(state, session_id).await;
    }
}

fn parse_client_message(text: &str) -> Option<ClientMessage> {
    match serde_json::from_str::<ClientMessage>(text) {
        Ok(message) => Some(message),
        Err(err) => {
            tracing::warn!(%err, "ignoring malformed client message");
            None
        }
    }
}

/// Handles one message as if it came over a socket; for tests.
#[cfg(test)]
pub(crate) async fn handle_client_message(state: &AppState, text: &str) {
    if let Some(message) = parse_client_message(text) {
        handle_message(state, message).await;
    }
}

pub(crate) async fn handle_message(state: &AppState, message: ClientMessage) {
    if crate::remote::forward(state, &message).await {
        return;
    }
    match message {
        ClientMessage::SendMessage {
            session_id,
            text,
            tools,
            skill,
            images,
        } => {
            ensure_open(state, &session_id).await;
            // A skill run by name is recorded as typed.
            let recorded = match &skill {
                Some(name) => format!("/{name} {text}").trim_end().to_string(),
                None => text.clone(),
            };
            // Record first so the title is in place when the sidebar
            // refreshes on `turn_started`.
            let title =
                match services::projects::record_message(&state.db, &session_id, &recorded).await {
                    Ok(title) => title,
                    Err(err) => {
                        tracing::warn!(%err, %session_id, "cannot record session activity");
                        None
                    }
                };
            // A chat with documents attached reminds the model of them.
            let note = services::chat_documents::note(&state.db, &session_id).await;
            let options = agent::MessageOptions {
                offer_tools: tools,
                skill,
                images,
                note,
            };
            if let Err(err) = state.agent.send_message_opts(&session_id, &text, options) {
                state.events.publish(SessionEvent::Error {
                    session_id: session_id.clone(),
                    message: err.to_string(),
                });
            }
            // Logged after the message, so the browser sees its message
            // echoed first.
            if let Some(title) = title {
                state.events.publish(SessionEvent::SessionTitle {
                    session_id,
                    title,
                    source: TitleSource::FirstMessage,
                });
            }
        }
        ClientMessage::RevertAll { session_id } => {
            ensure_open(state, &session_id).await;
            let agent = state.agent.clone();
            let events = state.events.clone();
            tokio::spawn(async move {
                if let Err(err) = agent.revert_all(&session_id).await {
                    events.publish(SessionEvent::Error {
                        session_id,
                        message: err.to_string(),
                    });
                }
            });
        }
        ClientMessage::AnswerApproval {
            session_id,
            call_id,
            decision,
            skill_folder,
        } => {
            if !state
                .agent
                .answer_approval_to(&session_id, &call_id, decision, skill_folder)
            {
                tracing::debug!(%session_id, %call_id, "no approval card waiting");
            }
        }
        ClientMessage::AnswerQuestion {
            session_id,
            call_id,
            answers,
        } => {
            if !state.agent.answer_question(&session_id, &call_id, answers) {
                tracing::debug!(%session_id, %call_id, "no matching question card waiting");
            }
        }
        ClientMessage::Interrupt { session_id } => {
            if !state.agent.interrupt(&session_id) {
                tracing::debug!(%session_id, "interrupt with no running turn");
            }
        }
        ClientMessage::BrowserControl { session_id, action } => match action {
            BrowserControlAction::Take => {
                if let Err(message) = state.agent.take_browser_control(&session_id) {
                    state.events.publish(SessionEvent::Error {
                        session_id,
                        message,
                    });
                }
            }
            BrowserControlAction::HandBack => state.agent.hand_back_browser_control(&session_id),
        },
        ClientMessage::BrowserInput { session_id, input } => {
            // Awaited, so the page gets the user's input in order.
            if let Err(err) = state.agent.browser_input(&session_id, &input).await {
                tracing::debug!(%err, %session_id, "browser input not sent");
            }
        }
        // Watching belongs to a socket; `handle_socket` answers these.
        ClientMessage::BrowserAttach { .. } | ClientMessage::BrowserDetach { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::VecDeque,
        sync::Mutex,
        time::{Duration, Instant},
    };

    use agent::{
        model::{ModelClient, ModelError, ModelEvent, ModelRequest},
        Agent,
    };
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{json, Value};
    use services::EventService;
    use tokio::{net::TcpStream, sync::mpsc};
    use tokio_tungstenite::{
        connect_async, tungstenite::Message as WsMessage, MaybeTlsStream, WebSocketStream,
    };

    use super::*;

    type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

    /// Replies with one scripted list of chunks per request; each chunk is
    /// emitted after `delay`, and `emitted_at` records when.
    struct ScriptedModel {
        replies: Mutex<VecDeque<Vec<&'static str>>>,
        delay: Duration,
        emitted_at: Arc<Mutex<Vec<Instant>>>,
    }

    impl ModelClient for ScriptedModel {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            let chunks = self.replies.lock().unwrap().pop_front().unwrap_or_default();
            let (delay, emitted_at) = (self.delay, self.emitted_at.clone());
            let (tx, rx) = mpsc::channel(16);
            tokio::spawn(async move {
                for chunk in chunks {
                    tokio::time::sleep(delay).await;
                    emitted_at.lock().unwrap().push(Instant::now());
                    let _ = tx.send(Ok(ModelEvent::TextDelta(chunk.into()))).await;
                }
            });
            rx
        }
    }

    async fn start(
        replies: Vec<Vec<&'static str>>,
        delay: Duration,
    ) -> (String, Arc<Mutex<Vec<Instant>>>) {
        let emitted_at = Arc::new(Mutex::new(Vec::new()));
        let model = ScriptedModel {
            replies: Mutex::new(replies.into()),
            delay,
            emitted_at: emitted_at.clone(),
        };
        let events = EventService::new();
        let agent = Agent::new(Arc::new(model), events.clone());
        agent.open_session("s1", ToolBox::new(std::env::temp_dir()));
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent,
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, router().with_state(state))
                .await
                .unwrap();
        });
        (format!("ws://{addr}/ws"), emitted_at)
    }

    async fn connect(url: &str) -> Ws {
        let (ws, _) = connect_async(url).await.unwrap();
        // Let the server subscribe before anything is published.
        tokio::time::sleep(Duration::from_millis(20)).await;
        ws
    }

    async fn send(ws: &mut Ws, value: Value) {
        ws.send(WsMessage::text(value.to_string())).await.unwrap();
    }

    async fn next_event(ws: &mut Ws) -> Value {
        loop {
            let msg = tokio::time::timeout(Duration::from_secs(2), ws.next())
                .await
                .expect("timed out waiting for an event")
                .unwrap()
                .unwrap();
            if let WsMessage::Text(text) = msg {
                let mut value: Value = serde_json::from_str(&text).unwrap();
                // Sequence numbers, the echoed user message, step
                // boundaries and step records have their own tests.
                if [
                    "user_message",
                    "step_started",
                    "step_ended",
                    "reasoning_delta",
                    "assistant_message",
                    "assistant_attempt",
                    "request_header",
                    "request_context",
                    "system_prompt",
                    "model_changed",
                    "session_title",
                ]
                .contains(&value["type"].as_str().unwrap_or_default())
                {
                    continue;
                }
                let fields = value.as_object_mut().unwrap();
                fields.remove("seq");
                let ts = fields.remove("ts").and_then(|ts| ts.as_u64());
                assert!(
                    ts.is_some_and(|ts| ts > 0),
                    "every frame carries a timestamp"
                );
                return value;
            }
        }
    }

    async fn until_end(ws: &mut Ws) -> Vec<Value> {
        let mut out = Vec::new();
        loop {
            let event = next_event(ws).await;
            let end = event["type"] == "turn_ended" || event["type"] == "error";
            out.push(event);
            if end {
                return out;
            }
        }
    }

    fn send_message(session_id: &str, text: &str) -> Value {
        json!({ "type": "send_message", "session_id": session_id, "text": text })
    }

    /// A server whose agent never replies, and that agent.
    async fn start_quiet() -> (String, Agent) {
        let events = EventService::new();
        let agent = Agent::new(
            Arc::new(ScriptedModel {
                replies: Mutex::new(VecDeque::new()),
                delay: Duration::ZERO,
                emitted_at: Arc::default(),
            }),
            events.clone(),
        );
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: agent.clone(),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, router().with_state(state))
                .await
                .unwrap();
        });
        (format!("ws://{addr}/ws"), agent)
    }

    fn frame(session_id: &str, data: &str) -> agent::browser::live::Frame {
        agent::browser::live::Frame {
            session_id: session_id.into(),
            url: "https://example.com/".into(),
            data: data.into(),
        }
    }

    async fn next_text(ws: &mut Ws, wait: Duration) -> Option<Value> {
        loop {
            let msg = tokio::time::timeout(wait, ws.next()).await.ok()??.ok()?;
            if let WsMessage::Text(text) = msg {
                return serde_json::from_str(&text).ok();
            }
        }
    }

    #[tokio::test]
    async fn browser_frames_reach_only_sockets_attached_to_their_session() {
        let (url, agent) = start_quiet().await;
        let mut watcher = connect(&url).await;
        let mut other = connect(&url).await;
        send(
            &mut watcher,
            json!({ "type": "browser_attach", "session_id": "s1" }),
        )
        .await;
        // Let the server take the attach before frames are sent.
        tokio::time::sleep(Duration::from_millis(50)).await;

        agent.publish_browser_frame(frame("s2", "other"));
        agent.publish_browser_frame(frame("s1", "mine"));

        let got = next_text(&mut watcher, Duration::from_secs(2))
            .await
            .unwrap();
        assert_eq!(
            got,
            json!({ "type": "browser_frame", "session_id": "s1",
                    "url": "https://example.com/", "data": "mine" })
        );
        assert_eq!(
            next_text(&mut other, Duration::from_millis(200)).await,
            None,
            "a socket that never attached gets no frames"
        );

        // Detached, the socket gets no more frames.
        send(
            &mut watcher,
            json!({ "type": "browser_detach", "session_id": "s1" }),
        )
        .await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        agent.publish_browser_frame(frame("s1", "later"));
        assert_eq!(
            next_text(&mut watcher, Duration::from_millis(200)).await,
            None
        );
    }

    #[tokio::test]
    async fn taking_control_of_a_session_with_no_browser_says_why() {
        let (url, _) = start(vec![], Duration::ZERO).await;
        let mut ws = connect(&url).await;
        send(
            &mut ws,
            json!({ "type": "browser_control", "session_id": "s1", "action": "take" }),
        )
        .await;
        assert_eq!(
            next_event(&mut ws).await,
            json!({ "type": "error", "session_id": "s1",
                    "message": "The agent has no browser open in this session." })
        );
    }

    #[tokio::test]
    async fn a_quick_answer_sent_over_the_socket_starts_a_turn_marked_as_one() {
        let (url, _) = start(vec![vec!["fast"]], Duration::ZERO).await;
        let mut ws = connect(&url).await;

        send(
            &mut ws,
            json!({ "type": "send_message", "session_id": "s1", "text": "hi", "tools": false }),
        )
        .await;

        let events = until_end(&mut ws).await;
        assert_eq!(
            events[0],
            json!({ "type": "turn_started", "session_id": "s1", "turn": 1, "quick_answer": true })
        );
        assert!(events.iter().all(|e| e["type"] != "tool_call"));
    }

    /// Asks to run `true`, then replies "ok".
    struct ShellModel(Mutex<VecDeque<Vec<ModelEvent>>>);

    impl ModelClient for ShellModel {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            let steps = self.0.lock().unwrap().pop_front().unwrap_or_default();
            let (tx, rx) = mpsc::channel(4);
            tokio::spawn(async move {
                for step in steps {
                    let _ = tx.send(Ok(step)).await;
                }
            });
            rx
        }
    }

    #[tokio::test]
    async fn an_approval_card_is_answered_over_the_socket() {
        use agent::model::ContentBlock;
        let model = ShellModel(Mutex::new(
            vec![
                vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
                    id: "t1".into(),
                    name: "bash".into(),
                    input: json!({ "command": "true" }),
                }])],
                vec![ModelEvent::TextDelta("ok".into())],
            ]
            .into(),
        ));
        let events = EventService::new();
        let agent = Agent::new(Arc::new(model), events.clone());
        agent.open_session("s1", ToolBox::new(std::env::temp_dir()));
        agent.set_approval_mode("s1", api_types::ApprovalMode::Ask);
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent,
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, router().with_state(state))
                .await
                .unwrap();
        });
        let mut ws = connect(&format!("ws://{addr}/ws")).await;

        send(&mut ws, send_message("s1", "run")).await;
        loop {
            if next_event(&mut ws).await["type"] == "approval_requested" {
                break;
            }
        }
        send(
            &mut ws,
            json!({ "type": "answer_approval", "session_id": "s1", "call_id": "t1", "decision": "approve" }),
        )
        .await;
        let rest = until_end(&mut ws).await;

        assert_eq!(rest[0]["type"], "approval_resolved");
        assert_eq!(rest[0]["decision"], "approve");
        let result = rest.iter().find(|e| e["type"] == "tool_result").unwrap();
        assert_eq!(result["exit_code"], 0);
        assert_eq!(rest.last().unwrap()["reason"]["kind"], "completed");
    }

    #[tokio::test]
    async fn sending_a_message_streams_the_turn_back() {
        let (url, _) = start(vec![vec!["Hel", "lo"]], Duration::ZERO).await;
        let mut ws = connect(&url).await;

        send(&mut ws, send_message("s1", "hi")).await;

        assert_eq!(
            until_end(&mut ws).await,
            vec![
                json!({"type":"turn_started","session_id":"s1","turn":1}),
                json!({"type":"output","session_id":"s1","chunk":"Hel"}),
                json!({"type":"output","session_id":"s1","chunk":"lo"}),
                json!({"type":"turn_ended","session_id":"s1","turn":1,"reason":{"kind":"completed"}}),
            ]
        );
    }

    #[tokio::test]
    async fn every_open_tab_sees_the_turn() {
        let (url, _) = start(vec![vec!["x"]], Duration::ZERO).await;
        let mut sender = connect(&url).await;
        let mut viewer = connect(&url).await;

        send(&mut sender, send_message("s1", "hi")).await;

        assert_eq!(until_end(&mut sender).await.len(), 3);
        assert_eq!(until_end(&mut viewer).await.len(), 3);
    }

    #[tokio::test]
    async fn malformed_message_is_ignored_and_socket_stays_open() {
        let (url, _) = start(vec![vec!["ok"]], Duration::ZERO).await;
        let mut ws = connect(&url).await;

        ws.send(WsMessage::text("not json")).await.unwrap();
        send(&mut ws, json!({"type":"unknown"})).await;
        send(&mut ws, send_message("s1", "hi")).await;

        assert_eq!(next_event(&mut ws).await["type"], "turn_started");
    }

    #[tokio::test]
    async fn empty_message_returns_an_error_event() {
        let (url, _) = start(vec![], Duration::ZERO).await;
        let mut ws = connect(&url).await;

        send(&mut ws, send_message("s1", "   ")).await;

        assert_eq!(
            next_event(&mut ws).await,
            json!({"type":"error","session_id":"s1","message":"message is empty"})
        );
    }

    #[tokio::test]
    async fn interrupt_stops_the_running_turn() {
        let (url, _) = start(vec![vec!["a", "never"]], Duration::from_millis(300)).await;
        let mut ws = connect(&url).await;

        send(&mut ws, send_message("s1", "go")).await;
        assert_eq!(next_event(&mut ws).await["type"], "turn_started");
        send(&mut ws, json!({ "type": "interrupt", "session_id": "s1" })).await;

        assert_eq!(
            next_event(&mut ws).await,
            json!({
                "type": "turn_ended",
                "session_id": "s1",
                "turn": 1,
                "reason": { "kind": "interrupted" }
            })
        );
    }

    #[tokio::test]
    async fn interrupt_without_a_running_turn_sends_nothing() {
        let (url, _) = start(vec![vec!["ok"]], Duration::ZERO).await;
        let mut ws = connect(&url).await;

        send(&mut ws, json!({ "type": "interrupt", "session_id": "s1" })).await;
        send(&mut ws, send_message("s1", "hi")).await;

        assert_eq!(next_event(&mut ws).await["type"], "turn_started");
    }

    #[tokio::test]
    async fn revert_all_reports_the_reverted_files() {
        let (url, _) = start(vec![], Duration::ZERO).await;
        let mut ws = connect(&url).await;

        send(&mut ws, json!({ "type": "revert_all", "session_id": "s1" })).await;

        assert_eq!(
            next_event(&mut ws).await,
            json!({ "type": "changes_reverted", "session_id": "s1", "paths": [] })
        );
    }

    #[tokio::test]
    async fn revert_all_during_a_turn_returns_an_error_event() {
        let (url, _) = start(vec![vec!["a", "b"]], Duration::from_millis(300)).await;
        let mut ws = connect(&url).await;

        send(&mut ws, send_message("s1", "go")).await;
        assert_eq!(next_event(&mut ws).await["type"], "turn_started");
        send(&mut ws, json!({ "type": "revert_all", "session_id": "s1" })).await;

        assert_eq!(
            next_event(&mut ws).await,
            json!({
                "type": "error",
                "session_id": "s1",
                "message": "stop the running turn before reverting changes"
            })
        );
    }

    #[tokio::test]
    async fn a_message_for_an_unknown_session_returns_an_error_event() {
        let (url, _) = start(vec![], Duration::ZERO).await;
        let mut ws = connect(&url).await;

        send(&mut ws, send_message("ghost", "hi")).await;

        assert_eq!(
            next_event(&mut ws).await,
            json!({ "type": "error", "session_id": "ghost", "message": "this session is not open" })
        );
    }

    #[tokio::test]
    async fn the_accepted_message_is_echoed_first() {
        let (url, _) = start(vec![vec!["a"]], Duration::ZERO).await;
        let mut ws = connect(&url).await;
        send(&mut ws, send_message("s1", "  hi  ")).await;

        let msg = tokio::time::timeout(Duration::from_secs(2), ws.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let WsMessage::Text(text) = msg else {
            panic!("expected text")
        };
        let mut value: Value = serde_json::from_str(&text).unwrap();
        value.as_object_mut().unwrap().remove("ts");
        assert_eq!(
            value,
            json!({ "seq": 1, "type": "user_message", "session_id": "s1", "text": "hi", "source": "human" })
        );
    }

    #[tokio::test]
    async fn every_frame_carries_the_session_sequence_number() {
        let (url, _) = start(vec![vec!["a"]], Duration::ZERO).await;
        let mut ws = connect(&url).await;
        send(&mut ws, send_message("s1", "hi")).await;

        let mut seqs = Vec::new();
        loop {
            let msg = tokio::time::timeout(Duration::from_secs(2), ws.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            let WsMessage::Text(text) = msg else { continue };
            let value: Value = serde_json::from_str(&text).unwrap();
            seqs.push((value["seq"].as_u64().unwrap(), value["type"].clone()));
            if value["type"] == "turn_ended" {
                break;
            }
        }
        // Every frame is numbered, from 1 and without gaps.
        let numbers: Vec<u64> = seqs.iter().map(|(seq, _)| *seq).collect();
        assert_eq!(numbers, (1..=seqs.len() as u64).collect::<Vec<_>>());
        let main: Vec<_> = seqs
            .iter()
            .map(|(_, kind)| kind.as_str().unwrap())
            .filter(|kind| {
                [
                    "user_message",
                    "turn_started",
                    "step_started",
                    "request_header",
                    "output",
                    "assistant_message",
                    "step_ended",
                    "turn_ended",
                ]
                .contains(kind)
            })
            .collect();
        assert_eq!(
            main,
            [
                "user_message",
                "turn_started",
                "step_started",
                "request_header",
                "output",
                "assistant_message",
                "step_ended",
                "turn_ended"
            ]
        );
    }

    #[tokio::test]
    async fn tokens_reach_the_browser_within_200ms_of_model_emission() {
        let (url, emitted_at) = start(vec![vec!["a", "b", "c"]], Duration::from_millis(40)).await;
        let mut ws = connect(&url).await;

        send(&mut ws, send_message("s1", "hi")).await;
        let mut received_at = Vec::new();
        loop {
            let event = next_event(&mut ws).await;
            if event["type"] == "output" {
                received_at.push(Instant::now());
            }
            if event["type"] == "turn_ended" {
                break;
            }
        }

        let emitted_at = emitted_at.lock().unwrap();
        assert_eq!(received_at.len(), 3);
        for (sent, got) in emitted_at.iter().zip(&received_at) {
            let lag = got.duration_since(*sent);
            assert!(lag < Duration::from_millis(200), "lag {lag:?}");
        }
    }
}

#[cfg(test)]
mod repositories_alias {
    use super::*;
    use agent::Agent;
    use serde_json::{json, Value};
    use services::EventService;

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

    #[test]
    fn repository_addresses_read_as_project_addresses() {
        let renamed = |path: &str| as_projects(&path.parse().unwrap()).map(|u| u.to_string());
        assert_eq!(
            renamed("/api/repositories").as_deref(),
            Some("/api/projects")
        );
        assert_eq!(
            renamed("/api/repositories/p1/files?path=src").as_deref(),
            Some("/api/projects/p1/files?path=src")
        );
        assert_eq!(renamed("/api/repositoriesx"), None);
        assert_eq!(renamed("/api/projects"), None);
    }

    #[tokio::test]
    async fn the_api_answers_at_both_names() {
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(NoModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, router().with_state(state))
                .await
                .unwrap()
        });
        let folder = std::env::temp_dir().join(format!("ig-repositories-{}", std::process::id()));
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        let client = reqwest::Client::new();
        let made: Value = client
            .post(format!("http://{addr}/api/repositories"))
            .json(&json!({ "path": folder }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let id = made["id"]
            .as_str()
            .unwrap_or_else(|| panic!("{made}"))
            .to_owned();
        for path in ["/api/projects", "/api/repositories"] {
            let listed: Value = client
                .get(format!("http://{addr}{path}"))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            assert_eq!(listed[0]["id"], id.as_str(), "{path}");
        }
        let missing = client
            .get(format!("http://{addr}/api/repositories/{id}/no-such-page"))
            .send()
            .await
            .unwrap();
        assert_eq!(missing.status(), reqwest::StatusCode::NOT_FOUND);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
