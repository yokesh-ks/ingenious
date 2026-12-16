//! Taking control of the agent's browser (PRD §6.2 Workspace panel): while
//! the user holds it, the agent's browser tools wait, stopping the turn
//! still ends the wait, the user's input reaches the page, and the session
//! log records taking and handing back. A stand-in browser answers the
//! DevTools calls, so no installed browser is needed.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    browser::{self, cdp::Cdp},
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::ToolBox,
    Agent,
};
use api_types::{ApprovalMode, BrowserInput, KeyEventKind, SessionEnvelope, SessionEvent};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use services::EventService;
use tokio::sync::{broadcast, mpsc};
use tokio_tungstenite::tungstenite::Message;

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

fn reply(text: &str) -> Vec<ModelEvent> {
    vec![ModelEvent::TextDelta(text.into())]
}

/// A stand-in browser that answers every DevTools call with an empty
/// result and reports each call's method and parameters.
async fn fake_browser() -> (Arc<Cdp>, mpsc::UnboundedReceiver<Value>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (calls_tx, calls) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let socket = tokio_tungstenite::accept_async(stream).await.unwrap();
        let (mut sink, mut source) = socket.split();
        while let Some(Ok(Message::Text(text))) = source.next().await {
            let request: Value = serde_json::from_str(text.as_str()).unwrap();
            let reply = json!({ "id": request["id"], "result": {} });
            let _ = calls_tx.send(request);
            if sink.send(Message::text(reply.to_string())).await.is_err() {
                break;
            }
        }
    });
    (Arc::new(Cdp::connect(&url).await.unwrap()), calls)
}

async fn setup(
    replies: Vec<Vec<ModelEvent>>,
) -> (
    Agent,
    broadcast::Receiver<SessionEnvelope>,
    mpsc::UnboundedReceiver<Value>,
) {
    let events = EventService::new();
    let rx = events.subscribe();
    let agent = Agent::new(
        Arc::new(FakeModel {
            replies: Mutex::new(replies.into()),
        }),
        events,
    );
    agent.open_session("s1", ToolBox::new(std::env::temp_dir()));
    agent.set_approval_mode("s1", ApprovalMode::FullAuto);
    let (cdp, calls) = fake_browser().await;
    agent.follow_browser("s1", cdp);
    (agent, rx, calls)
}

async fn next(
    rx: &mut broadcast::Receiver<SessionEnvelope>,
    wait: Duration,
) -> Option<SessionEvent> {
    tokio::time::timeout(wait, rx.recv())
        .await
        .ok()
        .map(|e| e.unwrap().event)
}

/// The next event that `pick` keeps, failing after two seconds.
async fn until<T>(
    rx: &mut broadcast::Receiver<SessionEnvelope>,
    mut pick: impl FnMut(&SessionEvent) -> Option<T>,
) -> T {
    loop {
        let event = next(rx, Duration::from_secs(2))
            .await
            .expect("timed out waiting for a session event");
        if let Some(found) = pick(&event) {
            return found;
        }
    }
}

fn result_of(event: &SessionEvent) -> Option<(bool, String)> {
    match event {
        SessionEvent::ToolResult {
            is_error, output, ..
        } => Some((*is_error, output.clone())),
        _ => None,
    }
}

#[tokio::test]
async fn browser_tools_wait_while_the_user_holds_the_browser_and_resume_on_hand_back() {
    let (agent, mut rx, _calls) =
        setup(vec![call("look", browser::STATE, json!({})), reply("done")]).await;

    agent.take_browser_control("s1").unwrap();
    until(&mut rx, |e| {
        matches!(e, SessionEvent::BrowserControlTaken { session_id } if session_id == "s1")
            .then_some(())
    })
    .await;
    // Taking it again changes nothing and logs nothing more.
    agent.take_browser_control("s1").unwrap();

    agent.send_message("s1", "look at the page").unwrap();
    until(&mut rx, |e| {
        matches!(e, SessionEvent::ToolCall { call_id, .. } if call_id == "look").then_some(())
    })
    .await;
    // The call waits: nothing settles while the user holds the browser.
    loop {
        match next(&mut rx, Duration::from_millis(300)).await {
            None => break,
            Some(SessionEvent::ToolResult { .. }) => panic!("a browser tool ran while held"),
            Some(SessionEvent::BrowserControlTaken { .. }) => panic!("taken was logged twice"),
            Some(_) => {}
        }
    }

    agent.hand_back_browser_control("s1");
    until(&mut rx, |e| {
        matches!(e, SessionEvent::BrowserControlReturned { session_id } if session_id == "s1")
            .then_some(())
    })
    .await;
    // The tool goes on once handed back (this stand-in has no page open).
    let (is_error, output) = until(&mut rx, result_of).await;
    assert!(is_error, "{output}");
    assert!(output.contains("No page is open"), "{output}");
    until(&mut rx, |e| {
        matches!(e, SessionEvent::TurnEnded { .. }).then_some(())
    })
    .await;
}

#[tokio::test]
async fn stopping_the_turn_ends_a_wait_for_the_browser() {
    let (agent, mut rx, _calls) =
        setup(vec![call("look", browser::STATE, json!({})), reply("done")]).await;
    agent.take_browser_control("s1").unwrap();
    agent.send_message("s1", "look at the page").unwrap();
    until(&mut rx, |e| {
        matches!(e, SessionEvent::ToolCall { call_id, .. } if call_id == "look").then_some(())
    })
    .await;

    assert!(agent.interrupt("s1"));
    let (is_error, output) = until(&mut rx, result_of).await;
    assert!(is_error);
    assert!(
        output.contains("stopped while the user had control"),
        "{output}"
    );
}

#[tokio::test]
async fn the_users_keys_reach_the_page_only_while_they_hold_the_browser() {
    let (agent, _rx, mut calls) = setup(vec![]).await;
    let key = BrowserInput::Key {
        event: KeyEventKind::Down,
        key: "a".into(),
        code: "KeyA".into(),
        text: Some("a".into()),
        key_code: 65,
        modifiers: 0,
    };
    assert!(agent.browser_input("s1", &key).await.is_err());

    agent.take_browser_control("s1").unwrap();
    agent.browser_input("s1", &key).await.unwrap();
    let sent = tokio::time::timeout(Duration::from_secs(2), calls.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sent["method"], "Input.dispatchKeyEvent");
    assert_eq!(sent["params"]["type"], "keyDown");
    assert_eq!(sent["params"]["text"], "a");

    agent.hand_back_browser_control("s1");
    assert!(agent.browser_input("s1", &key).await.is_err());
}

#[tokio::test]
async fn control_cannot_be_taken_without_a_browser() {
    let events = EventService::new();
    let agent = Agent::new(Arc::new(FakeModel::default()), events);
    agent.open_session("s2", ToolBox::new(std::env::temp_dir()));
    assert!(agent.take_browser_control("s2").is_err());
}
