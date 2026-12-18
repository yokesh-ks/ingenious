//! The RPC tool bridge (#526, #583): a program's tools run through the
//! agent, and a tool it marks `always_ask` is asked about before every
//! call, in every approval mode, and cannot be always allowed.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    extensions::rpc::{RpcBridge, RpcToolDef},
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::ToolBox,
    Agent,
};
use api_types::{ApprovalDecision, ApprovalMode, SessionEnvelope, SessionEvent};
use serde_json::{json, Value};
use services::EventService;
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

fn call(id: &str, name: &str, input: Value) -> Vec<ModelEvent> {
    vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
        id: id.into(),
        name: name.into(),
        input,
    }])]
}

async fn next(rx: &mut broadcast::Receiver<SessionEnvelope>) -> SessionEvent {
    tokio::time::timeout(Duration::from_secs(20), rx.recv())
        .await
        .expect("timed out waiting for a session event")
        .unwrap()
        .event
}

/// The next approval's call id, or the result of a call that ran without
/// asking.
enum Seen {
    Asked(String),
    Ran(String, String),
}

async fn until_asked_or_ran(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Seen {
    loop {
        match next(rx).await {
            SessionEvent::ApprovalRequested { call_id, .. } => return Seen::Asked(call_id),
            SessionEvent::ToolResult {
                call_id, output, ..
            } => return Seen::Ran(call_id, output),
            event @ SessionEvent::TurnEnded { .. } => panic!("the turn ended: {event:?}"),
            _ => {}
        }
    }
}

/// A program that answers every call with "did <tool>".
fn program(bridge: &str) -> (Arc<RpcBridge>, mpsc::UnboundedReceiver<String>) {
    let (tx, rx) = mpsc::unbounded_channel();
    (Arc::new(RpcBridge::new(bridge, tx)), rx)
}

fn answer_calls(bridge: Arc<RpcBridge>, mut calls: mpsc::UnboundedReceiver<String>) {
    tokio::spawn(async move {
        while let Some(text) = calls.recv().await {
            let call: Value = serde_json::from_str(&text).unwrap();
            let tool = call["params"]["tool"].as_str().unwrap().to_string();
            bridge.answer(
                &json!({ "jsonrpc": "2.0", "id": call["id"], "result": format!("did {tool}") }),
            );
        }
    });
}

fn tool(name: &str, always_ask: bool) -> RpcToolDef {
    RpcToolDef {
        name: name.into(),
        description: String::new(),
        input_schema: json!({ "type": "object", "properties": {} }),
        always_ask,
    }
}

#[tokio::test]
async fn an_always_ask_tool_is_asked_about_every_time_even_in_full_auto() {
    let model = Arc::new(FakeModel::default());
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::new(model.clone(), events);
    let (bridge, calls) = program("browser");
    let names = agent.extensions().register_rpc(
        bridge.clone(),
        vec![tool("read_tab", false), tool("click", true)],
    );
    answer_calls(bridge, calls);
    let (read, click) = (names[0].clone(), names[1].clone());
    *model.replies.lock().unwrap() = vec![
        call("r1", &read, json!({})),
        call("c1", &click, json!({ "text": "Sign in" })),
        call("c2", &click, json!({ "text": "Sign in" })),
        vec![ModelEvent::TextDelta("done".into())],
    ]
    .into();
    agent.open_session("s", ToolBox::new(std::env::temp_dir()));
    agent.set_approval_mode("s", ApprovalMode::FullAuto);
    agent.send_message("s", "sign me in").unwrap();

    // An ordinary bridge tool runs in full auto without asking.
    match until_asked_or_ran(&mut rx).await {
        Seen::Ran(id, output) => assert_eq!((id.as_str(), output.as_str()), ("r1", "did read_tab")),
        Seen::Asked(id) => panic!("{id} asked in full auto"),
    }
    // The click asks, and "always allow" covers that call only.
    let Seen::Asked(id) = until_asked_or_ran(&mut rx).await else {
        panic!("the click ran without asking");
    };
    assert_eq!(id, "c1");
    assert!(agent.answer_approval("s", "c1", ApprovalDecision::AlwaysAllow));
    match until_asked_or_ran(&mut rx).await {
        Seen::Ran(id, output) => assert_eq!((id.as_str(), output.as_str()), ("c1", "did click")),
        Seen::Asked(id) => panic!("{id} asked twice"),
    }
    let Seen::Asked(id) = until_asked_or_ran(&mut rx).await else {
        panic!("the same click ran again without asking");
    };
    assert_eq!(id, "c2");
    assert!(agent.answer_approval("s", "c2", ApprovalDecision::Deny));
    match until_asked_or_ran(&mut rx).await {
        Seen::Ran(id, _) => assert_eq!(id, "c2"),
        Seen::Asked(id) => panic!("{id} asked again"),
    }
}
