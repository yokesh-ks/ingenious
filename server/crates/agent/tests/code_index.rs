//! The agent looks symbols up in the code index and, before it first edits
//! a file many others import, shows what depends on it (#510).

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::{ToolBox, CODE_SEARCH, DEPENDENTS, EDIT},
    Agent,
};
use api_types::{ApprovalMode, SessionEnvelope, SessionEvent};
use serde_json::{json, Value};
use services::{code_index::Index, EventService};
use tokio::sync::{broadcast, mpsc};

#[derive(Default)]
struct FakeModel {
    replies: Mutex<VecDeque<Vec<ModelEvent>>>,
}

impl ModelClient for FakeModel {
    fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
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

fn temp_dir(kind: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-code-{kind}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// A project whose `src/lib.rs` is imported by three other files.
fn project() -> PathBuf {
    let dir = temp_dir("project");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/lib.rs"), "pub fn start() {}\n").unwrap();
    for name in ["a", "b", "c"] {
        std::fs::write(dir.join(format!("src/{name}.rs")), "use crate::start;\n").unwrap();
    }
    dir
}

/// A rules folder whose impact threshold is `threshold`.
fn rules(threshold: u32) -> PathBuf {
    let dir = temp_dir("rules");
    std::fs::write(
        dir.join("rules.json"),
        format!(r#"{{"impact_threshold": {threshold}}}"#),
    )
    .unwrap();
    dir
}

fn call(id: &str, name: &str, input: Value) -> Vec<ModelEvent> {
    vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
        id: id.into(),
        name: name.into(),
        input,
    }])]
}

fn edit() -> Value {
    json!({"file_path": "src/lib.rs", "old_string": "start", "new_string": "begin"})
}

async fn turn(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Vec<SessionEvent> {
    let mut out = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), rx.recv())
            .await
            .expect("timed out waiting for a session event")
            .unwrap()
            .event;
        let end = matches!(event, SessionEvent::TurnEnded { .. });
        out.push(event);
        if end {
            return out;
        }
    }
}

fn results(events: &[SessionEvent]) -> Vec<(String, Option<Value>)> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::ToolResult { output, meta, .. } => Some((output.clone(), meta.clone())),
            _ => None,
        })
        .collect()
}

async fn start(
    replies: Vec<Vec<ModelEvent>>,
    threshold: u32,
) -> (Agent, broadcast::Receiver<SessionEnvelope>, PathBuf) {
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies.into()),
    });
    let events = EventService::new();
    let rx = events.subscribe();
    let pool = db::connect(":memory:").await.unwrap();
    let agent = Agent::new(model, events)
        .with_code_index(Index::new(pool))
        .with_user_rules(rules(threshold));
    let root = project();
    agent.open_session("s1", ToolBox::new(&root));
    agent.set_approval_mode("s1", ApprovalMode::FullAuto);
    (agent, rx, root)
}

#[tokio::test]
async fn symbols_and_importers_are_looked_up() {
    let (agent, mut rx, root) = start(
        vec![
            call("c1", CODE_SEARCH, json!({"query": "start"})),
            call("c2", DEPENDENTS, json!({"target": "start"})),
            vec![ModelEvent::TextDelta("Three files use it.".into())],
        ],
        10,
    )
    .await;
    agent.send_message("s1", "Who uses start?").unwrap();
    let done = results(&turn(&mut rx).await);
    assert!(
        done[0].0.contains("src/lib.rs:1 function start"),
        "{done:?}"
    );
    assert!(
        done[1].0.starts_with("3 file(s) import src/lib.rs"),
        "{done:?}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn a_widely_imported_file_shows_its_impact_before_the_first_edit() {
    let (agent, mut rx, root) = start(
        vec![
            call("c1", EDIT, edit()),
            call("c2", EDIT, edit()),
            vec![ModelEvent::TextDelta("Renamed.".into())],
        ],
        2,
    )
    .await;
    agent.send_message("s1", "Rename start").unwrap();
    let done = results(&turn(&mut rx).await);
    let (first, meta) = &done[0];
    assert!(
        first.starts_with("Not changed yet: src/lib.rs is imported by 3 files"),
        "{first}"
    );
    let impact = &meta.as_ref().unwrap()["impact"];
    assert_eq!(impact["count"], 3);
    assert_eq!(impact["threshold"], 2);
    assert_eq!(impact["dependents"][0]["path"], "src/a.rs");
    // The second call makes the change.
    assert!(
        done[1].1.as_ref().unwrap().get("impact").is_none(),
        "{done:?}"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("src/lib.rs")).unwrap(),
        "pub fn begin() {}\n"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn under_the_threshold_the_edit_goes_straight_through() {
    let (agent, mut rx, root) = start(
        vec![
            call("c1", EDIT, edit()),
            vec![ModelEvent::TextDelta("Renamed.".into())],
        ],
        3,
    )
    .await;
    agent.send_message("s1", "Rename start").unwrap();
    let done = results(&turn(&mut rx).await);
    assert!(!done[0].0.starts_with("Not changed yet"), "{done:?}");
    assert_eq!(
        std::fs::read_to_string(root.join("src/lib.rs")).unwrap(),
        "pub fn begin() {}\n"
    );
    std::fs::remove_dir_all(root).unwrap();
}
