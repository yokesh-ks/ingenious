//! The agent keeps notes between sessions and is reminded to (#508).

use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    providers::{ModelChoice, ModelInfo, ModelProvider, Providers},
    tools::{ToolBox, MEMORY_READ, MEMORY_SAVE},
    Agent,
};
use api_types::{SessionEnvelope, SessionEvent};
use services::{agent_memory, EventService};
use tokio::sync::{broadcast, mpsc};

#[derive(Default)]
struct FakeModel {
    replies: Mutex<VecDeque<Vec<Result<ModelEvent, ModelError>>>>,
    requests: Mutex<Vec<ModelRequest>>,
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

struct Provider(Arc<FakeModel>);

impl ModelProvider for Provider {
    fn id(&self) -> &str {
        "p"
    }
    fn name(&self) -> &str {
        "P"
    }
    fn models(&self) -> Vec<ModelInfo> {
        vec![ModelInfo {
            id: "m".into(),
            name: "M".into(),
            efforts: Vec::new(),
            details: Default::default(),
        }]
    }
    fn client(&self, _: &str) -> Arc<dyn ModelClient> {
        self.0.clone()
    }
}

fn temp_dir() -> std::path::PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-memory-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The events until the turn ends.
async fn turn(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Vec<SessionEvent> {
    let mut out = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), rx.recv())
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

fn call(id: &str, name: &str, input: serde_json::Value) -> Vec<Result<ModelEvent, ModelError>> {
    vec![Ok(ModelEvent::Message(vec![ContentBlock::ToolUse {
        id: id.into(),
        name: name.into(),
        input,
    }]))]
}

fn choice() -> ModelChoice {
    ModelChoice {
        provider: "p".into(),
        model: "m".into(),
        effort: None,
    }
}

fn results(events: &[SessionEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::ToolResult { output, .. } => Some(output.clone()),
            _ => None,
        })
        .collect()
}

fn nudged(request: &ModelRequest) -> bool {
    request.messages.last().is_some_and(|m| {
        m.content
            .iter()
            .any(|b| matches!(b, ContentBlock::Text { text } if text.contains("memory_save")))
    })
}

#[tokio::test]
async fn a_later_session_reads_what_an_earlier_one_saved() {
    let pool = db::connect(":memory:").await.unwrap();
    let root = temp_dir();
    let model = Arc::new(FakeModel {
        replies: Mutex::new(
            vec![
                call(
                    "c1",
                    MEMORY_SAVE,
                    serde_json::json!({"text": "Prefers pnpm over npm"}),
                ),
                vec![Ok(ModelEvent::TextDelta("Noted.".into()))],
                call("c2", MEMORY_READ, serde_json::json!({"query": "pnpm"})),
                vec![Ok(ModelEvent::TextDelta("You prefer pnpm.".into()))],
            ]
            .into(),
        ),
        ..FakeModel::default()
    });
    let mut providers = Providers::new();
    providers.register(Arc::new(Provider(model.clone())));
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::with_providers(providers, events)
        .with_memories(agent_memory::Memories::new(pool.clone()));

    let first = db::create_chat_session(&pool, &root, "One", 1, None)
        .await
        .unwrap();
    agent
        .open_session_with(&first.id, ToolBox::for_chat(&root), &choice())
        .unwrap();
    agent.send_message(&first.id, "I use pnpm").unwrap();
    let saved = results(&turn(&mut rx).await);
    assert!(saved[0].starts_with("Saved memory "), "{saved:?}");

    let second = db::create_chat_session(&pool, &root, "Two", 2, None)
        .await
        .unwrap();
    agent
        .open_session_with(&second.id, ToolBox::for_chat(&root), &choice())
        .unwrap();
    agent
        .send_message(&second.id, "Which package manager?")
        .unwrap();
    let read = results(&turn(&mut rx).await);
    assert!(read[0].contains("Prefers pnpm over npm"), "{read:?}");

    let kept = agent_memory::list(&pool, 90, services::projects::now_ms())
        .await
        .unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].session_id.as_deref(), Some(first.id.as_str()));
    let requests = model.requests.lock().unwrap().clone();
    assert!(requests[0].tools.iter().any(|t| t.name == MEMORY_SAVE));
    assert!(!requests.iter().any(nudged));
}

#[tokio::test]
async fn a_long_session_is_reminded_to_save_what_it_learned() {
    let pool = db::connect(":memory:").await.unwrap();
    let root = temp_dir();
    let every = agent_memory::NUDGE_EVERY;
    let mut replies: VecDeque<_> = (0..every)
        .map(|i| call(&format!("c{i}"), MEMORY_READ, serde_json::json!({})))
        .collect();
    replies.push_back(vec![Ok(ModelEvent::TextDelta("Done.".into()))]);
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies),
        ..FakeModel::default()
    });
    let mut providers = Providers::new();
    providers.register(Arc::new(Provider(model.clone())));
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::with_providers(providers, events)
        .with_memories(agent_memory::Memories::new(pool.clone()))
        .with_user_rules(temp_dir());
    let chat = db::create_chat_session(&pool, &root, "Long", 1, None)
        .await
        .unwrap();
    agent
        .open_session_with(&chat.id, ToolBox::for_chat(&root), &choice())
        .unwrap();
    agent.send_message(&chat.id, "Work for a while").unwrap();
    turn(&mut rx).await;
    let requests = model.requests.lock().unwrap().clone();
    assert_eq!(requests.len(), every + 1);
    let reminded: Vec<usize> = (0..requests.len())
        .filter(|&i| nudged(&requests[i]))
        .collect();
    assert_eq!(reminded, [every]);
}

#[tokio::test]
async fn no_reminder_when_the_user_turned_nudges_off() {
    let pool = db::connect(":memory:").await.unwrap();
    let root = temp_dir();
    let rules = temp_dir();
    std::fs::write(rules.join("rules.json"), r#"{"memory_nudges": false}"#).unwrap();
    let every = agent_memory::NUDGE_EVERY;
    let mut replies: VecDeque<_> = (0..every)
        .map(|i| call(&format!("c{i}"), MEMORY_READ, serde_json::json!({})))
        .collect();
    replies.push_back(vec![Ok(ModelEvent::TextDelta("Done.".into()))]);
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies),
        ..FakeModel::default()
    });
    let mut providers = Providers::new();
    providers.register(Arc::new(Provider(model.clone())));
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::with_providers(providers, events)
        .with_memories(agent_memory::Memories::new(pool.clone()))
        .with_user_rules(rules);
    let chat = db::create_chat_session(&pool, &root, "Long", 1, None)
        .await
        .unwrap();
    agent
        .open_session_with(&chat.id, ToolBox::for_chat(&root), &choice())
        .unwrap();
    agent.send_message(&chat.id, "Work for a while").unwrap();
    turn(&mut rx).await;
    let requests = model.requests.lock().unwrap().clone();
    assert!(!requests.iter().any(nudged));
}
