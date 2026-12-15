//! Slash commands typed in the composer (PRD §6.1 Project instructions:
//! `/init` generates a first `AGENTS.md`; PRD §6.1 Code review command:
//! `/review` returns prioritised findings without changing files).

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    commands,
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    tools::{ToolBox, BASH, EDIT, GREP, READ, WRITE},
    Agent,
};
use api_types::{SessionEnvelope, SessionEvent};
use serde_json::json;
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

fn project(files: &[(&str, &str)]) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-commands-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, body) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
    dir
}

fn setup(
    root: PathBuf,
    replies: Vec<Vec<ModelEvent>>,
) -> (Agent, Arc<FakeModel>, broadcast::Receiver<SessionEnvelope>) {
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies.into()),
        ..FakeModel::default()
    });
    let events = EventService::new();
    let rx = events.subscribe();
    let agent = Agent::new(model.clone(), events);
    agent.open_session("s1", ToolBox::new(root));
    (agent, model, rx)
}

async fn turn(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Vec<SessionEvent> {
    let mut out = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), rx.recv())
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

fn first_user_text(request: &ModelRequest) -> String {
    request.messages[0]
        .content
        .iter()
        .filter_map(|b| match b {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// ---- survey ----

#[test]
fn survey_detects_languages_build_files_and_key_folders() {
    let root = project(&[
        ("Cargo.toml", "[workspace]"),
        ("server/src/main.rs", "fn main() {}"),
        ("server/src/lib.rs", ""),
        ("web/package.json", "{}"),
        ("web/src/app.tsx", ""),
        ("README.md", "# hi"),
    ]);
    let survey = commands::survey(&ToolBox::new(root));

    assert!(survey.contains("Rust"), "{survey}");
    assert!(survey.contains("TypeScript"), "{survey}");
    assert!(survey.contains("Cargo.toml"), "{survey}");
    assert!(survey.contains("web/package.json"), "{survey}");
    assert!(survey.contains("server/"), "{survey}");
    assert!(survey.contains("web/"), "{survey}");
}

#[test]
fn survey_skips_dependency_and_build_output_folders() {
    let root = project(&[
        ("node_modules/x/index.js", ""),
        ("target/debug/build.rs", ""),
        (".git/config", ""),
        ("main.py", ""),
    ]);
    let survey = commands::survey(&ToolBox::new(root));

    assert!(survey.contains("Python"), "{survey}");
    assert!(!survey.contains("JavaScript"), "{survey}");
    assert!(!survey.contains("Rust"), "{survey}");
    assert!(!survey.contains("node_modules"), "{survey}");
}

#[test]
fn survey_of_an_empty_project_says_so() {
    let survey = commands::survey(&ToolBox::new(project(&[])));
    assert!(survey.contains("no source files"), "{survey}");
}

// ---- expansion ----

#[test]
fn only_known_commands_expand() {
    let tools = ToolBox::new(project(&[]));
    assert!(commands::expand("/init", &tools).is_some());
    assert!(commands::expand("  /init  ", &tools).is_some());
    assert!(commands::expand("/initialise", &tools).is_none());
    assert!(commands::expand("/unknown", &tools).is_none());
    assert!(commands::expand("please /init", &tools).is_none());
}

/// The prompt `text` expands to; panics when it is not a command or
/// cannot run.
fn prompt(text: &str, tools: &ToolBox) -> String {
    commands::expand(text, tools).unwrap().unwrap().prompt
}

#[test]
fn init_asks_for_a_new_file_or_an_update_of_the_existing_one() {
    let fresh = prompt("/init", &ToolBox::new(project(&[])));
    assert!(fresh.contains("Create AGENTS.md"), "{fresh}");

    let existing = prompt("/init", &ToolBox::new(project(&[("AGENTS.md", "old")])));
    assert!(existing.contains("already has an AGENTS.md"), "{existing}");
}

#[test]
fn init_may_change_files() {
    let init = commands::expand("/init", &ToolBox::new(project(&[])))
        .unwrap()
        .unwrap();
    assert!(!init.read_only);
}

#[test]
fn text_after_init_is_passed_on_as_guidance() {
    let prompt = prompt(
        "/init focus on the test commands",
        &ToolBox::new(project(&[])),
    );
    assert!(prompt.contains("focus on the test commands"), "{prompt}");
}

// ---- in a session ----

#[tokio::test]
async fn init_shows_the_command_but_sends_the_model_the_expanded_prompt() {
    let root = project(&[("go.mod", "module x"), ("main.go", "package main")]);
    let (agent, model, mut rx) = setup(root, vec![vec![ModelEvent::TextDelta("ok".into())]]);

    agent.send_message("s1", "/init").unwrap();
    let events = turn(&mut rx).await;

    assert!(matches!(
        &events[0],
        SessionEvent::UserMessage { text, .. } if text == "/init"
    ));
    let sent = first_user_text(&model.requests.lock().unwrap()[0]);
    assert!(sent.contains("AGENTS.md"), "{sent}");
    assert!(sent.contains("Go"), "{sent}");
    assert!(sent.contains("go.mod"), "{sent}");
}

#[tokio::test]
async fn the_written_agents_md_shows_as_a_changed_file() {
    let root = project(&[("main.py", "")]);
    let (agent, _, mut rx) = setup(
        root.clone(),
        vec![
            vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
                id: "t1".into(),
                name: WRITE.into(),
                input: json!({"file_path": "AGENTS.md", "content": "# Agents\n"}),
            }])],
            vec![ModelEvent::TextDelta("Wrote AGENTS.md".into())],
        ],
    );

    agent.send_message("s1", "/init").unwrap();
    let events = turn(&mut rx).await;

    assert!(events.iter().any(|e| matches!(
        e,
        SessionEvent::FileChanged { path, additions: 1, .. } if path == "AGENTS.md"
    )));
    assert_eq!(
        std::fs::read_to_string(root.join("AGENTS.md")).unwrap(),
        "# Agents\n"
    );
}

#[tokio::test]
async fn an_ordinary_message_starting_with_a_slash_is_sent_unchanged() {
    let (agent, model, mut rx) =
        setup(project(&[]), vec![vec![ModelEvent::TextDelta("ok".into())]]);

    agent
        .send_message("s1", "/usr/bin is where it lives")
        .unwrap();
    turn(&mut rx).await;

    assert_eq!(
        first_user_text(&model.requests.lock().unwrap()[0]),
        "/usr/bin is where it lives"
    );
}

// ---- /review ----

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A repository with one commit on `main` holding `lib.rs`.
fn repository() -> PathBuf {
    let root = project(&[("lib.rs", "fn add(a: i32, b: i32) -> i32 { a + b }\n")]);
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "first"]);
    root
}

const BROKEN: &str = "fn add(a: i32, b: i32) -> i32 { a - b }\n";

#[test]
fn review_covers_the_uncommitted_changes_and_asks_for_prioritised_findings() {
    let root = repository();
    std::fs::write(root.join("lib.rs"), BROKEN).unwrap();

    let review = commands::expand("/review", &ToolBox::new(&root))
        .unwrap()
        .unwrap();

    assert!(review.read_only);
    assert!(
        review.prompt.contains("uncommitted changes"),
        "{}",
        review.prompt
    );
    assert!(review
        .prompt
        .contains("+fn add(a: i32, b: i32) -> i32 { a - b }"));
    assert!(review.prompt.contains("P0"), "{}", review.prompt);
    assert!(
        review.prompt.contains("most severe first"),
        "{}",
        review.prompt
    );
    assert!(review.prompt.contains("do not change any file"));
}

#[test]
fn review_of_a_commit_covers_that_commit() {
    let root = repository();
    std::fs::write(root.join("lib.rs"), BROKEN).unwrap();
    git(&root, &["commit", "-q", "-am", "subtract instead"]);
    let sha = git(&root, &["rev-parse", "HEAD"]);
    std::fs::write(root.join("other.rs"), "uncommitted\n").unwrap();

    let review = prompt(&format!("/review {}", &sha[..8]), &ToolBox::new(&root));

    assert!(
        review.contains(&format!("commit {}", &sha[..8])),
        "{review}"
    );
    assert!(review.contains("subtract instead"), "{review}");
    assert!(review.contains("+fn add(a: i32, b: i32) -> i32 { a - b }"));
    assert!(!review.contains("uncommitted\n"), "{review}");
}

#[test]
fn review_of_a_branch_covers_its_commits_since_the_default_branch() {
    let root = repository();
    git(&root, &["switch", "-q", "-c", "feat/sub"]);
    std::fs::write(root.join("lib.rs"), BROKEN).unwrap();
    git(&root, &["commit", "-q", "-am", "subtract instead"]);
    git(&root, &["switch", "-q", "main"]);

    let review = prompt("/review feat/sub check the maths", &ToolBox::new(&root));

    assert!(
        review.contains("branch feat/sub since it left main"),
        "{review}"
    );
    assert!(review.contains("+fn add(a: i32, b: i32) -> i32 { a - b }"));
    assert!(
        review.contains("The user added: check the maths"),
        "{review}"
    );
}

#[test]
fn review_says_why_it_cannot_run() {
    let error = |text: &str, root: &PathBuf| {
        commands::expand(text, &ToolBox::new(root))
            .unwrap()
            .unwrap_err()
    };
    let plain = project(&[("a.txt", "")]);
    assert!(error("/review", &plain).contains("git repository"));

    let clean = repository();
    assert!(error("/review", &clean).contains("no uncommitted changes"));
    assert!(error("/review nope", &clean).contains("not a commit or a branch"));
    assert!(error("/review --output=x", &clean).contains("not a commit or a branch"));
    assert!(commands::expand("/reviewer", &ToolBox::new(&clean)).is_none());
}

#[tokio::test]
async fn review_turn_offers_only_read_only_tools_and_changes_no_file() {
    let root = repository();
    std::fs::write(root.join("lib.rs"), BROKEN).unwrap();
    let (agent, model, mut rx) = setup(
        root.clone(),
        vec![
            vec![ModelEvent::Message(vec![
                ContentBlock::ToolUse {
                    id: "t1".into(),
                    name: READ.into(),
                    input: json!({"file_path": "lib.rs"}),
                },
                ContentBlock::ToolUse {
                    id: "t2".into(),
                    name: WRITE.into(),
                    input: json!({"file_path": "lib.rs", "content": "fixed\n"}),
                },
                ContentBlock::ToolUse {
                    id: "t3".into(),
                    name: EDIT.into(),
                    input: json!({"file_path": "lib.rs", "old_string": "a - b", "new_string": "a + b"}),
                },
                ContentBlock::ToolUse {
                    id: "t4".into(),
                    name: BASH.into(),
                    input: json!({"command": "rm lib.rs"}),
                },
            ])],
            vec![ModelEvent::TextDelta(
                "- **[P1] lib.rs:1** add subtracts. Use a + b.".into(),
            )],
        ],
    );

    agent.send_message("s1", "/review").unwrap();
    let events = turn(&mut rx).await;

    assert!(matches!(
        &events[0],
        SessionEvent::UserMessage { text, .. } if text == "/review"
    ));
    let requests = model.requests.lock().unwrap();
    let offered: Vec<_> = requests[0].tools.iter().map(|t| t.name).collect();
    assert_eq!(offered, vec![READ, "glob", GREP]);
    assert!(!first_user_text(&requests[0]).starts_with("/review"));
    let refused: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::ToolResult {
                call_id,
                is_error: true,
                output,
                ..
            } if output.contains("read-only") => Some(call_id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(refused, vec!["t2", "t3", "t4"]);
    assert!(events.iter().any(|e| matches!(
        e,
        SessionEvent::ToolResult { call_id, is_error: false, .. } if call_id == "t1"
    )));
    assert!(!events
        .iter()
        .any(|e| matches!(e, SessionEvent::FileChanged { .. })));
    assert_eq!(
        std::fs::read_to_string(root.join("lib.rs")).unwrap(),
        BROKEN
    );
    assert_eq!(
        git(&root, &["status", "--short"]),
        "M lib.rs",
        "the review changed no file"
    );
}

#[tokio::test]
async fn the_turn_after_a_review_may_change_files_again() {
    let root = repository();
    std::fs::write(root.join("lib.rs"), BROKEN).unwrap();
    let (agent, model, mut rx) = setup(
        root,
        vec![
            vec![ModelEvent::TextDelta("findings".into())],
            vec![ModelEvent::TextDelta("ok".into())],
        ],
    );

    agent.send_message("s1", "/review").unwrap();
    turn(&mut rx).await;
    agent.send_message("s1", "fix it").unwrap();
    turn(&mut rx).await;

    let requests = model.requests.lock().unwrap();
    assert!(requests[1].tools.iter().any(|t| t.name == WRITE));
}

#[test]
fn a_review_that_cannot_run_starts_no_turn() {
    let (agent, model, _rx) = setup(project(&[]), vec![]);
    let err = agent.send_message("s1", "/review").unwrap_err();
    assert!(err.to_string().contains("git repository"), "{err}");
    assert!(model.requests.lock().unwrap().is_empty());
    assert!(!agent.is_running("s1"));
}
