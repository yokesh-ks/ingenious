//! Compacting a session, on demand and near its model's context window
//! (PRD §6.1 Context management).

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
    compaction,
    model::{ChatMessage, ModelClient, ModelError, ModelEvent, ModelRequest},
    providers::{ModelChoice, ModelInfo, ModelProvider, Providers},
    tools::ToolBox,
    Agent, AgentError,
};
use api_types::{
    CompactionTrigger, Figure, FigureSource, FigureSourceKind, ModelDetails, SessionEnvelope,
    SessionEvent, Usage,
};
use services::{
    log::{LogRecord, SessionLog},
    EventService,
};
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

    fn requests(&self) -> Vec<ModelRequest> {
        self.requests.lock().unwrap().clone()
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

/// One model, `m`, of provider `p`, with `window` as its context window.
struct WindowedProvider {
    model: Arc<FakeModel>,
    window: Option<u64>,
}

impl ModelProvider for WindowedProvider {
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
            details: ModelDetails {
                context_window: self.window.map(|value| Figure {
                    value,
                    source: FigureSource {
                        kind: FigureSourceKind::User,
                        name: "test".into(),
                        date: None,
                    },
                }),
                ..ModelDetails::default()
            },
        }]
    }
    fn client(&self, _: &str) -> Arc<dyn ModelClient> {
        self.model.clone()
    }
}

fn reply(text: &str) -> Vec<Result<ModelEvent, ModelError>> {
    vec![Ok(ModelEvent::TextDelta(text.into()))]
}

fn reply_with_usage(text: &str, usage: Usage) -> Vec<Result<ModelEvent, ModelError>> {
    vec![
        Ok(ModelEvent::TextDelta(text.into())),
        Ok(ModelEvent::Usage(usage)),
    ]
}

fn temp_dir(kind: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-compact-{kind}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    // A process id comes round again, so a folder from an earlier run may
    // still hold a session's log.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// An agent on `model` with a context window of `window`, logging to `logs`,
/// with session `s1` open.
fn start(
    model: Arc<FakeModel>,
    window: Option<u64>,
    logs: &Path,
) -> (Agent, broadcast::Receiver<SessionEnvelope>) {
    let mut providers = Providers::new();
    providers.register(Arc::new(WindowedProvider { model, window }));
    let events = EventService::with_log(Arc::new(SessionLog::open(logs).unwrap()));
    let rx = events.subscribe();
    let agent = Agent::with_providers(providers, events);
    let choice = ModelChoice {
        provider: "p".into(),
        model: "m".into(),
        effort: None,
    };
    let root = temp_dir("project");
    agent
        .open_session_with("s1", ToolBox::new(&root), &choice)
        .unwrap();
    (agent, rx)
}

async fn next(rx: &mut broadcast::Receiver<SessionEnvelope>) -> SessionEvent {
    tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("timed out waiting for a session event")
        .unwrap()
        .event
}

/// Collects the events of `s1` until its turn ends.
async fn turn_events(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Vec<SessionEvent> {
    let mut out = Vec::new();
    loop {
        let event = next(rx).await;
        let end = matches!(event, SessionEvent::TurnEnded { .. });
        out.push(event);
        if end {
            return out;
        }
    }
}

fn compacted(events: &[SessionEvent]) -> Vec<(CompactionTrigger, String, Option<Usage>)> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::Compacted {
                trigger,
                summary,
                usage,
                ..
            } => Some((*trigger, summary.clone(), *usage)),
            _ => None,
        })
        .collect()
}

fn summary_usage() -> Usage {
    Usage {
        input: 900,
        output: 120,
        cache_read: 0,
        cache_write: 0,
    }
}

#[tokio::test]
async fn compacting_on_demand_summarises_the_conversation_and_the_next_turn_continues() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![
        reply("The tests live in tests/."),
        reply_with_usage("User asked where tests live: tests/.", summary_usage()),
        reply("Still tests/."),
    ]);
    let (agent, mut rx) = start(model.clone(), Some(100_000), &logs);
    agent.send_message("s1", "Where are the tests?").unwrap();
    turn_events(&mut rx).await;

    agent.compact("s1").await.unwrap();

    // The summary request is a one-off: the conversation as text, no tools.
    let summary_request = &model.requests()[1];
    assert!(summary_request.tools.is_empty());
    assert_eq!(summary_request.system.as_deref(), Some(compaction::SYSTEM));
    let ChatMessage { content, .. } = &summary_request.messages[0];
    let asked = serde_json::to_string(content).unwrap();
    assert!(asked.contains("Where are the tests?"), "{asked}");
    assert!(asked.contains("The tests live in tests/."), "{asked}");

    let event = next(&mut rx).await;
    // It says about how much the conversation held before and after.
    let SessionEvent::Compacted {
        tokens_before: Some(before),
        tokens_after: Some(after),
        ..
    } = &event
    else {
        panic!("no saving in {event:?}");
    };
    assert!(before > &0 && after > &0, "{before} -> {after}");
    assert_eq!(
        compacted(&[event]),
        [(
            CompactionTrigger::Manual,
            "User asked where tests live: tests/.".to_string(),
            Some(summary_usage())
        )]
    );

    // The next turn, in the same session, sends the summary instead.
    agent.send_message("s1", "And again?").unwrap();
    let events = turn_events(&mut rx).await;
    assert!(matches!(
        events.last(),
        Some(SessionEvent::TurnEnded {
            reason: api_types::TurnEndReason::Completed,
            ..
        })
    ));
    let mut expected = compaction::summary_history("User asked where tests live: tests/.");
    expected.push(ChatMessage::user_text("And again?"));
    assert_eq!(model.requests()[2].messages, expected);
}

#[tokio::test]
async fn the_summary_is_logged_and_outlives_a_restart() {
    let logs = temp_dir("logs");
    {
        let model = FakeModel::replying(vec![reply("Hello"), reply("Greeted the user.")]);
        let (agent, mut rx) = start(model, None, &logs);
        agent.send_message("s1", "hi").unwrap();
        turn_events(&mut rx).await;
        agent.compact("s1").await.unwrap();
    }
    let records = SessionLog::open(&logs).unwrap().read("s1").unwrap();
    assert!(records.iter().any(|r| matches!(
        r,
        LogRecord::Event { event: SessionEvent::Compacted { summary, .. }, .. }
            if summary == "Greeted the user."
    )));

    // A new agent on the same log, as after a restart.
    let model = FakeModel::replying(vec![reply("Hi again")]);
    let (agent, mut rx) = start(model.clone(), None, &logs);
    agent.send_message("s1", "more").unwrap();
    turn_events(&mut rx).await;
    let mut expected = compaction::summary_history("Greeted the user.");
    expected.push(ChatMessage::user_text("more"));
    assert_eq!(model.requests()[0].messages, expected);
}

#[tokio::test]
async fn compacting_needs_a_conversation_and_no_running_turn() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![vec![]]);
    let (agent, _rx) = start(model.clone(), None, &logs);
    assert_eq!(agent.compact("s1").await, Err(AgentError::NothingToCompact));
    assert_eq!(
        agent.compact("ghost").await,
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
    let events = EventService::new();
    let held = Agent::new(Arc::new(Held(Mutex::new(Some(hold)))), events);
    held.open_session("s1", ToolBox::new(temp_dir("project")));
    held.send_message("s1", "work").unwrap();
    assert_eq!(held.compact("s1").await, Err(AgentError::TurnRunning));
    drop(tx);
}

#[tokio::test]
async fn a_failed_summary_leaves_the_conversation_as_it_was() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![
        reply("Hello"),
        vec![Err(ModelError::Api {
            status: 500,
            message: "overloaded".into(),
        })],
        reply("Hi"),
    ]);
    let (agent, mut rx) = start(model.clone(), None, &logs);
    agent.send_message("s1", "hi").unwrap();
    turn_events(&mut rx).await;

    let err = agent.compact("s1").await.unwrap_err();
    assert!(matches!(err, AgentError::Compaction(ref m) if m.contains("overloaded")));

    agent.send_message("s1", "again").unwrap();
    turn_events(&mut rx).await;
    assert_eq!(
        model.requests()[2].messages,
        vec![
            ChatMessage::user_text("hi"),
            ChatMessage::assistant_text("Hello"),
            ChatMessage::user_text("again"),
        ]
    );
}

fn usage(input: u64, output: u64) -> Usage {
    Usage {
        input,
        output,
        cache_read: 0,
        cache_write: 0,
    }
}

fn too_long() -> Vec<Result<ModelEvent, ModelError>> {
    vec![Err(ModelError::Api {
        status: 400,
        message: "prompt is too long: 1200000 tokens > 1000000 maximum".into(),
    })]
}

fn ended_completed(events: &[SessionEvent]) -> bool {
    matches!(
        events.last(),
        Some(SessionEvent::TurnEnded {
            reason: api_types::TurnEndReason::Completed,
            ..
        })
    )
}

#[tokio::test]
async fn a_session_near_its_context_window_is_compacted_and_the_turn_carries_on() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![
        // The first turn fills 34,500 of the window's 40,000 tokens.
        reply_with_usage("The bug is in parse().", usage(34_000, 500)),
        reply_with_usage("Asked about a bug; it is in parse().", summary_usage()),
        reply("I fixed parse(), as found earlier."),
    ]);
    let (agent, mut rx) = start(model.clone(), Some(40_000), &logs);
    agent.send_message("s1", "Where is the bug?").unwrap();
    turn_events(&mut rx).await;

    agent.send_message("s1", "Fix it").unwrap();
    let events = turn_events(&mut rx).await;
    assert!(ended_completed(&events), "{events:?}");
    assert_eq!(
        compacted(&events),
        [(
            CompactionTrigger::Auto,
            "Asked about a bug; it is in parse().".to_string(),
            Some(summary_usage())
        )]
    );

    // The summary was made from the earlier turn ...
    let requests = model.requests();
    let asked = serde_json::to_string(&requests[1].messages).unwrap();
    assert!(asked.contains("Where is the bug?") && asked.contains("in parse()"));
    // ... and the turn's request carries it, with the new message kept.
    let mut expected = compaction::summary_history("Asked about a bug; it is in parse().");
    expected.push(ChatMessage::user_text("Fix it"));
    assert_eq!(requests[2].messages, expected);
}

#[tokio::test]
async fn a_request_the_provider_finds_too_long_is_compacted_and_retried() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![
        reply("Noted: the port is 8080."),
        too_long(),
        reply("Port 8080 was noted; the user wants it changed."),
        reply("Changed the port from 8080."),
    ]);
    let (agent, mut rx) = start(model.clone(), Some(1_000_000), &logs);
    agent.send_message("s1", "The port is 8080").unwrap();
    turn_events(&mut rx).await;

    agent.send_message("s1", "Change the port").unwrap();
    let events = turn_events(&mut rx).await;
    assert!(ended_completed(&events), "{events:?}");
    assert_eq!(compacted(&events).len(), 1);

    let requests = model.requests();
    // Everything, the new message too, went into the summary ...
    let asked = serde_json::to_string(&requests[2].messages).unwrap();
    assert!(asked.contains("The port is 8080") && asked.contains("Change the port"));
    // ... and the model was asked to carry on from it.
    let mut expected =
        compaction::summary_history("Port 8080 was noted; the user wants it changed.");
    expected.push(ChatMessage::user_text(compaction::CONTINUE));
    assert_eq!(requests[3].messages, expected);
}

#[tokio::test]
async fn a_model_without_a_known_context_window_is_never_compacted() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![
        reply_with_usage("Hello", usage(5_000_000, 10)),
        too_long(),
    ]);
    let (agent, mut rx) = start(model.clone(), None, &logs);
    agent.send_message("s1", "hi").unwrap();
    turn_events(&mut rx).await;

    agent.send_message("s1", "more").unwrap();
    let events = turn_events(&mut rx).await;
    assert!(compacted(&events).is_empty());
    assert_eq!(model.requests().len(), 2);
    let Some(SessionEvent::TurnEnded {
        reason: api_types::TurnEndReason::Error { message, .. },
        ..
    }) = events.last()
    else {
        panic!("the turn should fail: {events:?}");
    };
    assert!(message.contains("context window is not known"), "{message}");
}

#[tokio::test]
async fn an_automatic_summary_outlives_a_restart() {
    let logs = temp_dir("logs");
    {
        let model = FakeModel::replying(vec![
            reply_with_usage("A", usage(34_000, 500)),
            reply("Summary of A."),
            reply("B"),
        ]);
        let (agent, mut rx) = start(model, Some(40_000), &logs);
        agent.send_message("s1", "first").unwrap();
        turn_events(&mut rx).await;
        agent.send_message("s1", "second").unwrap();
        turn_events(&mut rx).await;
    }
    let model = FakeModel::replying(vec![reply("C")]);
    let (agent, mut rx) = start(model.clone(), Some(40_000), &logs);
    agent.send_message("s1", "third").unwrap();
    turn_events(&mut rx).await;
    let mut expected = compaction::summary_history("Summary of A.");
    expected.extend([
        ChatMessage::user_text("second"),
        ChatMessage::assistant_text("B"),
        ChatMessage::user_text("third"),
    ]);
    assert_eq!(model.requests()[0].messages, expected);
}

#[tokio::test]
async fn a_turn_compacted_between_its_steps_keeps_its_own_tool_calls() {
    use agent::model::ContentBlock;
    let logs = temp_dir("logs");
    let call = ContentBlock::ToolUse {
        id: "r1".into(),
        name: "read".into(),
        input: serde_json::json!({ "file_path": "missing.txt" }),
    };
    let model = FakeModel::replying(vec![
        reply("Hello"),
        vec![
            Ok(ModelEvent::Message(vec![call.clone()])),
            Ok(ModelEvent::Usage(usage(34_000, 500))),
        ],
        reply("Greeted the user."),
        reply("The file is missing."),
    ]);
    let (agent, mut rx) = start(model.clone(), Some(40_000), &logs);
    agent.send_message("s1", "hi").unwrap();
    turn_events(&mut rx).await;

    agent.send_message("s1", "Read missing.txt").unwrap();
    let events = turn_events(&mut rx).await;
    assert!(ended_completed(&events), "{events:?}");
    assert_eq!(compacted(&events).len(), 1);

    // Only the earlier turn was summarised; this turn's call and its result
    // follow the summary unchanged.
    let requests = model.requests();
    let sent = &requests[3].messages;
    assert_eq!(
        sent[..2],
        compaction::summary_history("Greeted the user.")[..]
    );
    assert_eq!(sent[2], ChatMessage::user_text("Read missing.txt"));
    assert_eq!(sent[3], ChatMessage::assistant(vec![call]));
    assert!(matches!(
        sent[4].content[..],
        [ContentBlock::ToolResult { ref tool_use_id, .. }] if tool_use_id == "r1"
    ));
}

/// Follow-up questions (#471) use the same one-off request: the last
/// question and answer as text, no tools.
#[tokio::test]
async fn follow_ups_come_from_one_request_about_the_last_answer() {
    let logs = temp_dir("logs");
    let model = FakeModel::replying(vec![
        reply("SearXNG is a private metasearch engine."),
        reply_with_usage(
            "1. How do I host it?\n2. Which engines does it use?",
            summary_usage(),
        ),
    ]);
    let (agent, mut rx) = start(model.clone(), None, &logs);
    agent.send_message("s1", "What is SearXNG?").unwrap();
    turn_events(&mut rx).await;

    let questions = agent.suggest_follow_ups("s1").await.unwrap();
    assert_eq!(
        questions,
        ["How do I host it?", "Which engines does it use?"]
    );
    let request = &model.requests()[1];
    assert!(request.tools.is_empty());
    assert_eq!(request.system.as_deref(), Some(agent::follow_ups::SYSTEM));
    let asked = serde_json::to_string(&request.messages[0].content).unwrap();
    assert!(asked.contains("What is SearXNG?"), "{asked}");
    assert!(asked.contains("private metasearch engine"), "{asked}");

    let SessionEvent::FollowUps {
        turn,
        questions: published,
        usage,
        ..
    } = next(&mut rx).await
    else {
        panic!("no follow-ups");
    };
    assert_eq!(
        (turn, published, usage),
        (1, questions, Some(summary_usage()))
    );
    assert!(matches!(
        agent.suggest_follow_ups("nope").await,
        Err(AgentError::UnknownSession)
    ));
}
