//! Plugins (PRD §6.2 Plugin architecture; ADR 0020): a plugin registers a
//! tool, which the agent offers beside the built-in ones and runs like a
//! command, under the same approval and sandbox; a plugin that fails to
//! load leaves the agent working with the rest.

use std::{
    collections::VecDeque,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    sandbox::Sandbox,
    tools::{ToolBox, BASH},
    Agent,
};
use api_types::{
    ApprovalDecision, ApprovalKind, ApprovalMode, ExtensionState, SessionEnvelope, SessionEvent,
    TurnEndReason,
};
use serde_json::{json, Value};
use services::EventService;
use tokio::sync::{broadcast, mpsc};

#[derive(Default)]
struct FakeModel {
    replies: Mutex<VecDeque<Vec<ModelEvent>>>,
    requests: Mutex<Vec<ModelRequest>>,
}

impl ModelClient for FakeModel {
    fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        self.requests.lock().unwrap().push(request);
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

fn folder(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-plugins-{}-{}-{name}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// Writes plugin `id` into `plugins` with `manifest` and an executable
/// `run.sh` holding `script`.
fn write_plugin(plugins: &Path, id: &str, manifest: &str, script: &str) -> PathBuf {
    let dir = plugins.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plugin.json"), manifest).unwrap();
    let run = dir.join("run.sh");
    std::fs::write(&run, script).unwrap();
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).unwrap();
    dir
}

const WORDS: &str = r#"{
  "name": "Words",
  "description": "Text helpers",
  "tools": [{
    "name": "count",
    "description": "Count the words in the given text",
    "input_schema": { "type": "object", "properties": { "text": { "type": "string" } } },
    "command": ["./run.sh", "--words"]
  }]
}"#;

/// Prints its folder, its argument, the call's input and where it runs.
const SCRIPT: &str = "#!/bin/sh\necho \"plugin=$(basename \"$INGENIOUS_PLUGIN_DIR\") arg=$1\"\necho \"input=$INGENIOUS_TOOL_INPUT\"\necho \"cwd=$(pwd)\"\n";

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

struct Setup {
    agent: Agent,
    model: Arc<FakeModel>,
    rx: broadcast::Receiver<SessionEnvelope>,
    plugins: PathBuf,
    root: PathBuf,
}

fn setup(sandbox: Sandbox, replies: Vec<Vec<ModelEvent>>) -> Setup {
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies.into()),
        ..FakeModel::default()
    });
    let events = EventService::new();
    let rx = events.subscribe();
    let agent = Agent::new(model.clone(), events).with_sandbox(sandbox);
    let root = folder("project");
    agent.open_session("s1", ToolBox::new(&root));
    let plugins = folder("plugins");
    agent.extensions().set_plugin_folder(plugins.clone());
    Setup {
        agent,
        model,
        rx,
        plugins,
        root,
    }
}

async fn next(rx: &mut broadcast::Receiver<SessionEnvelope>) -> SessionEvent {
    tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .expect("timed out waiting for a session event")
        .unwrap()
        .event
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

fn result(events: &[SessionEvent]) -> (String, bool) {
    events
        .iter()
        .find_map(|e| match e {
            SessionEvent::ToolResult {
                output, is_error, ..
            } => Some((output.clone(), *is_error)),
            _ => None,
        })
        .expect("a tool result")
}

#[tokio::test]
async fn a_plugin_tool_is_offered_and_runs_in_the_project_after_approval() {
    let mut s = setup(
        Sandbox::Off,
        vec![
            call("t1", "plugin__words__count", json!({ "text": "a b" })),
            reply("done"),
        ],
    );
    write_plugin(&s.plugins, "words", WORDS, SCRIPT);
    let loaded = s.agent.extensions().load_plugins().await;
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].name, "Words");
    assert_eq!(loaded[0].status.state, ExtensionState::Ready);
    assert_eq!(loaded[0].status.tools[0].offered_as, "plugin__words__count");
    s.agent.set_approval_mode("s1", ApprovalMode::AutoEdit);

    s.agent.send_message("s1", "count").unwrap();
    let request = loop {
        match next(&mut s.rx).await {
            event @ SessionEvent::ApprovalRequested { .. } => break event,
            SessionEvent::TurnEnded { .. } => panic!("the turn ended without asking"),
            _ => {}
        }
    };
    let SessionEvent::ApprovalRequested { kind, command, .. } = request else {
        unreachable!()
    };
    assert_eq!(kind, ApprovalKind::Command);
    assert_eq!(
        command.as_deref(),
        Some(r#"plugin__words__count {"text":"a b"}"#)
    );
    assert!(s
        .agent
        .answer_approval("s1", "t1", ApprovalDecision::Approve));
    let events = until_end(&mut s.rx).await;

    let (output, is_error) = result(&events);
    assert!(!is_error, "{output}");
    assert!(output.contains("plugin=words arg=--words"), "{output}");
    assert!(output.contains(r#"input={"text":"a b"}"#), "{output}");
    assert!(
        output.contains(&format!("cwd={}", s.root.display())),
        "{output}"
    );
    // Its output streams like a command's.
    assert!(events.iter().any(
        |e| matches!(e, SessionEvent::ToolOutput { text, .. } if text.contains("arg=--words"))
    ));
    let requests = s.model.requests.lock().unwrap();
    let names: Vec<_> = requests[0].tools.iter().map(|t| t.name).collect();
    assert!(names.contains(&"plugin__words__count"), "{names:?}");
    assert!(names.contains(&BASH), "{names:?}");
}

#[tokio::test]
async fn a_denied_plugin_tool_does_not_run() {
    let mut s = setup(
        Sandbox::Off,
        vec![
            call("t1", "plugin__words__count", json!({ "text": "x" })),
            reply("ok"),
        ],
    );
    let marker = s.root.join("ran");
    write_plugin(
        &s.plugins,
        "words",
        WORDS,
        &format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
    );
    s.agent.extensions().load_plugins().await;
    s.agent.set_approval_mode("s1", ApprovalMode::Ask);
    s.agent.send_message("s1", "count").unwrap();
    loop {
        if let SessionEvent::ApprovalRequested { .. } = next(&mut s.rx).await {
            break;
        }
    }
    assert!(s.agent.answer_approval("s1", "t1", ApprovalDecision::Deny));
    let events = until_end(&mut s.rx).await;
    assert!(result(&events).1);
    assert!(!marker.exists());
}

#[tokio::test]
async fn a_plugin_tool_runs_inside_the_same_sandbox_as_a_command() {
    let mut s = setup(
        Sandbox::Unavailable("no sandbox here".into()),
        vec![
            call("t1", "plugin__words__count", json!({})),
            call("t2", BASH, json!({ "command": "echo hi" })),
            reply("done"),
        ],
    );
    write_plugin(&s.plugins, "words", WORDS, SCRIPT);
    s.agent.extensions().load_plugins().await;
    s.agent.send_message("s1", "count").unwrap();
    let events = until_end(&mut s.rx).await;
    let outputs: Vec<String> = events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::ToolResult { output, .. } => Some(output.clone()),
            _ => None,
        })
        .collect();
    // An unusable sandbox refuses the plugin's tool exactly as it refuses
    // a command, rather than running it unconfined.
    assert_eq!(outputs.len(), 2);
    assert_eq!(outputs[0], outputs[1]);
    assert!(outputs[0].contains("sandbox is unavailable: no sandbox here"));
}

#[tokio::test]
async fn a_plugin_that_fails_to_load_leaves_the_agent_working() {
    let mut s = setup(Sandbox::Off, vec![reply("still here")]);
    write_plugin(&s.plugins, "words", WORDS, SCRIPT);
    write_plugin(&s.plugins, "broken", "{ not json", SCRIPT);
    std::fs::create_dir_all(s.plugins.join("empty")).unwrap();
    write_plugin(
        &s.plugins,
        "badname",
        r#"{ "tools": [{ "name": "two words", "description": "x", "command": ["./run.sh"] }] }"#,
        SCRIPT,
    );
    let loaded = s.agent.extensions().load_plugins().await;
    let states: Vec<_> = loaded
        .iter()
        .map(|p| (p.id.as_str(), p.status.state))
        .collect();
    assert_eq!(
        states,
        [
            ("badname", ExtensionState::Failed),
            ("broken", ExtensionState::Failed),
            ("empty", ExtensionState::Failed),
            ("words", ExtensionState::Ready),
        ]
    );
    assert!(loaded[0]
        .status
        .error
        .as_ref()
        .unwrap()
        .contains("two words"));
    assert!(loaded[1]
        .status
        .error
        .as_ref()
        .unwrap()
        .contains("plugin.json is not valid"));
    assert!(loaded[2]
        .status
        .error
        .as_ref()
        .unwrap()
        .contains("cannot read plugin.json"));

    s.agent.send_message("s1", "hello").unwrap();
    let events = until_end(&mut s.rx).await;
    assert!(matches!(
        events.last(),
        Some(SessionEvent::TurnEnded {
            reason: TurnEndReason::Completed,
            ..
        })
    ));
    let requests = s.model.requests.lock().unwrap();
    let names: Vec<_> = requests[0].tools.iter().map(|t| t.name).collect();
    assert!(names.contains(&BASH));
    let plugin_tools: Vec<_> = names.iter().filter(|n| n.starts_with("plugin__")).collect();
    assert_eq!(plugin_tools, [&"plugin__words__count"]);
}

#[tokio::test]
async fn no_plugins_folder_means_no_plugins() {
    let s = setup(Sandbox::Off, Vec::new());
    std::fs::remove_dir_all(&s.plugins).unwrap();
    assert!(s.agent.extensions().load_plugins().await.is_empty());
    assert!(s.agent.extensions().tools().is_empty());
}

fn offered(model: &FakeModel, request: usize) -> Vec<&'static str> {
    let requests = model.requests.lock().unwrap();
    requests[request]
        .tools
        .iter()
        .map(|t| t.name)
        .filter(|n| n.starts_with("plugin__"))
        .collect()
}

#[tokio::test]
async fn a_reload_picks_up_a_changed_plugin_for_the_next_request() {
    let mut s = setup(
        Sandbox::Off,
        vec![reply("one"), reply("two"), reply("three")],
    );
    write_plugin(&s.plugins, "words", WORDS, SCRIPT);
    s.agent.load_plugins().await;
    s.agent.send_message("s1", "hello").unwrap();
    until_end(&mut s.rx).await;
    assert_eq!(offered(&s.model, 0), ["plugin__words__count"]);

    // Changed without a restart: a second tool, and a plugin removed.
    write_plugin(
        &s.plugins,
        "words",
        &WORDS.replace(
            r#""tools": ["#,
            r#""tools": [{ "name": "lines", "description": "Count lines", "command": ["./run.sh"] },"#,
        ),
        SCRIPT,
    );
    s.agent.load_plugins().await;
    s.agent.send_message("s1", "again").unwrap();
    until_end(&mut s.rx).await;
    assert_eq!(
        offered(&s.model, 1),
        ["plugin__words__lines", "plugin__words__count"]
    );

    std::fs::remove_dir_all(s.plugins.join("words")).unwrap();
    assert!(s.agent.load_plugins().await.is_empty());
    s.agent.send_message("s1", "and again").unwrap();
    until_end(&mut s.rx).await;
    assert!(offered(&s.model, 2).is_empty());
}

#[tokio::test]
async fn a_plugin_that_fails_on_reload_keeps_its_earlier_version_in_use() {
    let mut s = setup(
        Sandbox::Off,
        vec![
            call("t1", "plugin__words__count", json!({ "text": "a" })),
            reply("done"),
        ],
    );
    write_plugin(&s.plugins, "words", WORDS, SCRIPT);
    s.agent.load_plugins().await;
    write_plugin(&s.plugins, "words", "{ not json", SCRIPT);
    let reloaded = s.agent.load_plugins().await;
    assert_eq!(reloaded[0].status.state, ExtensionState::Ready);
    assert!(reloaded[0]
        .status
        .error
        .as_ref()
        .unwrap()
        .contains("plugin.json is not valid"));
    assert_eq!(reloaded[0].name, "Words");
    assert_eq!(
        reloaded[0].status.tools[0].offered_as,
        "plugin__words__count"
    );

    s.agent.set_approval_mode("s1", ApprovalMode::FullAuto);
    s.agent.send_message("s1", "count").unwrap();
    let events = until_end(&mut s.rx).await;
    let (output, is_error) = result(&events);
    assert!(!is_error, "{output}");
    assert!(output.contains("plugin=words arg=--words"), "{output}");
}
