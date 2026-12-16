//! `browser_click`, `browser_type`, `browser_scroll` and `browser_back`
//! (PRD §6.1 Browser, PRD §6.1 Approval modes): a click that submits a
//! form or starts a download waits for approval like a command does;
//! other clicks and actions run without asking.
//!
//! Needs an installed Chromium: `cargo test -p agent --test browser_controls -- --ignored`
//! (set `INGENIOUS_BROWSER_NO_SANDBOX=1` when running as root, e.g. in a
//! container).

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    browser,
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    sandbox::Policy,
    tools::ToolBox,
    Agent,
};
use api_types::{ApprovalDecision, ApprovalKind, ApprovalMode, SessionEnvelope, SessionEvent};
use axum::{response::Html, routing::get, Router};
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

fn reply(text: &str) -> Vec<ModelEvent> {
    vec![ModelEvent::TextDelta(text.into())]
}

/// A fixture page with a plain button and a form with a submit button.
async fn serve() -> String {
    let app = Router::new()
        .route(
            "/page",
            get(|| async {
                Html(
                    "<html><body>\
                     <button type=\"button\">Plain</button>\
                     <form><button>Send</button></form>\
                     </body></html>",
                )
            }),
        )
        .route(
            "/search",
            get(|| async { Html("<html><body><form><input></form></body></html>") }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

/// Each test gets its own session id, so its browser profile folder
/// (named after the session) does not collide with a test running in
/// parallel.
fn setup(
    session_id: &str,
    replies: Vec<Vec<ModelEvent>>,
) -> (Agent, broadcast::Receiver<SessionEnvelope>) {
    if std::env::var("INGENIOUS_BROWSER_NO_SANDBOX").is_err() {
        std::env::set_var("INGENIOUS_BROWSER_NO_SANDBOX", "1");
    }
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies.into()),
    });
    let events = EventService::new();
    let rx = events.subscribe();
    let agent = Agent::new(model, events);
    let root = std::env::temp_dir();
    agent.open_session(session_id, ToolBox::new(&root));
    let mut policy = Policy::project(&root);
    policy.network = true;
    assert!(agent.set_sandbox_policy(session_id, policy));
    agent.set_approval_mode(session_id, ApprovalMode::Ask);
    (agent, rx)
}

async fn next(rx: &mut broadcast::Receiver<SessionEnvelope>) -> SessionEvent {
    tokio::time::timeout(Duration::from_secs(20), rx.recv())
        .await
        .expect("timed out waiting for a session event")
        .unwrap()
        .event
}

async fn until_request(rx: &mut broadcast::Receiver<SessionEnvelope>) -> SessionEvent {
    loop {
        let event = next(rx).await;
        match event {
            SessionEvent::ApprovalRequested { .. } => return event,
            SessionEvent::TurnEnded { .. } => panic!("the turn ended without asking: {event:?}"),
            _ => {}
        }
    }
}

async fn until_end(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Vec<SessionEvent> {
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

fn tool_result(events: &[SessionEvent]) -> Option<(bool, String)> {
    events.iter().find_map(|e| match e {
        SessionEvent::ToolResult {
            is_error, output, ..
        } => Some((*is_error, output.clone())),
        _ => None,
    })
}

#[tokio::test]
#[ignore]
async fn a_submit_click_waits_for_approval_in_ask_mode() {
    let base = serve().await;
    let (agent, mut rx) = setup(
        "submit-click",
        vec![
            call(
                "open",
                browser::OPEN,
                json!({ "url": format!("{base}/page") }),
            ),
            call("click", browser::CLICK, json!({ "n": 2 })),
            reply("done"),
        ],
    );
    agent
        .send_message("submit-click", "open and submit")
        .unwrap();

    // browser_open's read is not a submit, so it runs without asking.
    let opened = until_end_or_request(&mut rx).await;
    assert!(
        matches!(
            opened,
            Event::ToolResult {
                is_error: false,
                ..
            }
        ),
        "{opened:?}"
    );

    let request = until_request(&mut rx).await;
    let SessionEvent::ApprovalRequested {
        call_id,
        kind,
        command,
        ..
    } = request
    else {
        unreachable!()
    };
    assert_eq!(call_id, "click");
    assert_eq!(kind, ApprovalKind::Command);
    assert!(command.unwrap().contains("[2]"));

    assert!(agent.answer_approval("submit-click", "click", ApprovalDecision::Approve));
    let events = until_end(&mut rx).await;
    let (is_error, output) = tool_result(&events).unwrap();
    assert!(!is_error, "{output}");
    assert!(output.contains("button"), "{output}");
}

#[tokio::test]
#[ignore]
async fn a_plain_click_runs_without_asking() {
    let base = serve().await;
    let (agent, mut rx) = setup(
        "plain-click",
        vec![
            call(
                "open",
                browser::OPEN,
                json!({ "url": format!("{base}/page") }),
            ),
            call("click", browser::CLICK, json!({ "n": 1 })),
            reply("done"),
        ],
    );
    agent
        .send_message("plain-click", "open and click plain")
        .unwrap();

    let events = until_end(&mut rx).await;
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, SessionEvent::ApprovalRequested { .. })),
        "a plain button should not need approval: {events:?}"
    );
    let (is_error, output) = tool_result(&events).unwrap();
    assert!(!is_error, "{output}");
}

#[tokio::test]
#[ignore]
async fn typing_enter_into_a_form_field_waits_for_approval() {
    let base = serve().await;
    let (agent, mut rx) = setup(
        "type-enter",
        vec![
            call(
                "open",
                browser::OPEN,
                json!({ "url": format!("{base}/search") }),
            ),
            call(
                "type",
                browser::TYPE,
                json!({ "n": 1, "text": "cats", "enter": true }),
            ),
            reply("done"),
        ],
    );
    agent.send_message("type-enter", "search").unwrap();

    let opened = until_end_or_request(&mut rx).await;
    assert!(
        matches!(
            opened,
            Event::ToolResult {
                is_error: false,
                ..
            }
        ),
        "{opened:?}"
    );

    let request = until_request(&mut rx).await;
    let SessionEvent::ApprovalRequested { call_id, kind, .. } = request else {
        unreachable!()
    };
    assert_eq!(call_id, "type");
    assert_eq!(kind, ApprovalKind::Command);

    assert!(agent.answer_approval("type-enter", "type", ApprovalDecision::Deny));
    let events = until_end(&mut rx).await;
    let (is_error, _) = tool_result(&events).unwrap();
    assert!(is_error, "a denied type should not run");
}

/// A minimal helper enum so `a_submit_click_waits_for_approval_in_ask_mode`
/// can assert on the first `ToolResult` without racing other events.
#[derive(Debug)]
enum Event {
    ToolResult { is_error: bool },
}

async fn until_end_or_request(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Event {
    loop {
        let event = next(rx).await;
        match event {
            SessionEvent::ToolResult { is_error, .. } => return Event::ToolResult { is_error },
            SessionEvent::ApprovalRequested { .. } => {
                panic!("browser_open should not need approval")
            }
            _ => continue,
        }
    }
}

/// After the user takes control and hands back, a click by control number
/// is not done: the agent gets the page as the user left it instead.
#[tokio::test]
#[ignore]
async fn a_click_after_a_hand_back_reads_the_page_again_instead() {
    let base = serve().await;
    let (agent, mut rx) = setup(
        "hand-back",
        vec![
            call(
                "open",
                browser::OPEN,
                json!({ "url": format!("{base}/page") }),
            ),
            call("click", browser::CLICK, json!({ "n": 1 })),
            reply("done"),
        ],
    );
    agent.set_approval_mode("hand-back", ApprovalMode::FullAuto);
    agent.send_message("hand-back", "open and click").unwrap();
    assert!(matches!(
        until_end_or_request(&mut rx).await,
        Event::ToolResult { is_error: false }
    ));
    agent.take_browser_control("hand-back").unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    agent.hand_back_browser_control("hand-back");
    let events = until_end(&mut rx).await;
    assert!(events
        .iter()
        .any(|e| matches!(e, SessionEvent::BrowserControlReturned { .. })));
    let (is_error, output) = tool_result(&events).unwrap();
    assert!(!is_error, "{output}");
    assert!(output.contains("handed it back"), "{output}");
    assert!(output.contains("not done"), "{output}");
    assert!(output.contains("button \"Plain\""), "{output}");
}
