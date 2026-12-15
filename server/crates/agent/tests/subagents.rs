//! Helper agents (PRD §6.1 Subagents): helpers asked for in one reply run
//! at the same time, and the main turn waits for all of them.

use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::ToolBox,
    Agent,
};
use api_types::{SessionEnvelope, SessionEvent, TurnEndReason};
use serde_json::json;
use services::EventService;
use tokio::sync::{broadcast, mpsc, Barrier};

/// The main agent asks for the helpers in `tasks` in one reply, then
/// replies "summed up". A helper whose task is in `failing` fails; every
/// other helper waits at `meet`, which only opens once `meet_count`
/// helpers reach it at the same time, then replies "<task> found".
struct HelperModel {
    tasks: Vec<&'static str>,
    failing: Vec<&'static str>,
    meet: Arc<Barrier>,
    main_requests: Mutex<Vec<ModelRequest>>,
    helper_requests: AtomicUsize,
}

impl HelperModel {
    fn new(tasks: &[&'static str], failing: &[&'static str], meet_count: usize) -> Self {
        Self {
            tasks: tasks.to_vec(),
            failing: failing.to_vec(),
            meet: Arc::new(Barrier::new(meet_count)),
            main_requests: Mutex::default(),
            helper_requests: AtomicUsize::new(0),
        }
    }
}

fn first_text(request: &ModelRequest) -> String {
    request.messages[0]
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

impl ModelClient for HelperModel {
    fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        let (tx, rx) = mpsc::channel(4);
        let prompt = first_text(&request);
        let helper_task = self
            .tasks
            .iter()
            .find(|task| prompt.contains(&format!("Task: {task}")))
            .copied();
        match helper_task {
            Some(task) => {
                self.helper_requests.fetch_add(1, Ordering::SeqCst);
                let fails = self.failing.contains(&task);
                let meet = self.meet.clone();
                tokio::spawn(async move {
                    if fails {
                        let _ = tx
                            .send(Err(ModelError::Request(format!("{task} broke"))))
                            .await;
                        return;
                    }
                    meet.wait().await;
                    let _ = tx
                        .send(Ok(ModelEvent::TextDelta(format!("{task} found"))))
                        .await;
                });
            }
            None => {
                let mut requests = self.main_requests.lock().unwrap();
                requests.push(request);
                let event = if requests.len() == 1 {
                    ModelEvent::Message(
                        self.tasks
                            .iter()
                            .enumerate()
                            .map(|(n, task)| ContentBlock::ToolUse {
                                id: format!("h{n}"),
                                name: "subagent".into(),
                                input: json!({ "task": task }),
                            })
                            .collect(),
                    )
                } else {
                    ModelEvent::TextDelta("summed up".into())
                };
                tokio::spawn(async move {
                    let _ = tx.send(Ok(event)).await;
                });
            }
        }
        rx
    }
}

fn project() -> std::path::PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-subagents-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs one turn with `model` and returns its events and how it ended.
async fn run_turn(model: Arc<HelperModel>) -> (Vec<SessionEvent>, TurnEndReason) {
    let events = EventService::new();
    let mut rx: broadcast::Receiver<SessionEnvelope> = events.subscribe();
    let agent = Agent::new(model, events);
    let root = project();
    agent.open_session("s1", ToolBox::new(root.clone()));
    agent.send_message("s1", "look into both").unwrap();
    let mut seen = Vec::new();
    let reason = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let event = rx.recv().await.unwrap().event;
            if event.session_id() != "s1" {
                continue;
            }
            if let SessionEvent::TurnEnded { reason, .. } = &event {
                return reason.clone();
            }
            seen.push(event);
        }
    })
    .await
    .expect("the turn waited for helpers that never ran together");
    std::fs::remove_dir_all(root).unwrap();
    (seen, reason)
}

/// The tool results the main agent's second request carried.
fn results_sent(model: &HelperModel) -> Vec<(String, String, bool)> {
    let requests = model.main_requests.lock().unwrap();
    requests[1]
        .messages
        .last()
        .unwrap()
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolResult {
                tool_use_id,
                content,
                is_error,
            } => Some((tool_use_id.clone(), content.clone(), *is_error)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn two_helpers_run_at_the_same_time_and_the_turn_uses_both_results() {
    // Each helper waits for the other before it replies, so they can only
    // finish when both run at once.
    let model = Arc::new(HelperModel::new(&["alpha", "beta"], &[], 2));

    let (_, reason) = run_turn(model.clone()).await;

    assert_eq!(reason, TurnEndReason::Completed);
    assert_eq!(model.helper_requests.load(Ordering::SeqCst), 2);
    let results = results_sent(&model);
    assert_eq!(results.len(), 2, "{results:?}");
    assert_eq!(results[0].0, "h0");
    assert!(results[0].1.contains("alpha found"), "{results:?}");
    assert!(!results[0].2);
    assert_eq!(results[1].0, "h1");
    assert!(results[1].1.contains("beta found"), "{results:?}");
    assert!(!results[1].2);
}

#[tokio::test]
async fn one_helper_failing_keeps_the_other_helpers_result() {
    // Only one helper reaches the meeting point, so it opens for it alone.
    let model = Arc::new(HelperModel::new(&["alpha", "beta"], &["alpha"], 1));

    let (events, reason) = run_turn(model.clone()).await;

    assert_eq!(reason, TurnEndReason::Completed);
    let results = results_sent(&model);
    assert_eq!(results.len(), 2, "{results:?}");
    assert_eq!(results[0].0, "h0");
    assert!(results[0].2, "the failed helper is an error: {results:?}");
    assert!(results[0].1.contains("alpha broke"), "{results:?}");
    assert_eq!(results[1].0, "h1");
    assert!(!results[1].2);
    assert!(results[1].1.contains("beta found"), "{results:?}");
    // The user sees both results in the session too.
    let shown: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            SessionEvent::ToolResult {
                call_id, is_error, ..
            } if call_id.starts_with('h') => Some((call_id.as_str(), *is_error)),
            _ => None,
        })
        .collect();
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(shown.contains(&("h0", true)));
    assert!(shown.contains(&("h1", false)));
}
