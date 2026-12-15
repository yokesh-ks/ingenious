//! Model providers as plugins (PRD §6.2 Plugin architecture; ADR 0020): a
//! plugin adds a provider whose models join the catalogue and serve
//! sessions through the same agent loop, while the providers already there
//! keep working unchanged.

use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use agent::{
    model::{ModelClient, ModelError, ModelEvent, ModelRequest},
    providers::ModelChoice,
    tools::ToolBox,
    Agent,
};
use api_types::{
    ApprovalMode, ExtensionState, ReasoningEffort, SessionEnvelope, SessionEvent, TurnEndReason,
};
use services::EventService;
use tokio::sync::{broadcast, mpsc};

/// The provider already there: it always says "fine".
struct Fine;

impl ModelClient for Fine {
    fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        let (tx, rx) = mpsc::channel(4);
        tokio::spawn(async move {
            let _ = tx.send(Ok(ModelEvent::TextDelta("fine".into()))).await;
        });
        rx
    }
}

fn folder(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-provider-plugins-{}-{}-{name}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

const MANIFEST: &str = r#"{
  "name": "Local",
  "providers": [{
    "id": "echo",
    "name": "Echo models",
    "command": ["python3", "./serve.py"],
    "models": [
      { "id": "small", "name": "Small", "efforts": ["low", "high"] },
      { "id": "broken" },
      { "id": "refuses" }
    ]
  }]
}"#;

/// Answers a request as the protocol in `extensions::provider` says.
const SERVE: &str = r#"import json, os, sys
req = json.loads(sys.stdin.readline())
def out(o): print(json.dumps(o), flush=True)
if req["model"] == "broken":
    sys.stderr.write("cannot reach the model\n")
    sys.exit(3)
if req["model"] == "refuses":
    out({"type": "error", "message": "quota exceeded"})
    sys.exit(0)
last = req["messages"][-1]["content"]
results = [b for b in last if b["type"] == "tool_result"]
if results:
    out({"type": "text", "text": "the command said " + results[0]["content"].strip()})
elif "run" in json.dumps(last):
    out({"type": "reasoning", "text": "I should run it"})
    out({"type": "tool_use", "id": "c1", "name": "bash", "input": {"command": "echo from-plugin"}})
else:
    out({"type": "text", "text": "model=%s effort=%s " % (req["model"], req["effort"])})
    out({"type": "text", "text": "tools=%s in=%s" % (len(req["tools"]) > 0, os.path.basename(os.getcwd()))})
out({"type": "usage", "input": 7, "output": 3})
"#;

fn write_plugin(plugins: &Path, id: &str, manifest: &str) {
    let dir = plugins.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plugin.json"), manifest).unwrap();
    std::fs::write(dir.join("serve.py"), SERVE).unwrap();
    std::fs::set_permissions(dir.join("serve.py"), std::fs::Permissions::from_mode(0o644)).unwrap();
}

struct Setup {
    agent: Agent,
    rx: broadcast::Receiver<SessionEnvelope>,
    plugins: PathBuf,
    root: PathBuf,
}

fn setup() -> Setup {
    let events = EventService::new();
    let rx = events.subscribe();
    let agent = Agent::new(Arc::new(Fine), events);
    let plugins = folder("plugins");
    agent.extensions().set_plugin_folder(plugins.clone());
    Setup {
        agent,
        rx,
        plugins,
        root: folder("project"),
    }
}

fn choice(model: &str) -> ModelChoice {
    ModelChoice {
        provider: "plugin__local__echo".into(),
        model: model.into(),
        effort: None,
    }
}

async fn until_end(
    rx: &mut broadcast::Receiver<SessionEnvelope>,
    session: &str,
) -> Vec<SessionEvent> {
    let mut out = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), rx.recv())
            .await
            .expect("timed out waiting for a session event")
            .unwrap()
            .event;
        if event.session_id() != session {
            continue;
        }
        let end = matches!(event, SessionEvent::TurnEnded { .. });
        out.push(event);
        if end {
            return out;
        }
    }
}

/// The text of every settled assistant message.
fn said(events: &[SessionEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::AssistantMessage { content, .. } => Some(
                content
                    .iter()
                    .filter_map(|b| b["text"].as_str())
                    .collect::<String>(),
            ),
            _ => None,
        })
        .filter(|text| !text.is_empty())
        .collect()
}

fn ended(events: &[SessionEvent]) -> &TurnEndReason {
    match events.last() {
        Some(SessionEvent::TurnEnded { reason, .. }) => reason,
        other => panic!("not the end of a turn: {other:?}"),
    }
}

#[tokio::test]
async fn a_plugin_provider_s_models_join_the_catalogue_and_serve_a_session() {
    let mut s = setup();
    write_plugin(&s.plugins, "local", MANIFEST);
    let loaded = s.agent.load_plugins().await;
    assert_eq!(loaded[0].status.state, ExtensionState::Ready);
    assert_eq!(loaded[0].providers[0].id, "plugin__local__echo");
    assert_eq!(
        loaded[0].providers[0].models,
        ["Small", "broken", "refuses"]
    );

    let catalog = s.agent.providers().catalog();
    let ids: Vec<_> = catalog.providers.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["default", "plugin__local__echo"]);
    let echo = &catalog.providers[1];
    assert_eq!(echo.name, "Echo models");
    assert_eq!(echo.models[0].name, "Small");
    assert_eq!(echo.models[0].efforts.len(), 2);
    // The provider already there stays the default.
    assert_eq!(catalog.default.unwrap().provider, "default");

    let pick = ModelChoice {
        effort: Some(ReasoningEffort::High),
        ..choice("small")
    };
    s.agent
        .open_session_with("p1", ToolBox::new(&s.root), &pick)
        .unwrap();
    s.agent.send_message("p1", "hello").unwrap();
    let events = until_end(&mut s.rx, "p1").await;
    assert_eq!(ended(&events), &TurnEndReason::Completed);
    assert_eq!(
        said(&events),
        ["model=small effort=high tools=True in=local"]
    );
    assert!(events.iter().any(|e| matches!(
        e,
        SessionEvent::StepEnded { usage: Some(u), .. } if u.input == 7 && u.output == 3
    )));
}

#[tokio::test]
async fn a_plugin_provider_drives_tool_calls_through_the_same_loop() {
    let mut s = setup();
    write_plugin(&s.plugins, "local", MANIFEST);
    s.agent.load_plugins().await;
    s.agent
        .open_session_with("p1", ToolBox::new(&s.root), &choice("small"))
        .unwrap();
    s.agent.set_approval_mode("p1", ApprovalMode::FullAuto);
    s.agent.send_message("p1", "run it").unwrap();
    let events = until_end(&mut s.rx, "p1").await;
    assert_eq!(ended(&events), &TurnEndReason::Completed);
    assert!(events.iter().any(
        |e| matches!(e, SessionEvent::ReasoningDelta { chunk, .. } if chunk == "I should run it")
    ));
    assert!(events.iter().any(
        |e| matches!(e, SessionEvent::ToolResult { output, .. } if output.contains("from-plugin"))
    ));
    let text = said(&events);
    assert!(
        text.last().unwrap().starts_with("the command said"),
        "{text:?}"
    );
    assert!(text.last().unwrap().contains("from-plugin"), "{text:?}");
}

#[tokio::test]
async fn a_failing_plugin_provider_ends_the_turn_with_its_reason() {
    let mut s = setup();
    write_plugin(&s.plugins, "local", MANIFEST);
    s.agent.load_plugins().await;
    for (session, model, reason) in [
        ("p1", "broken", "cannot reach the model"),
        ("p2", "refuses", "quota exceeded"),
    ] {
        s.agent
            .open_session_with(session, ToolBox::new(&s.root), &choice(model))
            .unwrap();
        s.agent.send_message(session, "hello").unwrap();
        let events = until_end(&mut s.rx, session).await;
        let TurnEndReason::Error { message, .. } = ended(&events) else {
            panic!("{model} should fail");
        };
        assert!(message.contains(reason), "{message}");
    }
}

#[tokio::test]
async fn the_provider_already_there_keeps_working_beside_a_plugin_provider() {
    let mut s = setup();
    write_plugin(&s.plugins, "local", MANIFEST);
    // A plugin whose provider is wrong adds nothing and breaks nothing.
    write_plugin(
        &s.plugins,
        "nomodels",
        r#"{ "providers": [{ "id": "x", "command": ["true"], "models": [] }] }"#,
    );
    let loaded = s.agent.load_plugins().await;
    assert_eq!(loaded[1].status.state, ExtensionState::Failed);
    assert!(loaded[1]
        .status
        .error
        .as_ref()
        .unwrap()
        .contains("offers no models"));
    s.agent.open_session("d1", ToolBox::new(&s.root));
    s.agent.send_message("d1", "hello").unwrap();
    let events = until_end(&mut s.rx, "d1").await;
    assert_eq!(ended(&events), &TurnEndReason::Completed);
    assert_eq!(said(&events), ["fine"]);
}

#[tokio::test]
async fn a_plugin_s_provider_leaves_the_catalogue_with_its_plugin() {
    let s = setup();
    write_plugin(&s.plugins, "local", MANIFEST);
    s.agent.load_plugins().await;
    assert!(s.agent.providers().get("plugin__local__echo").is_some());
    std::fs::remove_dir_all(s.plugins.join("local")).unwrap();
    s.agent.load_plugins().await;
    assert!(s.agent.providers().get("plugin__local__echo").is_none());
    assert!(s.agent.providers().get("default").is_some());
}

#[tokio::test]
async fn a_reload_moves_an_open_session_to_the_changed_provider() {
    let mut s = setup();
    write_plugin(&s.plugins, "local", MANIFEST);
    s.agent.load_plugins().await;
    s.agent
        .open_session_with("p1", ToolBox::new(&s.root), &choice("small"))
        .unwrap();
    s.agent.send_message("p1", "hello").unwrap();
    let events = until_end(&mut s.rx, "p1").await;
    assert!(said(&events)[0].starts_with("model=small"));

    // The provider's program and models change without a restart.
    let dir = s.plugins.join("local");
    std::fs::write(
        dir.join("v2.py"),
        "import sys\nsys.stdin.readline()\nprint('{\"type\": \"text\", \"text\": \"v2\"}')\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("plugin.json"),
        MANIFEST
            .replace("./serve.py", "./v2.py")
            .replace(r#""name": "Small""#, r#""name": "Small v2""#),
    )
    .unwrap();
    s.agent.load_plugins().await;
    let catalog = s.agent.providers().catalog();
    assert_eq!(catalog.providers[1].models[0].name, "Small v2");
    s.agent.send_message("p1", "hello").unwrap();
    let events = until_end(&mut s.rx, "p1").await;
    assert_eq!(said(&events), ["v2"]);

    // A manifest that no longer loads keeps the provider in use.
    std::fs::write(dir.join("plugin.json"), "{ not json").unwrap();
    let reloaded = s.agent.load_plugins().await;
    assert_eq!(reloaded[0].status.state, ExtensionState::Ready);
    assert!(reloaded[0].status.error.is_some());
    s.agent.send_message("p1", "hello").unwrap();
    let events = until_end(&mut s.rx, "p1").await;
    assert_eq!(said(&events), ["v2"]);
}

/// The agent loop talks to every provider through the model interface:
/// none of its own code names a provider adapter.
#[test]
fn the_agent_core_carries_no_provider_specific_code() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut core = vec![src.join("model.rs"), src.join("tools.rs")];
    core.extend(
        std::fs::read_dir(src.join("extensions"))
            .unwrap()
            .map(|e| e.unwrap().path()),
    );
    let mut text: Vec<(PathBuf, String)> = core
        .into_iter()
        .map(|p| (p.clone(), std::fs::read_to_string(p).unwrap()))
        .collect();
    // The crate root declares the adapter modules; the rest is the loop.
    let lib = std::fs::read_to_string(src.join("lib.rs")).unwrap();
    let lib: String = lib
        .lines()
        .filter(|l| !l.trim_start().starts_with("pub mod") && !l.trim_start().starts_with("mod "))
        .collect::<Vec<_>>()
        .join("\n");
    text.push((src.join("lib.rs"), lib));
    for (path, text) in text {
        for adapter in ["anthropic::", "openai_compat::", "openai_responses::"] {
            assert!(!text.contains(adapter), "{} uses {adapter}", path.display());
        }
    }
}
