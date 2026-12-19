//! Questions about documents attached to a chat (#472).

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
    tools::{ToolBox, DOCUMENT_SEARCH},
    Agent, MessageOptions,
};
use api_types::{SessionEnvelope, SessionEvent};
use services::{chat_documents, EventService};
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
        "ig-documents-{}-{}",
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
async fn the_agent_answers_from_the_page_that_holds_the_answer() {
    let pool = db::connect(":memory:").await.unwrap();
    let root = temp_dir();
    let chat = db::create_chat_session(&pool, &root, "Chat", 1, None)
        .await
        .unwrap();
    let pages = vec![
        "Welcome to the handbook.".to_string(),
        "Refunds are paid within 14 days of a return.".to_string(),
    ];
    chat_documents::add(&pool, &chat.id, "handbook.pdf", &pages, true)
        .await
        .unwrap();
    let model = Arc::new(FakeModel {
        replies: Mutex::new(
            vec![
                vec![Ok(ModelEvent::Message(vec![ContentBlock::ToolUse {
                    id: "c1".into(),
                    name: DOCUMENT_SEARCH.into(),
                    input: serde_json::json!({ "query": "refund days" }),
                }]))],
                vec![Ok(ModelEvent::TextDelta(
                    "Within 14 days (handbook.pdf, p. 2).".into(),
                ))],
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
        .with_documents(chat_documents::Library::new(pool.clone()));
    let choice = ModelChoice {
        provider: "p".into(),
        model: "m".into(),
        effort: None,
    };
    agent
        .open_session_with(&chat.id, ToolBox::for_chat(&root), &choice)
        .unwrap();
    let note = chat_documents::note(&pool, &chat.id).await;
    agent
        .send_message_opts(
            &chat.id,
            "How long do refunds take?",
            MessageOptions {
                note,
                ..MessageOptions::default()
            },
        )
        .unwrap();
    let events = turn(&mut rx).await;
    let result = events
        .iter()
        .find_map(|e| match e {
            SessionEvent::ToolResult { output, .. } => Some(output.clone()),
            _ => None,
        })
        .expect("the search ran");
    assert!(
        result.contains("[handbook.pdf, p. 2]\nRefunds are paid"),
        "{result}"
    );

    let requests = model.requests.lock().unwrap().clone();
    assert!(requests[0].tools.iter().any(|t| t.name == DOCUMENT_SEARCH));
    let first = &requests[0].messages.last().unwrap().content;
    assert!(
        matches!(&first[0], ContentBlock::Text { text } if text.starts_with("[Attached documents: handbook.pdf (2 pages).")),
        "{first:?}"
    );
}

#[tokio::test]
async fn a_project_session_is_not_offered_document_search() {
    let names: Vec<&str> = ToolBox::new(temp_dir())
        .specs()
        .iter()
        .map(|s| s.name)
        .collect();
    assert!(!names.contains(&DOCUMENT_SEARCH));
}
