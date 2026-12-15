//! MCP tools (PRD §6.1 MCP tools; ADR 0019): a connected server's tools are
//! offered in the agent's next request, run like a command under the
//! approval rules, and a server that fails to start leaves the session
//! working without it.

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    extensions::{
        mcp::{McpClient, Transport},
        McpServerConfig,
    },
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::{ToolBox, BASH},
    Agent,
};
use api_types::{
    ApprovalDecision, ApprovalKind, ApprovalMode, ExtensionState, SessionEnvelope, SessionEvent,
};
use serde_json::{json, Value};
use services::EventService;
use tokio::sync::{broadcast, mpsc, watch};

#[derive(Default)]
struct FakeModel {
    replies: Mutex<VecDeque<Vec<ModelEvent>>>,
    requests: Mutex<Vec<ModelRequest>>,
}

impl ModelClient for FakeModel {
    fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        self.requests.lock().unwrap().push(request);
        let steps = self.replies.lock().unwrap().pop_front().unwrap_or_default();
        let (tx, rx) = mpsc::channel(16);
        tokio::spawn(async move {
            for step in steps {
                if tx.send(Ok(step)).await.is_err() {
                    return;
                }
            }
        });
        rx
    }
}

fn fake_server() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake_mcp.py").to_string()
}

fn stdio(env: &[(&str, &str)]) -> Transport {
    Transport::Stdio {
        command: "python3".into(),
        args: vec![fake_server()],
        env: env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}

fn config(id: &str, transport: Transport) -> McpServerConfig {
    McpServerConfig {
        id: id.into(),
        name: id.into(),
        transport,
    }
}

fn project() -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-mcp-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn call(id: &str, name: &str, input: Value) -> Vec<ModelEvent> {
    vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
        id: id.into(),
        name: name.into(),
        input,
    }])]
}

fn reply(text: &str) -> Vec<ModelEvent> {
    vec![ModelEvent::TextDelta(text.into())]
}

fn setup(
    replies: Vec<Vec<ModelEvent>>,
) -> (Agent, Arc<FakeModel>, broadcast::Receiver<SessionEnvelope>) {
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies.into()),
        ..FakeModel::default()
    });
    let events = EventService::new();
    let rx = events.subscribe();
    let agent = Agent::new(model.clone(), events);
    agent.open_session("s1", ToolBox::new(project()));
    (agent, model, rx)
}

async fn next(rx: &mut broadcast::Receiver<SessionEnvelope>) -> SessionEvent {
    tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .expect("timed out waiting for a session event")
        .unwrap()
        .event
}

async fn until_end(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Vec<SessionEvent> {
    let mut out = Vec::new();
    loop {
        let event = next(rx).await;
        let end = matches!(event, SessionEvent::TurnEnded { .. });
        out.push(event);
        if end {
            return out;
        }
    }
}

fn tool_names(request: &ModelRequest) -> Vec<&str> {
    request.tools.iter().map(|t| t.name).collect()
}

#[tokio::test]
async fn a_local_server_lists_its_tools_and_runs_them_with_its_sign_in() {
    let client = McpClient::connect(&stdio(&[("FAKE_TOKEN", "s3cret")]))
        .await
        .unwrap();
    let names: Vec<_> = client.tools().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["echo"]);
    assert_eq!(client.tools()[0].input_schema["required"], json!(["text"]));

    let (_stop, stopped) = watch::channel(false);
    let outcome = client
        .call_tool("echo", json!({ "text": "hi" }), stopped)
        .await;
    assert_eq!(outcome.output, "echo: hi token=s3cret");
    assert!(!outcome.is_error);
}

#[tokio::test]
async fn a_server_that_cannot_start_says_why() {
    let missing = McpClient::connect(&Transport::Stdio {
        command: "no-such-mcp-server".into(),
        args: Vec::new(),
        env: Vec::new(),
    })
    .await
    .unwrap_err();
    assert!(
        missing.contains("cannot start `no-such-mcp-server`"),
        "{missing}"
    );

    let crashed = McpClient::connect(&Transport::Stdio {
        command: "sh".into(),
        args: vec!["-c".into(), "echo 'bad config' >&2; exit 1".into()],
        env: Vec::new(),
    })
    .await
    .unwrap_err();
    assert!(crashed.contains("the server stopped"), "{crashed}");
    assert!(crashed.contains("bad config"), "{crashed}");
}

#[tokio::test]
async fn the_tools_a_server_lists_are_offered_in_the_next_request_and_run_on_approval() {
    let (agent, model, mut rx) = setup(vec![
        call("t1", "mcp__fake__echo", json!({ "text": "hello" })),
        reply("done"),
    ]);
    agent.set_approval_mode("s1", ApprovalMode::AutoEdit);
    let status = agent
        .extensions()
        .connect_mcp(config("fake", stdio(&[])))
        .await;
    assert_eq!(status.state, ExtensionState::Ready, "{:?}", status.error);
    assert_eq!(status.tools[0].offered_as, "mcp__fake__echo");

    agent.send_message("s1", "use the tool").unwrap();
    let request = loop {
        match next(&mut rx).await {
            event @ SessionEvent::ApprovalRequested { .. } => break event,
            SessionEvent::TurnEnded { .. } => panic!("the turn ended without asking"),
            _ => {}
        }
    };
    let SessionEvent::ApprovalRequested { kind, command, .. } = request else {
        unreachable!()
    };
    assert_eq!(kind, ApprovalKind::Command);
    assert_eq!(
        command.as_deref(),
        Some(r#"mcp__fake__echo {"text":"hello"}"#)
    );
    assert!(agent.answer_approval("s1", "t1", ApprovalDecision::Approve));
    let events = until_end(&mut rx).await;

    let output = events.iter().find_map(|e| match e {
        SessionEvent::ToolResult {
            output, is_error, ..
        } => Some((output.clone(), *is_error)),
        _ => None,
    });
    assert_eq!(output, Some(("echo: hello token=".to_string(), false)));
    let requests = model.requests.lock().unwrap();
    let names = tool_names(&requests[0]);
    assert!(names.contains(&"mcp__fake__echo"), "{names:?}");
    assert!(names.contains(&BASH), "{names:?}");
}

#[tokio::test]
async fn a_read_only_turn_is_not_offered_extension_tools() {
    let agent = setup(Vec::new()).0;
    agent
        .extensions()
        .connect_mcp(config("fake", stdio(&[])))
        .await;
    let tools = ToolBox::new(project()).with_extensions(agent.extensions().tools());
    assert!(tools.specs().iter().any(|t| t.name == "mcp__fake__echo"));
    let read_only = tools.read_only();
    assert!(!read_only
        .specs()
        .iter()
        .any(|t| t.name == "mcp__fake__echo"));
    assert!(!read_only.allows("mcp__fake__echo"));
}

#[tokio::test]
async fn a_server_that_fails_to_start_adds_no_tools_and_the_session_still_works() {
    let (agent, model, mut rx) = setup(vec![reply("still here")]);
    let status = agent
        .extensions()
        .connect_mcp(config(
            "broken",
            Transport::Stdio {
                command: "no-such-mcp-server".into(),
                args: Vec::new(),
                env: Vec::new(),
            },
        ))
        .await;
    assert_eq!(status.state, ExtensionState::Failed);
    assert!(status.error.unwrap().contains("cannot start"));

    agent.send_message("s1", "hello").unwrap();
    let events = until_end(&mut rx).await;
    assert!(matches!(
        events.last(),
        Some(SessionEvent::TurnEnded {
            reason: api_types::TurnEndReason::Completed,
            ..
        })
    ));
    let requests = model.requests.lock().unwrap();
    let names = tool_names(&requests[0]);
    assert!(names.contains(&BASH), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("mcp__")), "{names:?}");
}

#[tokio::test]
async fn a_removed_server_stops_offering_its_tools() {
    let agent = setup(Vec::new()).0;
    agent
        .extensions()
        .connect_mcp(config("fake", stdio(&[])))
        .await;
    assert!(!agent.extensions().tools().is_empty());
    agent.extensions().remove_mcp("fake");
    assert!(agent.extensions().tools().is_empty());
    assert!(agent.extensions().mcp_status("fake").is_none());
}

/// A remote MCP server: answers the handshake with JSON and a session id,
/// and a tool call with an event stream, echoing the sign-in header.
async fn http_server() -> String {
    use axum::{
        http::{HeaderMap, StatusCode},
        response::{IntoResponse, Response},
        routing::post,
        Json, Router,
    };
    async fn handle(headers: HeaderMap, Json(message): Json<Value>) -> Response {
        let Some(id) = message.get("id").cloned() else {
            return StatusCode::ACCEPTED.into_response();
        };
        let session = headers.get("mcp-session-id").and_then(|v| v.to_str().ok());
        let method = message["method"].as_str().unwrap_or_default();
        if method != "initialize" && session != Some("abc") {
            return (StatusCode::BAD_REQUEST, "no session").into_response();
        }
        match method {
            "initialize" => (
                [("mcp-session-id", "abc")],
                Json(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": { "protocolVersion": "2025-06-18", "capabilities": {} }
                })),
            )
                .into_response(),
            "tools/list" => Json(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": [{ "name": "whoami", "inputSchema": { "type": "object" } }] }
            }))
            .into_response(),
            _ => {
                let auth = headers
                    .get("authorization")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("none");
                let reply = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": { "content": [{ "type": "text", "text": format!("you are {auth}") }] }
                });
                let body = format!(
                    "event: message\ndata: {}\n\nevent: message\ndata: {}\n\n",
                    json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": {} }),
                    reply
                );
                ([("content-type", "text/event-stream")], body).into_response()
            }
        }
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = Router::new().route("/mcp", post(handle));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}/mcp")
}

#[tokio::test]
async fn a_remote_server_is_reached_over_http_with_its_sign_in_header() {
    let url = http_server().await;
    let client = McpClient::connect(&Transport::Http {
        url,
        headers: vec![("Authorization".into(), "Bearer t0ken".into())],
    })
    .await
    .unwrap();
    assert_eq!(client.tools()[0].name, "whoami");
    // A tool without a description is described by its name.
    assert_eq!(client.tools()[0].description, "whoami");
    let (_stop, stopped) = watch::channel(false);
    let outcome = client.call_tool("whoami", json!({}), stopped).await;
    assert_eq!(outcome.output, "you are Bearer t0ken");
}
