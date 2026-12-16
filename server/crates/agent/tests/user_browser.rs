//! Use my browser (PRD §6.1 Browser, ADR 0024): with the setting on, the
//! agent's browser tools work in a new tab of the user's own browser, only
//! after the user approves that tab, in every approval mode; the tab shows
//! a banner; and nothing reaches a tab the agent did not open.
//!
//! The user's browser is a fake DevTools endpoint that answers like Chrome
//! and records every message it gets, so the tests can check what reached
//! it.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    browser::{self, user_tab},
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::ToolBox,
    Agent,
};
use api_types::{ApprovalDecision, ApprovalKind, ApprovalMode, SessionEnvelope, SessionEvent};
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

/// The tab the user already had open before the agent started.
const USER_TAB: &str = "user-tab-with-bank";

type Log = Arc<Mutex<Vec<Value>>>;

/// A fake browser: every connection is answered like Chrome's
/// browser-wide DevTools endpoint, including requests about the user's
/// own tab, so a refusal can only come from Ingenious.
async fn fake_browser() -> (String, Log) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!(
        "ws://{}/devtools/browser/fake",
        listener.local_addr().unwrap()
    );
    let log: Log = Arc::default();
    let seen = log.clone();
    tokio::spawn(async move {
        let mut tabs = 0;
        while let Ok((stream, _)) = listener.accept().await {
            let seen = seen.clone();
            tabs += 1;
            let tab = tabs;
            tokio::spawn(async move {
                let socket = tokio_tungstenite::accept_async(stream).await.unwrap();
                let (mut sink, mut stream) = socket.split();
                while let Some(Ok(Message::Text(text))) = stream.next().await {
                    let request: Value = serde_json::from_str(text.as_str()).unwrap();
                    seen.lock().unwrap().push(request.clone());
                    let mut answer =
                        json!({ "id": request["id"], "result": answer(&request, tab) });
                    if let Some(session) = request.get("sessionId") {
                        answer["sessionId"] = session.clone();
                    }
                    if sink.send(Message::text(answer.to_string())).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
    (address, log)
}

fn answer(request: &Value, tab: usize) -> Value {
    match request["method"].as_str().unwrap_or("") {
        "Target.createTarget" => json!({ "targetId": format!("agent-tab-{tab}") }),
        "Target.attachToTarget" => {
            json!({ "sessionId": format!("session-of-{}", request["params"]["targetId"].as_str().unwrap()) })
        }
        "Target.getTargets" => json!({ "targetInfos": [{ "targetId": USER_TAB, "type": "page" }] }),
        "Page.addScriptToEvaluateOnNewDocument" => json!({ "identifier": "banner-1" }),
        "Page.navigate" => json!({ "frameId": "frame" }),
        "Runtime.evaluate" if request["params"]["expression"] == "document.readyState" => {
            json!({ "result": { "type": "string", "value": "complete" } })
        }
        "Accessibility.getFullAXTree" => json!({ "nodes": [
            { "nodeId": "1", "role": { "value": "RootWebArea" }, "name": { "value": "Inbox" }, "childIds": ["2", "3"] },
            { "nodeId": "2", "parentId": "1", "role": { "value": "heading" }, "name": { "value": "Signed in as you" } },
            { "nodeId": "3", "parentId": "1", "role": { "value": "link" }, "name": { "value": "Messages" }, "backendDOMNodeId": 7 }
        ] }),
        _ => json!({}),
    }
}

fn methods(log: &Log) -> Vec<String> {
    log.lock()
        .unwrap()
        .iter()
        .map(|m| m["method"].as_str().unwrap_or("").to_string())
        .collect()
}

/// Waits for the fake browser to have received `method`.
async fn until_sent(log: &Log, method: &str) {
    for _ in 0..100 {
        if methods(log).iter().any(|m| m == method) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("{method} never reached the browser: {:?}", methods(log));
}

fn setup(
    session_id: &str,
    address: &str,
    replies: Vec<Vec<ModelEvent>>,
) -> (Agent, broadcast::Receiver<SessionEnvelope>) {
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies.into()),
    });
    let events = EventService::new();
    let rx = events.subscribe();
    let agent = Agent::new(model, events)
        .with_user_browser(user_tab::Locator::Address(address.to_string()));
    agent.open_session(session_id, ToolBox::new(std::env::temp_dir()));
    // Full-auto, and no network for commands: the tab still asks.
    agent.set_approval_mode(session_id, ApprovalMode::FullAuto);
    assert!(agent.set_use_my_browser(session_id, true));
    (agent, rx)
}

async fn next(rx: &mut broadcast::Receiver<SessionEnvelope>) -> SessionEvent {
    tokio::time::timeout(Duration::from_secs(20), rx.recv())
        .await
        .expect("timed out waiting for a session event")
        .unwrap()
        .event
}

/// The next approval card, failing if the turn ends first.
async fn until_request(
    rx: &mut broadcast::Receiver<SessionEnvelope>,
) -> (String, ApprovalKind, String) {
    loop {
        match next(rx).await {
            SessionEvent::ApprovalRequested {
                call_id,
                kind,
                command,
                ..
            } => return (call_id, kind, command.unwrap_or_default()),
            event @ SessionEvent::TurnEnded { .. } => {
                panic!("the turn ended without asking: {event:?}")
            }
            _ => {}
        }
    }
}

/// The result of tool call `id`.
async fn until_result(rx: &mut broadcast::Receiver<SessionEnvelope>, id: &str) -> (bool, String) {
    loop {
        match next(rx).await {
            SessionEvent::ToolResult {
                call_id,
                is_error,
                output,
                ..
            } if call_id == id => return (is_error, output),
            event @ SessionEvent::TurnEnded { .. } => panic!("no result for {id}: {event:?}"),
            _ => {}
        }
    }
}

#[tokio::test]
async fn use_my_browser_is_off_until_turned_on_for_a_session() {
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::new(Arc::new(FakeModel::default()), events);
    agent.open_session("s", ToolBox::new(std::env::temp_dir()));
    agent.open_session("other", ToolBox::new(std::env::temp_dir()));
    assert!(!agent.sandbox_info("s").unwrap().use_my_browser);
    assert!(!agent.uses_my_browser("s"));

    assert!(agent.set_use_my_browser("s", true));
    let SessionEvent::SandboxChanged {
        session_id,
        sandbox,
    } = next(&mut rx).await
    else {
        panic!("expected a sandbox change");
    };
    assert_eq!(session_id, "s");
    assert!(sandbox.use_my_browser);
    assert!(agent.sandbox_info("s").unwrap().use_my_browser);
    // Per session: the other one stays off.
    assert!(!agent.sandbox_info("other").unwrap().use_my_browser);
    assert!(!agent.set_use_my_browser("nope", true));

    assert!(agent.set_use_my_browser("s", false));
    assert!(!agent.sandbox_info("s").unwrap().use_my_browser);
}

#[tokio::test]
async fn each_tab_asks_for_approval_even_in_full_auto_and_shows_a_banner() {
    let (address, log) = fake_browser().await;
    let (agent, mut rx) = setup(
        "tabs",
        &address,
        vec![
            call(
                "open",
                browser::OPEN,
                json!({ "url": "https://mail.example/inbox" }),
            ),
            call(
                "again",
                browser::OPEN,
                json!({ "url": "https://mail.example/sent" }),
            ),
            call("close", browser::CLOSE, json!({})),
            call(
                "reopen",
                browser::OPEN,
                json!({ "url": "https://mail.example/inbox" }),
            ),
            reply("done"),
        ],
    );
    agent.send_message("tabs", "check my mail").unwrap();

    let (call_id, kind, command) = until_request(&mut rx).await;
    assert_eq!((call_id.as_str(), kind), ("open", ApprovalKind::BrowserTab));
    assert_eq!(
        command,
        "Agent wants to open a tab at https://mail.example/inbox in your browser"
    );
    // Nothing reaches the user's browser before they approve.
    assert!(log.lock().unwrap().is_empty(), "{:?}", methods(&log));
    assert!(agent.answer_approval("tabs", "open", ApprovalDecision::AlwaysAllow));

    let (is_error, output) = until_result(&mut rx, "open").await;
    assert!(!is_error, "{output}");
    assert!(output.contains("## Signed in as you"), "{output}");
    assert!(output.contains("[1] link \"Messages\""), "{output}");
    let banner = log
        .lock()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "Page.addScriptToEvaluateOnNewDocument")
        .cloned()
        .expect("the banner script was added");
    assert!(banner["params"]["source"]
        .as_str()
        .unwrap()
        .contains("the agent is controlling this tab"));
    assert_eq!(banner["sessionId"], "session-of-agent-tab-1");

    // Navigating in the approved tab opens no new tab, so it does not ask.
    let (is_error, output) = until_result(&mut rx, "again").await;
    assert!(!is_error, "{output}");

    // Closing hands the tab back: the banner goes and the agent detaches.
    let (is_error, output) = until_result(&mut rx, "close").await;
    assert!(!is_error, "{output}");
    until_sent(&log, "Target.detachFromTarget").await;
    until_sent(&log, "Page.removeScriptToEvaluateOnNewDocument").await;

    // A new tab asks again: "Always allow" approved one tab only.
    let (call_id, kind, _) = until_request(&mut rx).await;
    assert_eq!(
        (call_id.as_str(), kind),
        ("reopen", ApprovalKind::BrowserTab)
    );
    assert!(agent.answer_approval("tabs", "reopen", ApprovalDecision::Approve));
    let (is_error, output) = until_result(&mut rx, "reopen").await;
    assert!(!is_error, "{output}");

    let created = methods(&log)
        .iter()
        .filter(|m| *m == "Target.createTarget")
        .count();
    assert_eq!(created, 2, "{:?}", methods(&log));
}

#[tokio::test]
async fn a_denied_tab_is_never_opened() {
    let (address, log) = fake_browser().await;
    let (agent, mut rx) = setup(
        "denied",
        &address,
        vec![
            call(
                "open",
                browser::OPEN,
                json!({ "url": "https://bank.example" }),
            ),
            reply("ok"),
        ],
    );
    agent.send_message("denied", "check my bank").unwrap();
    let (call_id, kind, _) = until_request(&mut rx).await;
    assert_eq!((call_id.as_str(), kind), ("open", ApprovalKind::BrowserTab));
    assert!(agent.answer_approval("denied", "open", ApprovalDecision::Deny));
    let (is_error, output) = until_result(&mut rx, "open").await;
    assert!(is_error);
    assert!(output.contains("did not approve"), "{output}");
    assert!(log.lock().unwrap().is_empty(), "{:?}", methods(&log));
}

#[tokio::test]
async fn with_no_reachable_browser_the_tool_says_how_to_allow_one() {
    let (agent, mut rx) = setup(
        "unreachable",
        "ws://127.0.0.1:9/devtools/browser/none",
        vec![
            call(
                "open",
                browser::OPEN,
                json!({ "url": "https://example.com" }),
            ),
            reply("ok"),
        ],
    );
    let agent = agent.with_user_browser(user_tab::Locator::Profiles(vec![]));
    agent.send_message("unreachable", "open it").unwrap();
    let (is_error, output) = until_result(&mut rx, "open").await;
    assert!(is_error);
    assert!(output.contains("remote-debugging"), "{output}");
}

#[tokio::test]
async fn the_agent_cannot_reach_a_tab_it_did_not_open() {
    let (address, log) = fake_browser().await;
    let user_browser = user_tab::UserBrowser::connect(&address).await.unwrap();

    // Another tab cannot be attached to or closed, and the browser is not
    // even asked.
    assert!(user_browser.attach(USER_TAB).await.is_err());
    assert!(user_browser.close_tab(USER_TAB).await.is_err());
    assert!(log.lock().unwrap().is_empty(), "{:?}", methods(&log));

    // Its own tab's connection cannot list tabs or read browser-wide data.
    let mine = user_browser.new_tab().await.unwrap();
    assert!(user_browser.allowed().allows(&mine));
    assert!(!user_browser.allowed().allows(USER_TAB));
    let (session, tab) = user_browser.attach(&mine).await.unwrap();
    for method in [
        "Target.getTargets",
        "Target.attachToTarget",
        "Network.getAllCookies",
    ] {
        let err = tab.call(method, json!({})).await.unwrap_err();
        assert!(err.contains("not allowed"), "{method}: {err}");
    }
    tab.call("Accessibility.getFullAXTree", json!({}))
        .await
        .unwrap();

    let sent = log.lock().unwrap().clone();
    assert!(
        !sent.iter().any(|m| m.to_string().contains(USER_TAB)),
        "{sent:?}"
    );
    let browser_wide: Vec<&str> = sent
        .iter()
        .filter(|m| m.get("sessionId").is_none())
        .filter_map(|m| m["method"].as_str())
        .collect();
    assert_eq!(
        browser_wide,
        ["Target.createTarget", "Target.attachToTarget"]
    );
    assert!(sent
        .iter()
        .filter(|m| m.get("sessionId").is_some())
        .all(
            |m| m["sessionId"] == session.as_str() && m["method"] == "Accessibility.getFullAXTree"
        ));
}
