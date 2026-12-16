use std::{
    collections::VecDeque,
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    Agent,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use services::{log::SessionLog, EventService};
use tokio::{net::TcpStream, sync::mpsc};
use tokio_tungstenite::{
    connect_async, tungstenite::Message as WsMessage, MaybeTlsStream, WebSocketStream,
};

use super::*;

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// The program [`ssh_program`] runs instead of `ssh`.
pub(super) static FAKE_SSH: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// A stand-in for `ssh -N -L 127.0.0.1:LOCAL:127.0.0.1:REMOTE ... -- host`
/// that forwards the local port to the "remote" port on this machine.
const FAKE_SSH_SCRIPT: &str = r#"#!/usr/bin/env python3
import asyncio, sys
args = sys.argv[1:]
spec = args[args.index("-L") + 1].split(":")
local, remote = int(spec[1]), int(spec[3])
assert args[-2] == "--"
async def pipe(r, w):
    try:
        while data := await r.read(65536):
            w.write(data)
            await w.drain()
    finally:
        w.close()
async def handle(r, w):
    rr, rw = await asyncio.open_connection("127.0.0.1", remote)
    await asyncio.gather(pipe(r, rw), pipe(rr, w), return_exceptions=True)
async def main():
    server = await asyncio.start_server(handle, "127.0.0.1", local)
    async with server:
        await server.serve_forever()
asyncio.run(main())
"#;

/// Plays one scripted reply per request and counts the requests.
struct Scripted {
    replies: Mutex<VecDeque<Vec<ModelEvent>>>,
    requests: Arc<AtomicUsize>,
}

impl Scripted {
    fn new(replies: Vec<Vec<ModelEvent>>) -> (Arc<Self>, Arc<AtomicUsize>) {
        let requests = Arc::new(AtomicUsize::new(0));
        let model = Arc::new(Self {
            replies: Mutex::new(replies.into()),
            requests: requests.clone(),
        });
        (model, requests)
    }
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

fn text(chunk: &str) -> Vec<ModelEvent> {
    vec![ModelEvent::TextDelta(chunk.into())]
}

/// A new temp folder holding a project folder (`repo`) and a log folder.
fn folders() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-remote-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(dir.join("repo/.git")).unwrap();
    dir.canonicalize().unwrap()
}

/// A server with its own database and session logs, as on one machine.
/// Returns its address and the project folder it can open.
async fn server(model: Arc<dyn ModelClient>) -> (String, PathBuf, Arc<AppState>) {
    let dir = folders();
    let log = SessionLog::open(dir.join("logs")).unwrap();
    let events = EventService::with_log(Arc::new(log));
    let state = Arc::new(AppState {
        db: db::connect(":memory:").await.unwrap(),
        agent: Agent::new(model, events.clone()),
        events,
        terminals: Default::default(),
        settings: Default::default(),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = crate::routes::router().with_state(state.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}"), dir.join("repo"), state)
}

async fn post_json(url: &str, body: Value) -> (reqwest::StatusCode, Value) {
    let res = reqwest::Client::new()
        .post(url)
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = res.status();
    (status, res.json().await.unwrap_or(Value::Null))
}

async fn put_json(url: &str, body: Value) -> (reqwest::StatusCode, Value) {
    let res = reqwest::Client::new()
        .put(url)
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = res.status();
    (status, res.json().await.unwrap_or(Value::Null))
}

async fn get_json(url: &str) -> Value {
    reqwest::get(url).await.unwrap().json().await.unwrap()
}

/// Opens `repo` on the local server and points it at `target`, returning
/// the project's id.
async fn remote_project(local: &str, repo: &PathBuf, target: &str, path: &PathBuf) -> String {
    let (_, project) = post_json(&format!("{local}/api/projects"), json!({ "path": repo })).await;
    let id = project["id"].as_str().unwrap().to_string();
    let (status, body) = put_json(
        &format!("{local}/api/projects/{id}/remote"),
        json!({ "target": target, "server_port": 3000, "path": path }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    id
}

async fn browser(base: &str) -> Ws {
    let (ws, _) = connect_async(format!("ws{}/ws", base.trim_start_matches("http")))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    ws
}

async fn send(ws: &mut Ws, value: Value) {
    ws.send(WsMessage::text(value.to_string())).await.unwrap();
}

/// The next event of `session` that the browser receives.
async fn next_event(ws: &mut Ws, session: &str) -> Value {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("timed out waiting for an event")
            .unwrap()
            .unwrap();
        if let WsMessage::Text(text) = msg {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value["session_id"] == session {
                return value;
            }
        }
    }
}

async fn until(ws: &mut Ws, session: &str, kind: &str) -> Vec<Value> {
    let mut seen = Vec::new();
    loop {
        let event = next_event(ws, session).await;
        let done = event["type"] == kind;
        seen.push(event);
        if done {
            return seen;
        }
    }
}

#[test]
fn targets_are_ssh_destinations_or_http_addresses() {
    assert_eq!(
        parse_target("me@box.lan").unwrap(),
        Target::Ssh {
            destination: "me@box.lan".into(),
            port: None
        }
    );
    assert_eq!(
        parse_target("me@box:2222").unwrap(),
        Target::Ssh {
            destination: "me@box".into(),
            port: Some(2222)
        }
    );
    assert_eq!(
        parse_target("http://127.0.0.1:4000/").unwrap(),
        Target::Url("http://127.0.0.1:4000".into())
    );
    for bad in [
        "",
        "-oProxyCommand=touch /tmp/x",
        "me@box; rm -rf /",
        "me box",
        "ftp://box",
        "https://box",
        "me@box:ssh",
        "me@",
        "http://",
    ] {
        assert!(parse_target(bad).is_err(), "{bad:?} was accepted");
    }
}

#[test]
fn the_tunnel_forwards_a_local_port_and_never_takes_the_host_as_an_option() {
    let args = ssh_args("me@box", Some(2222), 5555, 3000);
    assert!(args
        .windows(2)
        .any(|w| w == ["-L", "127.0.0.1:5555:127.0.0.1:3000"]));
    assert!(args.windows(2).any(|w| w == ["-p", "2222"]));
    assert!(args.contains(&"BatchMode=yes".to_string()));
    assert_eq!(&args[args.len() - 2..], ["--", "me@box"]);
}

#[tokio::test]
async fn a_tunnel_that_cannot_open_says_why() {
    let err = open_tunnel("ig-no-such-ssh-program", "me@box", None, 3000)
        .await
        .unwrap_err();
    assert!(err.contains("cannot start"), "{err}");
    let err = open_tunnel("false", "me@box", None, 3000)
        .await
        .unwrap_err();
    assert!(err.contains("before the tunnel opened"), "{err}");
}

#[tokio::test]
async fn a_bad_remote_is_refused() {
    let (local, repo, _) = server(Scripted::new(vec![]).0).await;
    let (_, project) = post_json(&format!("{local}/api/projects"), json!({ "path": repo })).await;
    let id = project["id"].as_str().unwrap();
    let url = format!("{local}/api/projects/{id}/remote");
    for body in [
        json!({ "target": "-oProxyCommand=x", "server_port": 3000, "path": "/srv" }),
        json!({ "target": "me@box", "server_port": 3000, "path": " " }),
        json!({ "target": "me@box", "server_port": 0, "path": "/srv" }),
    ] {
        assert_eq!(put_json(&url, body).await.0, 400);
    }
    assert_eq!(get_json(&url).await, Value::Null);
}

#[tokio::test]
async fn a_session_in_a_remote_project_runs_on_the_other_machine() {
    let (remote_model, remote_requests) = Scripted::new(vec![text("hello from there")]);
    let (remote, remote_repo, remote_state) = server(remote_model).await;
    let (local_model, local_requests) = Scripted::new(vec![text("hello from here")]);
    let (local, repo, _) = server(local_model).await;
    let pid = remote_project(&local, &repo, &remote, &remote_repo).await;
    let check = post_json(
        &format!("{local}/api/projects/{pid}/remote/check"),
        json!({}),
    )
    .await;
    assert_eq!(check.1, json!({ "reachable": true, "error": null }));

    let (status, session) =
        post_json(&format!("{local}/api/projects/{pid}/sessions"), json!({})).await;
    assert_eq!(status, 200, "{session}");
    let sid = session["id"].as_str().unwrap();
    let info = get_json(&format!("{local}/api/sessions/{sid}/remote")).await;
    assert_eq!(info["target"], remote.as_str());
    let rid = info["remote_session_id"].as_str().unwrap();
    // The session exists on the other machine, in its copy of the project.
    let theirs = get_json(&format!("{remote}/api/sessions/{rid}/events")).await;
    assert_eq!(theirs[0]["type"], "session_started");
    assert_eq!(theirs[0]["cwd"], remote_repo.to_string_lossy().as_ref());

    let mut ws = browser(&local).await;
    send(
        &mut ws,
        json!({ "type": "send_message", "session_id": sid, "text": "hi" }),
    )
    .await;
    let events = until(&mut ws, sid, "turn_ended").await;

    // The browser saw the remote turn, addressed to its own session.
    assert!(events.iter().any(|e| e["type"] == "turn_started"));
    assert!(events
        .iter()
        .any(|e| e["type"] == "output" && e["chunk"] == "hello from there"));
    assert_eq!(remote_requests.load(Ordering::SeqCst), 1);
    assert_eq!(local_requests.load(Ordering::SeqCst), 0);
    assert!(!remote_state.agent.is_running(rid));
    // The session's view loads the same events, including how it started.
    let mine = get_json(&format!("{local}/api/sessions/{sid}/events")).await;
    let kinds: Vec<_> = mine
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["type"])
        .collect();
    assert_eq!(kinds.first().unwrap().as_str(), Some("session_started"));
    assert!(kinds.iter().any(|k| k.as_str() == Some("turn_ended")));
    // The first message names the session here too.
    let listed = get_json(&format!("{local}/api/projects/{pid}/sessions")).await;
    assert_eq!(listed[0]["title"], "hi");
}

#[tokio::test]
async fn a_remote_command_is_approved_from_this_machine() {
    let (remote_model, _) = Scripted::new(vec![
        vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
            id: "t1".into(),
            name: "bash".into(),
            input: json!({ "command": "true" }),
        }])],
        text("done"),
    ]);
    let (remote, remote_repo, _) = server(remote_model).await;
    let (local, repo, _) = server(Scripted::new(vec![]).0).await;
    let pid = remote_project(&local, &repo, &remote, &remote_repo).await;
    let (_, session) = post_json(
        &format!("{local}/api/projects/{pid}/sessions"),
        json!({ "approval_mode": "ask" }),
    )
    .await;
    let sid = session["id"].as_str().unwrap();
    assert_eq!(session["approval_mode"], "ask");

    let mut ws = browser(&local).await;
    send(
        &mut ws,
        json!({ "type": "send_message", "session_id": sid, "text": "run it" }),
    )
    .await;
    until(&mut ws, sid, "approval_requested").await;
    send(
        &mut ws,
        json!({ "type": "answer_approval", "session_id": sid, "call_id": "t1", "decision": "approve" }),
    )
    .await;
    let rest = until(&mut ws, sid, "turn_ended").await;

    assert!(rest
        .iter()
        .any(|e| e["type"] == "approval_resolved" && e["decision"] == "approve"));
    assert!(rest
        .iter()
        .any(|e| e["type"] == "tool_result" && e["exit_code"] == 0));
    assert_eq!(rest.last().unwrap()["reason"]["kind"], "completed");
}

#[tokio::test]
async fn an_unreachable_machine_is_reported_and_the_session_runs_here() {
    // A port nothing listens on.
    let closed = {
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap().port()
    };
    let target = format!("http://127.0.0.1:{closed}");
    let (local_model, local_requests) = Scripted::new(vec![text("hello from here")]);
    let (local, repo, _) = server(local_model).await;
    let pid = remote_project(&local, &repo, &target, &PathBuf::from("/srv/p")).await;

    let check = post_json(
        &format!("{local}/api/projects/{pid}/remote/check"),
        json!({}),
    )
    .await;
    assert_eq!(check.1["reachable"], false);
    assert!(check.1["error"]
        .as_str()
        .unwrap()
        .contains("no Ingenious server answers"));

    let (status, session) =
        post_json(&format!("{local}/api/projects/{pid}/sessions"), json!({})).await;
    assert_eq!(status, 200, "{session}");
    let sid = session["id"].as_str().unwrap();
    assert_eq!(
        get_json(&format!("{local}/api/sessions/{sid}/remote")).await,
        Value::Null
    );
    let events = get_json(&format!("{local}/api/sessions/{sid}/events")).await;
    let notice = events
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["type"] == "error")
        .expect("the unreachable machine is reported");
    assert!(notice["message"]
        .as_str()
        .unwrap()
        .contains("runs on this machine instead"));

    let mut ws = browser(&local).await;
    send(
        &mut ws,
        json!({ "type": "send_message", "session_id": sid, "text": "hi" }),
    )
    .await;
    let events = until(&mut ws, sid, "turn_ended").await;
    assert!(events
        .iter()
        .any(|e| e["type"] == "output" && e["chunk"] == "hello from here"));
    assert_eq!(local_requests.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_message_to_a_machine_that_went_away_is_reported() {
    let (local, repo, state) = server(Scripted::new(vec![]).0).await;
    let (_, project) = post_json(&format!("{local}/api/projects"), json!({ "path": repo })).await;
    let pid = project["id"].as_str().unwrap();
    let (session, _) = services::projects::create_session(&state.db, pid, None)
        .await
        .unwrap();
    let closed = {
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap().port()
    };
    db::remote::set_remote_session(
        &state.db,
        &RemoteSessionRow {
            session_id: session.id.clone(),
            target: format!("http://127.0.0.1:{closed}"),
            server_port: 3000,
            remote_session_id: "gone".into(),
            last_seq: 0,
        },
    )
    .await
    .unwrap();

    let mut ws = browser(&local).await;
    send(
        &mut ws,
        json!({ "type": "send_message", "session_id": session.id, "text": "hi" }),
    )
    .await;
    let event = next_event(&mut ws, &session.id).await;
    assert_eq!(event["type"], "error");
    assert!(event["message"]
        .as_str()
        .unwrap()
        .contains("Nothing was sent"));
    // The server keeps serving.
    assert!(reqwest::get(format!("{local}/api/projects"))
        .await
        .unwrap()
        .status()
        .is_success());
}

#[tokio::test]
async fn a_session_runs_on_a_machine_reached_over_ssh() {
    let script = folders().join("fake-ssh");
    fs::write(&script, FAKE_SSH_SCRIPT).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    FAKE_SSH.set(script.to_string_lossy().into_owned()).unwrap();
    let (remote_model, remote_requests) = Scripted::new(vec![text("over ssh")]);
    let (remote, remote_repo, _) = server(remote_model).await;
    let remote_port: u16 = remote.rsplit(':').next().unwrap().parse().unwrap();
    let (local, repo, _) = server(Scripted::new(vec![]).0).await;
    let (_, project) = post_json(&format!("{local}/api/projects"), json!({ "path": repo })).await;
    let pid = project["id"].as_str().unwrap();
    let (status, _) = put_json(
        &format!("{local}/api/projects/{pid}/remote"),
        json!({ "target": "me@build-box", "server_port": remote_port, "path": remote_repo }),
    )
    .await;
    assert_eq!(status, 200);

    let (status, session) =
        post_json(&format!("{local}/api/projects/{pid}/sessions"), json!({})).await;
    assert_eq!(status, 200, "{session}");
    let sid = session["id"].as_str().unwrap();
    assert_eq!(
        get_json(&format!("{local}/api/sessions/{sid}/remote")).await["target"],
        "me@build-box"
    );
    let mut ws = browser(&local).await;
    send(
        &mut ws,
        json!({ "type": "send_message", "session_id": sid, "text": "hi" }),
    )
    .await;
    let events = until(&mut ws, sid, "turn_ended").await;
    assert!(events
        .iter()
        .any(|e| e["type"] == "output" && e["chunk"] == "over ssh"));
    assert_eq!(remote_requests.load(Ordering::SeqCst), 1);
    // Closing the tunnel stops its program.
    close_tunnels().await;
}

/// Replies "local reply" and keeps each request's conversation as text.
#[derive(Default)]
struct Recording(Mutex<Vec<String>>);

impl ModelClient for Recording {
    fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        self.0
            .lock()
            .unwrap()
            .push(format!("{:?}", request.messages));
        let (tx, rx) = mpsc::channel(1);
        tokio::spawn(async move {
            let _ = tx
                .send(Ok(ModelEvent::TextDelta("local reply".into())))
                .await;
        });
        rx
    }
}

/// The parts of a session's events its view shows, without their numbers.
async fn history(local: &str, sid: &str) -> Vec<Value> {
    get_json(&format!("{local}/api/sessions/{sid}/events"))
        .await
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] != "error")
        .map(|e| {
            let mut e = e.clone();
            let fields = e.as_object_mut().unwrap();
            fields.remove("seq");
            fields.remove("ts");
            e
        })
        .collect()
}

/// Runs one turn ("first" → "one") of a remote session, and waits until
/// this server keeps a copy of its log.
async fn ran_remotely() -> (String, String, Arc<AppState>, Arc<Recording>, String) {
    let (remote_model, _) = Scripted::new(vec![text("one")]);
    let (remote, remote_repo, _) = server(remote_model).await;
    let recording = Arc::new(Recording::default());
    let (local, repo, state) = server(recording.clone()).await;
    let pid = remote_project(&local, &repo, &remote, &remote_repo).await;
    let (_, session) = post_json(&format!("{local}/api/projects/{pid}/sessions"), json!({})).await;
    let sid = session["id"].as_str().unwrap().to_string();
    let mut ws = browser(&local).await;
    send(
        &mut ws,
        json!({ "type": "send_message", "session_id": sid, "text": "first" }),
    )
    .await;
    until(&mut ws, &sid, "turn_ended").await;
    let log = state.events.log().unwrap().clone();
    for _ in 0..100 {
        if log.copy(&sid).unwrap().is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    (local, sid, state, recording, remote)
}

#[tokio::test]
async fn a_remote_session_s_log_is_kept_here() {
    let (_, sid, state, _, _) = ran_remotely().await;
    let copy = state
        .events
        .log()
        .unwrap()
        .copy(&sid)
        .unwrap()
        .expect("a copy of the remote log is kept");
    let conversation = format!("{copy:?}");
    assert!(conversation.contains("first") && conversation.contains("one"));
    assert!(copy
        .iter()
        .any(|r| matches!(r, services::log::LogRecord::Message { .. })));
}

#[tokio::test]
async fn a_remote_session_resumes_here_with_the_same_history() {
    let (local, sid, _, recording, _) = ran_remotely().await;
    let before = history(&local, &sid).await;

    let (status, session) = post_json(
        &format!("{local}/api/sessions/{sid}/resume-here"),
        json!({}),
    )
    .await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["id"], sid.as_str());
    assert_eq!(
        get_json(&format!("{local}/api/sessions/{sid}/remote")).await,
        Value::Null
    );
    assert_eq!(history(&local, &sid).await, before);

    // The next message runs here, with the conversation it had there.
    let mut ws = browser(&local).await;
    send(
        &mut ws,
        json!({ "type": "send_message", "session_id": sid, "text": "second" }),
    )
    .await;
    let events = until(&mut ws, &sid, "turn_ended").await;
    assert!(events
        .iter()
        .any(|e| e["type"] == "output" && e["chunk"] == "local reply"));
    let requests = recording.0.lock().unwrap().clone();
    assert_eq!(requests.len(), 1);
    for said in ["first", "one", "second"] {
        assert!(
            requests[0].contains(said),
            "{said} missing: {}",
            requests[0]
        );
    }
    // Resumed once; it runs here now.
    let (status, _) = post_json(
        &format!("{local}/api/sessions/{sid}/resume-here"),
        json!({}),
    )
    .await;
    assert_eq!(status, 409);
}

#[tokio::test]
async fn a_session_resumes_from_the_kept_copy_once_its_machine_is_gone() {
    let (local, sid, state, recording, _) = ran_remotely().await;
    let before = history(&local, &sid).await;
    forget(&sid);
    let closed = {
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap().port()
    };
    let mut row = db::remote::remote_session(&state.db, &sid)
        .await
        .unwrap()
        .unwrap();
    row.target = format!("http://127.0.0.1:{closed}");
    db::remote::set_remote_session(&state.db, &row)
        .await
        .unwrap();

    let (status, body) = post_json(
        &format!("{local}/api/sessions/{sid}/resume-here"),
        json!({}),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(history(&local, &sid).await, before);

    let mut ws = browser(&local).await;
    send(
        &mut ws,
        json!({ "type": "send_message", "session_id": sid, "text": "second" }),
    )
    .await;
    until(&mut ws, &sid, "turn_ended").await;
    assert!(recording.0.lock().unwrap()[0].contains("first"));
}

#[tokio::test]
async fn a_session_with_no_kept_log_and_no_machine_cannot_resume() {
    let (local, repo, state) = server(Scripted::new(vec![]).0).await;
    let (_, project) = post_json(&format!("{local}/api/projects"), json!({ "path": repo })).await;
    let pid = project["id"].as_str().unwrap();
    let (session, _) = services::projects::create_session(&state.db, pid, None)
        .await
        .unwrap();
    let closed = {
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap().port()
    };
    db::remote::set_remote_session(
        &state.db,
        &RemoteSessionRow {
            session_id: session.id.clone(),
            target: format!("http://127.0.0.1:{closed}"),
            server_port: 3000,
            remote_session_id: "gone".into(),
            last_seq: 0,
        },
    )
    .await
    .unwrap();

    let (status, body) = post_json(
        &format!("{local}/api/sessions/{}/resume-here", session.id),
        json!({}),
    )
    .await;
    assert_eq!(status, 502);
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("no copy of its log is kept"));
    assert!(remote_row(&state, &session.id).await.is_some());
}
