//! Previews (PRD §6.2 Workspace panel): a program a session's command
//! leaves running is known to be that session's, so the preview proxy can
//! show the port it listens on and refuse every other. The agent opens
//! the Preview tab on such a port itself with `preview_open`.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::{ToolBox, BASH, PREVIEW_OPEN},
    Agent,
};
use api_types::{ApprovalMode, SessionEnvelope, SessionEvent};
use serde_json::{json, Value};
use services::EventService;
use tokio::sync::{broadcast, mpsc};

#[derive(Default)]
struct FakeModel {
    replies: Mutex<VecDeque<Vec<ModelEvent>>>,
}

impl ModelClient for FakeModel {
    fn stream(&self, _request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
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

fn call(id: &str, name: &str, input: Value) -> Vec<ModelEvent> {
    vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
        id: id.into(),
        name: name.into(),
        input,
    }])]
}

fn project() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ig-preview-agent-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

async fn results(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Vec<String> {
    let mut out = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(20), rx.recv())
            .await
            .expect("timed out")
            .unwrap()
            .event;
        match event {
            SessionEvent::ToolResult { output, .. } => out.push(output),
            SessionEvent::TurnEnded { .. } => return out,
            _ => {}
        }
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_server_a_command_leaves_running_is_the_sessions() {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let start = format!(
        "echo \"session=$INGENIOUS_SESSION\"; \
         setsid python3 -m http.server {port} --bind 127.0.0.1 >/dev/null 2>&1 & echo $! > server.pid; sleep 0.5"
    );
    let model = Arc::new(FakeModel {
        replies: Mutex::new(
            vec![
                call("t1", BASH, json!({ "command": start })),
                vec![ModelEvent::TextDelta("started".into())],
            ]
            .into(),
        ),
    });
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::new(model, events);
    let root = project();
    agent.open_session("s1", ToolBox::new(&root));
    agent.set_approval_mode("s1", ApprovalMode::FullAuto);
    agent.send_message("s1", "serve it").unwrap();
    let outputs = results(&mut rx).await;
    assert!(outputs[0].starts_with("session=s1\n"), "{}", outputs[0]);

    let mut found = false;
    for _ in 0..100 {
        if agent.preview_allowed("s1", port) {
            found = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let other = agent.preview_allowed("s2", port);
    let pid = std::fs::read_to_string(root.join("server.pid")).unwrap();
    let _ = std::process::Command::new("kill").arg(pid.trim()).status();
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        found,
        "the server the command left running is the session's"
    );
    assert!(!other, "and no other session's");
}

/// Every event of one turn, up to its end.
async fn turn_events(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Vec<SessionEvent> {
    let mut out = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(30), rx.recv())
            .await
            .expect("timed out")
            .unwrap()
            .event;
        let end = matches!(event, SessionEvent::TurnEnded { .. });
        out.push(event);
        if end {
            return out;
        }
    }
}

fn tool_results(events: &[SessionEvent]) -> Vec<(String, bool, Option<Value>)> {
    events
        .iter()
        .filter_map(|event| match event {
            SessionEvent::ToolResult {
                output,
                is_error,
                meta,
                ..
            } => Some((output.clone(), *is_error, meta.clone())),
            _ => None,
        })
        .collect()
}

fn opened(events: &[SessionEvent]) -> Vec<(String, String, u16, String)> {
    events
        .iter()
        .filter_map(|event| match event {
            SessionEvent::PreviewOpened {
                session_id,
                call_id,
                port,
                path,
            } => Some((session_id.clone(), call_id.clone(), *port, path.clone())),
            _ => None,
        })
        .collect()
}

fn agent_with(replies: Vec<Vec<ModelEvent>>) -> (Agent, broadcast::Receiver<SessionEnvelope>) {
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies.into()),
    });
    let events = EventService::new();
    let rx = events.subscribe();
    (Agent::new(model, events), rx)
}

#[test]
fn the_agent_is_offered_preview_open() {
    let names: Vec<&str> = ToolBox::new(project())
        .specs()
        .iter()
        .map(|s| s.name)
        .collect();
    assert!(names.contains(&PREVIEW_OPEN), "{names:?}");
    assert!(
        !ToolBox::new(project()).read_only().allows(PREVIEW_OPEN),
        "a read-only turn keeps to reading"
    );
}

#[tokio::test]
async fn a_port_with_nothing_listening_is_a_clear_tool_error() {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let (agent, mut rx) = agent_with(vec![
        call("p1", PREVIEW_OPEN, json!({ "port": port })),
        vec![ModelEvent::TextDelta("no server".into())],
    ]);
    agent.open_session("s1", ToolBox::new(project()));
    agent.send_message("s1", "show it").unwrap();
    let events = turn_events(&mut rx).await;
    let results = tool_results(&events);
    assert_eq!(results.len(), 1);
    let (output, is_error, _) = &results[0];
    assert!(*is_error);
    assert!(
        output.starts_with(&format!("Nothing is listening on port {port}.")),
        "{output}"
    );
    assert!(opened(&events).is_empty(), "no tab opens on a closed port");
}

#[tokio::test]
async fn a_port_this_session_did_not_open_is_refused() {
    // Listening, but held by the test, not by a command of the session.
    let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = held.local_addr().unwrap().port();
    let (agent, mut rx) = agent_with(vec![
        call("p1", PREVIEW_OPEN, json!({ "port": port })),
        vec![ModelEvent::TextDelta("not ours".into())],
    ]);
    agent.open_session("s1", ToolBox::new(project()));
    agent.send_message("s1", "show it").unwrap();
    let events = turn_events(&mut rx).await;
    drop(held);
    let (output, is_error, _) = &tool_results(&events)[0];
    assert!(*is_error);
    assert!(
        output.contains("no program this session's commands started"),
        "{output}"
    );
    assert!(opened(&events).is_empty());
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn the_agent_opens_the_preview_of_a_server_it_started() {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    // A folder of its own: the other test removes the shared one.
    let root = std::env::temp_dir().join(format!("ig-preview-open-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let start = format!(
        "setsid python3 -m http.server {port} --bind 127.0.0.1 >/dev/null 2>&1 & echo $! > server.pid; sleep 0.5"
    );
    let (agent, mut rx) = agent_with(vec![
        call("t1", BASH, json!({ "command": start })),
        call("p1", PREVIEW_OPEN, json!({ "port": port, "path": "about" })),
        vec![ModelEvent::TextDelta("open".into())],
    ]);
    agent.open_session("s1", ToolBox::new(&root));
    agent.set_approval_mode("s1", ApprovalMode::FullAuto);
    agent.send_message("s1", "serve it").unwrap();
    let events = turn_events(&mut rx).await;
    let pid = std::fs::read_to_string(root.join("server.pid")).unwrap();
    let _ = std::process::Command::new("kill").arg(pid.trim()).status();
    let _ = std::fs::remove_dir_all(&root);

    let results = tool_results(&events);
    let (output, is_error, meta) = &results[1];
    assert!(!is_error, "{output}");
    assert_eq!(meta, &Some(json!({ "port": port, "path": "/about" })));
    assert_eq!(
        opened(&events),
        vec![("s1".into(), "p1".into(), port, "/about".into())],
        "the event names the session, call, port and page"
    );
    // It is published before the tool's result, so the tab is open when
    // the row shows.
    let event_at = events
        .iter()
        .position(|e| matches!(e, SessionEvent::PreviewOpened { .. }))
        .unwrap();
    let result_at = events
        .iter()
        .rposition(|e| matches!(e, SessionEvent::ToolResult { .. }))
        .unwrap();
    assert!(event_at < result_at);
}
