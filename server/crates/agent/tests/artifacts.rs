//! Artifacts (PRD 2.0 §11): the agent publishes a self-contained page
//! with `publish_artifact`, and publishing again under the same id makes
//! a new version at the same address.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::{ToolBox, PUBLISH_ARTIFACT},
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

fn call(id: &str, input: Value) -> Vec<ModelEvent> {
    vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
        id: id.into(),
        name: PUBLISH_ARTIFACT.into(),
        input,
    }])]
}

/// The artifact events and tool results of one turn.
async fn turn(
    rx: &mut broadcast::Receiver<SessionEnvelope>,
) -> (Vec<(String, u32, String)>, Vec<(bool, Option<Value>)>) {
    let (mut published, mut results) = (Vec::new(), Vec::new());
    loop {
        let event = tokio::time::timeout(Duration::from_secs(30), rx.recv())
            .await
            .expect("timed out")
            .unwrap()
            .event;
        match event {
            SessionEvent::ArtifactPublished {
                artifact_id,
                version,
                url,
                ..
            } => published.push((artifact_id, version, url)),
            SessionEvent::ToolResult { is_error, meta, .. } => results.push((is_error, meta)),
            SessionEvent::TurnEnded { .. } => return (published, results),
            _ => {}
        }
    }
}

#[tokio::test]
async fn a_page_is_published_and_republished_at_the_same_address() {
    let data = std::env::temp_dir().join(format!("ig-artifacts-agent-{}", std::process::id()));
    std::env::set_var("INGENIOUS_DATA_DIR", &data);
    let project = data.join("project");
    std::fs::create_dir_all(&project).unwrap();

    let model = Arc::new(FakeModel {
        replies: Mutex::new(
            vec![
                call("a1", json!({ "title": "Report", "html": "<h1>One</h1>" })),
                vec![ModelEvent::TextDelta("published".into())],
            ]
            .into(),
        ),
    });
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::new(model.clone(), events);
    agent.open_session("s1", ToolBox::new(&project));
    agent.set_approval_mode("s1", ApprovalMode::FullAuto);
    agent.send_message("s1", "make a page").unwrap();
    let (published, results) = turn(&mut rx).await;
    assert_eq!(published.len(), 1, "{results:?}");
    let (id, version, url) = published[0].clone();
    assert_eq!(version, 1);
    assert_eq!(url, format!("/a/{id}"));
    assert_eq!(
        results,
        vec![(
            false,
            Some(json!({ "artifact_id": id, "version": 1, "url": url }))
        )]
    );

    model.replies.lock().unwrap().extend([
        call(
            "a2",
            json!({ "title": "Report", "html": "<h1>Two</h1>", "artifact_id": id }),
        ),
        vec![ModelEvent::TextDelta("updated".into())],
    ]);
    agent.send_message("s1", "change it").unwrap();
    let (again, _) = turn(&mut rx).await;
    assert_eq!(again, vec![(id.clone(), 2, url)]);
    let (_, html) = services::artifacts::read(&services::artifacts::default_root(), &id).unwrap();
    assert_eq!(html, "<h1>Two</h1>");

    model.replies.lock().unwrap().extend([
        call(
            "a3",
            json!({ "title": "Report", "html": "<h1>Stale</h1>", "artifact_id": id, "base_version": 1 }),
        ),
        vec![ModelEvent::TextDelta("refused".into())],
    ]);
    agent.send_message("s1", "change it again").unwrap();
    let (none, results) = turn(&mut rx).await;
    assert!(none.is_empty(), "a stale base publishes nothing");
    assert_eq!(results.len(), 1);
    assert!(results[0].0, "the stale publish is a tool error");
    let _ = std::fs::remove_dir_all(&data);
}
