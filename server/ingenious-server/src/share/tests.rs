use std::{
    collections::VecDeque,
    fs,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    Agent,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use services::{log::SessionLog, EventService};
use tokio::{net::TcpStream, sync::mpsc};
use tokio_tungstenite::{
    connect_async, tungstenite::Message as WsMessage, MaybeTlsStream, WebSocketStream,
};

use super::*;

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Plays one scripted reply per request and counts the requests.
struct Scripted {
    replies: Mutex<VecDeque<Vec<ModelEvent>>>,
    requests: Arc<AtomicUsize>,
}

impl ModelClient for Scripted {
    fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        let steps = self.replies.lock().unwrap().pop_front().unwrap_or_default();
        let (tx, rx) = mpsc::channel(8);
        tokio::spawn(async move {
            for step in steps {
                let _ = tx.send(Ok(step)).await;
            }
        });
        rx
    }
}

struct Server {
    base: String,
    state: Arc<AppState>,
    requests: Arc<AtomicUsize>,
    project: String,
}

/// A server whose model plays `replies`, with one project open.
async fn server(replies: Vec<Vec<ModelEvent>>) -> Server {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-share-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(dir.join("repo/.git")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let requests = Arc::new(AtomicUsize::new(0));
    let model = Scripted {
        replies: Mutex::new(replies.into()),
        requests: requests.clone(),
    };
    let events = EventService::with_log(Arc::new(SessionLog::open(dir.join("logs")).unwrap()));
    let state = Arc::new(AppState {
        db: db::connect(":memory:").await.unwrap(),
        agent: Agent::new(Arc::new(model), events.clone()),
        events,
        terminals: Default::default(),
        settings: Default::default(),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = crate::routes::router().with_state(state.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let base = format!("http://{addr}");
    let (_, project) = post(
        &format!("{base}/api/projects"),
        json!({ "path": dir.join("repo") }),
    )
    .await;
    Server {
        base,
        state,
        requests,
        project: project["id"].as_str().unwrap().to_string(),
    }
}

impl Server {
    async fn session(&self, body: Value) -> String {
        let (status, session) = post(
            &format!("{}/api/projects/{}/sessions", self.base, self.project),
            body,
        )
        .await;
        assert_eq!(status, 200, "{session}");
        session["id"].as_str().unwrap().to_string()
    }

    async fn share(&self, sid: &str) -> String {
        let (status, link) = post(
            &format!("{}/api/sessions/{sid}/share", self.base),
            json!({}),
        )
        .await;
        assert_eq!(status, 200, "{link}");
        link["token"].as_str().unwrap().to_string()
    }

    async fn socket(&self, path: &str) -> Ws {
        let url = format!("ws{}{path}", self.base.trim_start_matches("http"));
        let (ws, _) = connect_async(url).await.unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        ws
    }
}

async fn post(url: &str, body: Value) -> (reqwest::StatusCode, Value) {
    let res = reqwest::Client::new()
        .post(url)
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = res.status();
    (status, res.json().await.unwrap_or(Value::Null))
}

async fn get(url: &str) -> (reqwest::StatusCode, String) {
    let res = reqwest::get(url).await.unwrap();
    let status = res.status();
    (status, res.text().await.unwrap())
}

async fn send(ws: &mut Ws, value: Value) {
    ws.send(WsMessage::text(value.to_string())).await.unwrap();
}

/// The next event on `ws` addressed to `to`.
async fn next_event(ws: &mut Ws, to: &str) -> Value {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("timed out waiting for an event")
            .unwrap()
            .unwrap();
        if let WsMessage::Text(text) = msg {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value["session_id"] == to {
                return value;
            }
        }
    }
}

async fn until(ws: &mut Ws, to: &str, kind: &str) -> Vec<Value> {
    let mut seen = Vec::new();
    loop {
        let event = next_event(ws, to).await;
        let done = event["type"] == kind;
        seen.push(event);
        if done {
            return seen;
        }
    }
}

fn text(chunk: &str) -> Vec<ModelEvent> {
    vec![ModelEvent::TextDelta(chunk.into())]
}

#[tokio::test]
async fn a_link_shows_the_session_and_its_events_without_its_id() {
    let server = server(vec![text("hello")]).await;
    let sid = server.session(json!({})).await;
    let mut owner = server.socket("/ws").await;
    send(
        &mut owner,
        json!({ "type": "send_message", "session_id": sid, "text": "hi there" }),
    )
    .await;
    until(&mut owner, &sid, "turn_ended").await;

    let token = server.share(&sid).await;
    assert_eq!(server.share(&sid).await, token, "one link per session");
    let (_, shown) = get(&format!("{}/api/sessions/{sid}/share", server.base)).await;
    assert_eq!(
        serde_json::from_str::<Value>(&shown).unwrap()["token"],
        token.as_str()
    );

    let (status, about) = get(&format!("{}/api/shared/{token}", server.base)).await;
    assert_eq!(status, 200);
    let about: Value = serde_json::from_str(&about).unwrap();
    assert_eq!(about["title"], "hi there");
    assert_eq!(about["running"], false);
    assert!(about["project_name"].is_string());

    let (status, body) = get(&format!("{}/api/shared/{token}/events", server.base)).await;
    assert_eq!(status, 200);
    assert!(!body.contains(&sid), "the session's id stays private");
    let events: Vec<Value> = serde_json::from_str(&body).unwrap();
    assert!(events.iter().all(|e| e["session_id"] == token.as_str()));
    assert!(events
        .iter()
        .any(|e| e["type"] == "output" && e["chunk"] == "hello"));
    let (_, tail) = get(&format!(
        "{}/api/shared/{token}/events?limit=2",
        server.base
    ))
    .await;
    assert_eq!(serde_json::from_str::<Vec<Value>>(&tail).unwrap().len(), 2);
}

#[tokio::test]
async fn a_link_follows_the_session_live_and_only_that_session() {
    let server = server(vec![text("other"), text("live")]).await;
    let sid = server.session(json!({})).await;
    let other = server.session(json!({})).await;
    let token = server.share(&sid).await;
    let mut viewer = server.socket(&format!("/api/shared/{token}/ws")).await;
    let mut owner = server.socket("/ws").await;

    send(
        &mut owner,
        json!({ "type": "send_message", "session_id": other, "text": "elsewhere" }),
    )
    .await;
    until(&mut owner, &other, "turn_ended").await;
    send(
        &mut owner,
        json!({ "type": "send_message", "session_id": sid, "text": "go" }),
    )
    .await;

    let seen = until(&mut viewer, &token, "turn_ended").await;
    assert!(seen
        .iter()
        .any(|e| e["type"] == "output" && e["chunk"] == "live"));
    assert!(!seen
        .iter()
        .any(|e| e["type"] == "output" && e["chunk"] == "other"));
}

#[tokio::test]
async fn a_link_cannot_send_a_message_or_approve_a_command() {
    let server = server(vec![
        vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
            id: "t1".into(),
            name: "bash".into(),
            input: json!({ "command": "true" }),
        }])],
        text("done"),
    ])
    .await;
    let sid = server.session(json!({ "approval_mode": "ask" })).await;
    let token = server.share(&sid).await;
    let mut viewer = server.socket(&format!("/api/shared/{token}/ws")).await;

    // A message from the link starts nothing, whichever id it names.
    for to in [&sid, &token] {
        send(
            &mut viewer,
            json!({ "type": "send_message", "session_id": to, "text": "hi" }),
        )
        .await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(server.requests.load(Ordering::SeqCst), 0);

    let mut owner = server.socket("/ws").await;
    send(
        &mut owner,
        json!({ "type": "send_message", "session_id": sid, "text": "run it" }),
    )
    .await;
    until(&mut viewer, &token, "approval_requested").await;
    for to in [&sid, &token] {
        send(
            &mut viewer,
            json!({ "type": "answer_approval", "session_id": to, "call_id": "t1", "decision": "approve" }),
        )
        .await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        server.state.agent.is_running(&sid),
        "still waiting for approval"
    );
    assert_eq!(server.requests.load(Ordering::SeqCst), 1);

    // The owner's own answer still works.
    send(
        &mut owner,
        json!({ "type": "answer_approval", "session_id": sid, "call_id": "t1", "decision": "deny" }),
    )
    .await;
    let rest = until(&mut viewer, &token, "turn_ended").await;
    assert!(rest
        .iter()
        .any(|e| e["type"] == "approval_resolved" && e["decision"] == "deny"));
}

#[tokio::test]
async fn a_revoked_link_stops_working_and_closes_its_viewers() {
    let server = server(vec![]).await;
    let sid = server.session(json!({})).await;
    let token = server.share(&sid).await;
    let mut viewer = server.socket(&format!("/api/shared/{token}/ws")).await;

    let res = reqwest::Client::new()
        .delete(format!("{}/api/sessions/{sid}/share", server.base))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 204);

    assert_eq!(
        get(&format!("{}/api/shared/{token}", server.base)).await.0,
        404
    );
    assert_eq!(
        get(&format!("{}/api/shared/{token}/events", server.base))
            .await
            .0,
        404
    );
    let (_, shown) = get(&format!("{}/api/sessions/{sid}/share", server.base)).await;
    assert_eq!(shown, "null");
    // The open viewer is closed.
    let closed = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match viewer.next().await {
                Some(Ok(WsMessage::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            }
        }
    })
    .await;
    assert!(closed.is_ok(), "the viewer's socket stays open");
    // A new viewer is turned away.
    let url = format!(
        "ws{}/api/shared/{token}/ws",
        server.base.trim_start_matches("http")
    );
    assert!(connect_async(url).await.is_err());
    // A new link is a different one.
    assert_ne!(server.share(&sid).await, token);
}

#[tokio::test]
async fn an_unknown_link_shows_nothing() {
    let server = server(vec![]).await;
    assert_eq!(
        get(&format!("{}/api/shared/nope", server.base)).await.0,
        404
    );
    let (status, _) = post(
        &format!("{}/api/sessions/nope/share", server.base),
        json!({}),
    )
    .await;
    assert_eq!(status, 404);
}
