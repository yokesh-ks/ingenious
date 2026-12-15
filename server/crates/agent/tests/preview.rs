//! Previews (PRD §6.2 Workspace panel): a program a session's command
//! leaves running is known to be that session's, so the preview proxy can
//! show the port it listens on and refuse every other.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::{ToolBox, BASH},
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
