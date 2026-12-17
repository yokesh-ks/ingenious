//! The chat beside a scratchpad reads it and adds to it (#474).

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
    tools::{ToolBox, SCRATCHPAD_INSERT, SCRATCHPAD_READ},
    Agent,
};
use api_types::{SessionEnvelope, SessionEvent};
use services::{scratchpads, EventService};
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
        "ig-scratchpads-{}-{}",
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

#[tokio::test]
async fn the_side_chat_reads_the_scratchpad_and_adds_to_it() {
    let pool = db::connect(":memory:").await.unwrap();
    let root = temp_dir();
    let chat = db::create_chat_session(&pool, &root, "Chat", 1, None)
        .await
        .unwrap();
    let pad = scratchpads::create(&pool, Some("Trip"), Some("Day 1: Kyoto"), None)
        .await
        .unwrap();
    scratchpads::set_chat(&pool, &pad.id, &chat.id)
        .await
        .unwrap();
    let model = Arc::new(FakeModel {
        replies: Mutex::new(
            vec![
                vec![Ok(ModelEvent::Message(vec![ContentBlock::ToolUse {
                    id: "c1".into(),
                    name: SCRATCHPAD_READ.into(),
                    input: serde_json::json!({}),
                }]))],
                vec![Ok(ModelEvent::Message(vec![ContentBlock::ToolUse {
                    id: "c2".into(),
                    name: SCRATCHPAD_INSERT.into(),
                    input: serde_json::json!({ "text": "Day 2: Nara" }),
                }]))],
                vec![Ok(ModelEvent::TextDelta("Added day 2.".into()))],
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
        .with_scratchpads(scratchpads::Pads::new(pool.clone()));
    let choice = ModelChoice {
        provider: "p".into(),
        model: "m".into(),
        effort: None,
    };
    agent
        .open_session_with(
            &chat.id,
            ToolBox::for_chat(&root).with_scratchpad(),
            &choice,
        )
        .unwrap();
    agent.send_message(&chat.id, "Add day 2: Nara").unwrap();
    let events = turn(&mut rx).await;
    let results: Vec<String> = events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::ToolResult { output, .. } => Some(output.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(results.len(), 2, "{events:?}");
    assert!(
        results[0].contains("Scratchpad: Trip\n\nDay 1: Kyoto"),
        "{}",
        results[0]
    );
    let saved = scratchpads::get(&pool, &pad.id).await.unwrap();
    assert_eq!(saved.body, "Day 1: Kyoto\n\nDay 2: Nara");
    let versions = scratchpads::versions(&pool, &pad.id).await.unwrap();
    assert_eq!(versions[0].source, api_types::ScratchpadVersionSource::Chat);

    let requests = model.requests.lock().unwrap().clone();
    assert!(requests[0]
        .tools
        .iter()
        .any(|t| t.name == SCRATCHPAD_INSERT));
}

#[tokio::test]
async fn only_the_chat_beside_a_scratchpad_is_offered_its_tools() {
    let names: Vec<&str> = ToolBox::for_chat(temp_dir())
        .specs()
        .iter()
        .map(|s| s.name)
        .collect();
    assert!(!names.contains(&SCRATCHPAD_READ));
    assert!(!names.contains(&SCRATCHPAD_INSERT));
}
