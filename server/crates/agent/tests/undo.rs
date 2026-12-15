//! Undoing the user's last message (PRD §6.1 Sessions and resume).

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use agent::{
    model::{ChatMessage, ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::ToolBox,
    Agent, AgentError, UndoRefusal,
};
use api_types::{SessionEnvelope, SessionEvent};
use services::{log::SessionLog, EventService};
use tokio::sync::{broadcast, mpsc};

/// Replays one scripted reply per request and records every request.
#[derive(Default)]
struct FakeModel {
    replies: Mutex<VecDeque<Vec<Result<ModelEvent, ModelError>>>>,
    requests: Mutex<Vec<ModelRequest>>,
}

impl FakeModel {
    fn replying(replies: Vec<Vec<Result<ModelEvent, ModelError>>>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into()),
            ..Self::default()
        })
    }

    fn last_request(&self) -> Vec<ChatMessage> {
        self.requests
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .messages
            .clone()
    }
}

impl ModelClient for FakeModel {
    fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        self.requests.lock().unwrap().push(request);
        let items = self.replies.lock().unwrap().pop_front().unwrap_or_default();
        let (tx, rx) = mpsc::channel(16);
        tokio::spawn(async move {
            for item in items {
                if tx.send(item).await.is_err() {
                    return;
                }
            }
        });
        rx
    }
}

fn reply(text: &str) -> Vec<Result<ModelEvent, ModelError>> {
    vec![Ok(ModelEvent::TextDelta(text.into()))]
}

fn calls(name: &str, input: serde_json::Value) -> Vec<Result<ModelEvent, ModelError>> {
    vec![Ok(ModelEvent::Message(vec![ContentBlock::ToolUse {
        id: "c1".into(),
        name: name.into(),
        input,
    }]))]
}

fn temp_dir(kind: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-undo-{kind}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// An agent on `model`, logging to `logs`, with session `s1` open in `root`.
fn start(
    model: Arc<FakeModel>,
    logs: &Path,
    root: &Path,
) -> (Agent, broadcast::Receiver<SessionEnvelope>) {
    let events = EventService::with_log(Arc::new(SessionLog::open(logs).unwrap()));
    let rx = events.subscribe();
    let agent = Agent::new(model, events);
    agent.open_session("s1", ToolBox::new(root));
    (agent, rx)
}

async fn next(rx: &mut broadcast::Receiver<SessionEnvelope>) -> SessionEvent {
    tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("timed out waiting for a session event")
        .unwrap()
        .event
}

async fn turn(agent: &Agent, rx: &mut broadcast::Receiver<SessionEnvelope>, text: &str) {
    agent.send_message("s1", text).unwrap();
    loop {
        if let SessionEvent::TurnEnded { .. } = next(rx).await {
            return;
        }
    }
}

fn refused(reason: UndoRefusal) -> Result<(), AgentError> {
    Err(AgentError::Undo(reason))
}

#[tokio::test]
async fn the_next_turn_starts_from_before_the_undone_message() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![reply("Hello"), reply("Wrong"), reply("Right")]);
    let (agent, mut rx) = start(model.clone(), &logs, &temp_dir("project"));
    turn(&agent, &mut rx, "hi").await;
    turn(&agent, &mut rx, "a message sent by mistake").await;

    agent.undo_last_message("s1").unwrap();
    assert!(matches!(
        next(&mut rx).await,
        SessionEvent::MessageUndone { session_id } if session_id == "s1"
    ));

    turn(&agent, &mut rx, "what I meant").await;
    assert_eq!(
        model.last_request(),
        vec![
            ChatMessage::user_text("hi"),
            ChatMessage::assistant_text("Hello"),
            ChatMessage::user_text("what I meant"),
        ]
    );
}

#[tokio::test]
async fn messages_are_undone_one_at_a_time_latest_first() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![reply("1"), reply("2"), reply("3")]);
    let (agent, mut rx) = start(model.clone(), &logs, &temp_dir("project"));
    turn(&agent, &mut rx, "one").await;
    turn(&agent, &mut rx, "two").await;
    agent.undo_last_message("s1").unwrap();
    agent.undo_last_message("s1").unwrap();
    assert_eq!(
        agent.undo_last_message("s1"),
        refused(UndoRefusal::NothingToUndo)
    );
    turn(&agent, &mut rx, "three").await;
    assert_eq!(model.last_request(), vec![ChatMessage::user_text("three")]);
}

#[tokio::test]
async fn a_message_the_agent_acted_on_cannot_be_undone() {
    let logs = temp_dir("logs");
    let root = temp_dir("project");
    let model = FakeModel::replying(vec![
        calls(
            "write",
            serde_json::json!({ "file_path": "a.txt", "content": "x" }),
        ),
        reply("Wrote a.txt"),
    ]);
    let (agent, mut rx) = start(model, &logs, &root);
    turn(&agent, &mut rx, "write a.txt").await;
    assert!(root.join("a.txt").exists());

    assert_eq!(agent.undo_last_message("s1"), refused(UndoRefusal::Acted));
    let refusal = agent.undo_last_message("s1").unwrap_err().to_string();
    assert!(refusal.contains("already acted"), "{refusal}");
}

#[tokio::test]
async fn a_turn_that_only_read_files_can_be_undone() {
    let logs = temp_dir("logs");
    let root = temp_dir("project");
    std::fs::write(root.join("a.txt"), "x").unwrap();
    let model = FakeModel::replying(vec![
        calls("read", serde_json::json!({ "file_path": "a.txt" })),
        reply("It says x"),
        reply("Fresh"),
    ]);
    let (agent, mut rx) = start(model.clone(), &logs, &root);
    turn(&agent, &mut rx, "read a.txt").await;
    agent.undo_last_message("s1").unwrap();
    turn(&agent, &mut rx, "hello").await;
    assert_eq!(model.last_request(), vec![ChatMessage::user_text("hello")]);
}

#[tokio::test]
async fn undoing_is_refused_while_a_turn_runs_or_with_nothing_sent() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![]);
    let (agent, _rx) = start(model, &logs, &temp_dir("project"));
    assert_eq!(
        agent.undo_last_message("s1"),
        refused(UndoRefusal::NothingToUndo)
    );
    assert_eq!(
        agent.undo_last_message("ghost"),
        Err(AgentError::UnknownSession)
    );

    // A reply that never ends keeps the turn running.
    let (tx, hold) = mpsc::channel::<Result<ModelEvent, ModelError>>(1);
    struct Held(Mutex<Option<mpsc::Receiver<Result<ModelEvent, ModelError>>>>);
    impl ModelClient for Held {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            self.0
                .lock()
                .unwrap()
                .take()
                .unwrap_or_else(|| mpsc::channel(1).1)
        }
    }
    let held = Agent::new(Arc::new(Held(Mutex::new(Some(hold)))), EventService::new());
    held.open_session("s1", ToolBox::new(temp_dir("project")));
    held.send_message("s1", "work").unwrap();
    assert_eq!(held.undo_last_message("s1"), refused(UndoRefusal::Running));
    drop(tx);
}

#[tokio::test]
async fn a_message_summarised_by_a_compaction_cannot_be_undone() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![reply("Hello"), reply("Greeted the user.")]);
    let (agent, mut rx) = start(model, &logs, &temp_dir("project"));
    turn(&agent, &mut rx, "hi").await;
    agent.compact("s1").await.unwrap();
    assert_eq!(
        agent.undo_last_message("s1"),
        refused(UndoRefusal::Compacted)
    );
}

#[tokio::test]
async fn a_failed_turn_s_message_is_undone_without_touching_earlier_ones() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![
        reply("Hello"),
        vec![Err(ModelError::Api {
            status: 500,
            message: "overloaded".into(),
        })],
        reply("Again"),
    ]);
    let (agent, mut rx) = start(model.clone(), &logs, &temp_dir("project"));
    turn(&agent, &mut rx, "hi").await;
    turn(&agent, &mut rx, "fails").await;
    agent.undo_last_message("s1").unwrap();
    turn(&agent, &mut rx, "next").await;
    assert_eq!(
        model.last_request(),
        vec![
            ChatMessage::user_text("hi"),
            ChatMessage::assistant_text("Hello"),
            ChatMessage::user_text("next"),
        ]
    );
}

#[tokio::test]
async fn an_undo_outlives_a_restart() {
    let logs = temp_dir("logs");
    let root = temp_dir("project");
    {
        let model = FakeModel::replying(vec![
            calls(
                "write",
                serde_json::json!({ "file_path": "a.txt", "content": "x" }),
            ),
            reply("Wrote a.txt"),
            reply("Hello"),
            reply("Wrong"),
        ]);
        let (agent, mut rx) = start(model, &logs, &root);
        turn(&agent, &mut rx, "write a.txt").await;
        turn(&agent, &mut rx, "hi").await;
        turn(&agent, &mut rx, "oops").await;
        agent.undo_last_message("s1").unwrap();
    }

    // A new agent on the same log, as after a restart.
    let model = FakeModel::replying(vec![reply("Hi again")]);
    let (agent, mut rx) = start(model.clone(), &logs, &root);
    turn(&agent, &mut rx, "more").await;
    let sent = model.last_request();
    let texts: Vec<_> = sent
        .iter()
        .flat_map(|m| m.content.iter())
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(!texts.contains(&"oops"), "{texts:?}");
    assert!(!texts.contains(&"Wrong"), "{texts:?}");
    assert_eq!(texts.last(), Some(&"more"));

    // "more" and "hi" can go; the write's message cannot.
    agent.undo_last_message("s1").unwrap();
    agent.undo_last_message("s1").unwrap();
    assert_eq!(agent.undo_last_message("s1"), refused(UndoRefusal::Acted));
}
