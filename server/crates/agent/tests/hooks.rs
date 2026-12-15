//! Hooks (PRD §6.1 Hooks; ADR 0021): the user's scripts run before or after
//! a tool call. A hook after an edit can format the file, and the session
//! shows the formatted change; a hook before a command can stop it and tell
//! the agent why; a hook that fails leaves the turn going.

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
    tools::{ToolBox, BASH, EDIT, READ},
    Agent,
};
use api_types::{ApprovalMode, SessionEnvelope, SessionEvent, TurnEndReason};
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
        "ig-hooks-{}-{}-{name}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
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

struct Setup {
    agent: Agent,
    model: Arc<FakeModel>,
    rx: broadcast::Receiver<SessionEnvelope>,
    hooks: PathBuf,
    root: PathBuf,
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.hooks);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn setup(sandbox: Sandbox, hooks_json: &str, replies: Vec<Vec<ModelEvent>>) -> Setup {
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies.into()),
        ..FakeModel::default()
    });
    let events = EventService::new();
    let rx = events.subscribe();
    let hooks = folder("hooks");
    std::fs::write(hooks.join("hooks.json"), hooks_json).unwrap();
    let agent = Agent::new(model.clone(), events)
        .with_sandbox(sandbox)
        .with_hooks(&hooks);
    let root = folder("project");
    agent.open_session("s1", ToolBox::new(&root));
    agent.set_approval_mode("s1", ApprovalMode::FullAuto);
    Setup {
        agent,
        model,
        rx,
        hooks,
        root,
    }
}

/// Writes an executable script `name` holding `script` into `dir`.
fn script(dir: &Path, name: &str, script: &str) {
    let path = dir.join(name);
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

async fn until_end(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Vec<SessionEvent> {
    let mut out = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(20), rx.recv())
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

fn results(events: &[SessionEvent]) -> Vec<(String, bool)> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::ToolResult {
                output, is_error, ..
            } => Some((output.clone(), *is_error)),
            _ => None,
        })
        .collect()
}

fn ended(events: &[SessionEvent]) -> TurnEndReason {
    events
        .iter()
        .find_map(|e| match e {
            SessionEvent::TurnEnded { reason, .. } => Some(reason.clone()),
            _ => None,
        })
        .expect("the turn ended")
}

/// The text of the tool result the model received in request `n`.
fn sent_result(model: &FakeModel, n: usize) -> (String, bool) {
    let requests = model.requests.lock().unwrap();
    requests[n]
        .messages
        .iter()
        .flat_map(|m| m.content.iter())
        .find_map(|b| match b {
            ContentBlock::ToolResult {
                content, is_error, ..
            } => Some((content.clone(), *is_error)),
            _ => None,
        })
        .expect("a tool result in the request")
}

const FORMAT_AFTER_EDIT: &str = r#"{ "hooks": [
  { "when": "after", "tools": ["write", "edit"], "command": "./format.sh \"$INGENIOUS_FILE\"" }
] }"#;

#[tokio::test]
async fn a_hook_after_an_edit_formats_the_file_and_the_session_shows_it() {
    let mut s = setup(
        Sandbox::Off,
        FORMAT_AFTER_EDIT,
        vec![
            call(
                "t1",
                EDIT,
                json!({ "file_path": "a.txt", "old_string": "one", "new_string": "two  " }),
            ),
            reply("done"),
        ],
    );
    // The "formatter" trims trailing spaces in place.
    script(
        &s.hooks,
        "format.sh",
        "#!/bin/sh\nsed -i 's/ *$//' \"$1\"\n",
    );
    std::fs::write(s.root.join("a.txt"), "one\n").unwrap();
    s.agent.send_message("s1", "edit it").unwrap();
    let events = until_end(&mut s.rx).await;

    assert_eq!(
        std::fs::read_to_string(s.root.join("a.txt")).unwrap(),
        "two\n"
    );
    let diff = events
        .iter()
        .find_map(|e| match e {
            SessionEvent::FileChanged { diff, .. } => Some(diff.clone()),
            _ => None,
        })
        .expect("the edit is shown as a change");
    assert!(diff.contains("+two\n"), "{diff}");
    assert!(
        !diff.contains("two  "),
        "the diff shows the formatted file: {diff}"
    );
    let (output, is_error) = &results(&events)[0];
    assert!(!is_error);
    assert!(
        output.contains("A hook changed a.txt after this call; read it again before editing it."),
        "{output}"
    );
    assert_eq!(ended(&events), TurnEndReason::Completed);
}

#[tokio::test]
async fn a_hook_after_an_edit_that_changes_nothing_adds_nothing() {
    let mut s = setup(
        Sandbox::Off,
        r#"{ "hooks": [ { "when": "after", "tools": ["edit"], "command": "true" } ] }"#,
        vec![
            call(
                "t1",
                EDIT,
                json!({ "file_path": "a.txt", "old_string": "one", "new_string": "two" }),
            ),
            reply("done"),
        ],
    );
    std::fs::write(s.root.join("a.txt"), "one\n").unwrap();
    s.agent.send_message("s1", "edit it").unwrap();
    let events = until_end(&mut s.rx).await;
    let (output, _) = &results(&events)[0];
    assert!(!output.contains("Hooks:"), "{output}");
}

const NO_RM: &str = r#"{ "hooks": [
  { "when": "before", "tools": ["bash"], "command": "./no-rm.sh" }
] }"#;

/// Stops any command that mentions `rm `.
const NO_RM_SCRIPT: &str = "#!/bin/sh\ncase \"$INGENIOUS_TOOL_INPUT\" in\n  *'rm '*) echo 'rm is not allowed here; move files to trash/ instead'; exit 2;;\nesac\n";

#[tokio::test]
async fn a_hook_that_blocks_a_command_stops_it_and_tells_the_agent_why() {
    let mut s = setup(
        Sandbox::Off,
        NO_RM,
        vec![
            call("t1", BASH, json!({ "command": "rm keep.txt" })),
            call("t2", BASH, json!({ "command": "echo ok > ran.txt" })),
            reply("done"),
        ],
    );
    script(&s.hooks, "no-rm.sh", NO_RM_SCRIPT);
    std::fs::write(s.root.join("keep.txt"), "x").unwrap();
    s.agent.send_message("s1", "clean up").unwrap();
    let events = until_end(&mut s.rx).await;

    assert!(s.root.join("keep.txt").exists(), "the command did not run");
    let (output, is_error) = &results(&events)[0];
    assert!(is_error);
    let why =
        "The hook `./no-rm.sh` blocked this bash call before it ran: rm is not allowed here; \
               move files to trash/ instead";
    assert_eq!(output, why);
    // The agent reads the same reason, and the turn goes on.
    assert_eq!(sent_result(&s.model, 1), (why.to_string(), true));
    assert!(s.root.join("ran.txt").exists(), "the next command ran");
    assert_eq!(ended(&events), TurnEndReason::Completed);
}

#[tokio::test]
async fn a_blocked_command_is_not_offered_for_approval() {
    let mut s = setup(
        Sandbox::Off,
        NO_RM,
        vec![
            call("t1", BASH, json!({ "command": "rm keep.txt" })),
            reply("ok"),
        ],
    );
    script(&s.hooks, "no-rm.sh", NO_RM_SCRIPT);
    s.agent.set_approval_mode("s1", ApprovalMode::Ask);
    s.agent.send_message("s1", "clean up").unwrap();
    let events = until_end(&mut s.rx).await;
    assert!(!events
        .iter()
        .any(|e| matches!(e, SessionEvent::ApprovalRequested { .. })));
    assert!(results(&events)[0].1);
}

#[tokio::test]
async fn hooks_that_fail_do_not_lose_the_turn() {
    let mut s = setup(
        Sandbox::Off,
        r#"{ "hooks": [
          { "when": "before", "command": "echo broken >&2; exit 1" },
          { "when": "after", "tools": ["bash"], "command": "no-such-program-for-hooks" },
          { "when": "before", "tools": ["read"], "command": "sleep 5", "timeout_secs": 1 }
        ] }"#,
        vec![
            call("t1", BASH, json!({ "command": "echo hi" })),
            call("t2", READ, json!({ "file_path": "a.txt" })),
            reply("done"),
        ],
    );
    std::fs::write(s.root.join("a.txt"), "content\n").unwrap();
    s.agent.send_message("s1", "go").unwrap();
    let events = until_end(&mut s.rx).await;
    let results = results(&events);

    let (shell, is_error) = &results[0];
    assert!(!is_error);
    assert!(shell.starts_with("hi\n"), "the command still ran: {shell}");
    assert!(
        shell.contains(
            "The hook `echo broken >&2; exit 1` (before bash) failed with exit code 1: broken"
        ),
        "{shell}"
    );
    assert!(
        shell.contains(
            "The hook `no-such-program-for-hooks` (after bash) failed with exit code 127"
        ),
        "{shell}"
    );
    let (read, is_error) = &results[1];
    assert!(!is_error);
    assert!(read.contains("content"), "the read still ran: {read}");
    assert!(
        read.contains(
            "The hook `sleep 5` (before read) did not finish within 1 s and was stopped."
        ),
        "{read}"
    );
    assert_eq!(ended(&events), TurnEndReason::Completed);
}

#[tokio::test]
async fn an_invalid_hooks_file_runs_no_hooks_and_says_so() {
    let mut s = setup(
        Sandbox::Off,
        "{ not json",
        vec![
            call("t1", BASH, json!({ "command": "echo hi" })),
            reply("done"),
        ],
    );
    s.agent.send_message("s1", "go").unwrap();
    let events = until_end(&mut s.rx).await;
    let (output, is_error) = &results(&events)[0];
    assert!(!is_error);
    assert!(output.starts_with("hi\n"));
    assert!(output.contains("No hooks ran:") && output.contains("hooks.json is not valid"));
    assert_eq!(ended(&events), TurnEndReason::Completed);
}

#[tokio::test]
async fn hooks_run_inside_the_same_sandbox_as_commands() {
    let mut s = setup(
        Sandbox::Unavailable("no sandbox here".into()),
        r#"{ "hooks": [ { "when": "before", "command": "touch hooked.txt" } ] }"#,
        vec![
            call("t1", READ, json!({ "file_path": "a.txt" })),
            reply("done"),
        ],
    );
    std::fs::write(s.root.join("a.txt"), "content\n").unwrap();
    s.agent.send_message("s1", "go").unwrap();
    let events = until_end(&mut s.rx).await;
    // With no usable sandbox the hook is refused exactly as a command is,
    // rather than run unconfined.
    assert!(!s.root.join("hooked.txt").exists());
    let (output, _) = &results(&events)[0];
    assert!(
        output.contains("(before read) could not run:") && output.contains("no sandbox here"),
        "{output}"
    );
}

#[tokio::test]
async fn a_hook_sees_the_call_and_runs_in_the_project() {
    let mut s = setup(
        Sandbox::Off,
        r#"{ "hooks": [ { "when": "after", "tools": ["bash"], "command": "./log.sh" } ] }"#,
        vec![
            call("t1", BASH, json!({ "command": "exit 3" })),
            reply("done"),
        ],
    );
    script(
        &s.hooks,
        "log.sh",
        "#!/bin/sh\nprintf '%s|%s|%s|%s' \"$INGENIOUS_HOOK\" \"$INGENIOUS_TOOL_NAME\" \"$INGENIOUS_TOOL_INPUT\" \"$INGENIOUS_TOOL_FAILED\" > seen.txt\n",
    );
    s.agent.send_message("s1", "go").unwrap();
    until_end(&mut s.rx).await;
    assert_eq!(
        std::fs::read_to_string(s.root.join("seen.txt")).unwrap(),
        r#"after|bash|{"command":"exit 3"}|1"#
    );
}

#[tokio::test]
async fn a_helper_agent_runs_the_same_hooks() {
    let mut s = setup(
        Sandbox::Off,
        NO_RM,
        vec![
            call(
                "t1",
                agent::tools::SUBAGENT,
                json!({ "task": "remove keep.txt" }),
            ),
            // The helper's own steps.
            call("h1", BASH, json!({ "command": "rm keep.txt" })),
            reply("could not remove it"),
            reply("done"),
        ],
    );
    script(&s.hooks, "no-rm.sh", NO_RM_SCRIPT);
    std::fs::write(s.root.join("keep.txt"), "x").unwrap();
    s.agent.send_message("s1", "clean up").unwrap();
    let events = until_end(&mut s.rx).await;
    assert!(s.root.join("keep.txt").exists());
    let blocked = events.iter().find_map(|e| match e {
        SessionEvent::HelperToolResult {
            output, is_error, ..
        } => Some((output.clone(), *is_error)),
        _ => None,
    });
    let (output, is_error) = blocked.expect("the helper's call was recorded");
    assert!(is_error);
    assert!(output.contains("blocked this bash call"), "{output}");
}
