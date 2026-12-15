//! Skills (PRD §6.1 Skills): the agent lists each skill's name and
//! description, loads a skill's instructions with `skill_load` when a task
//! matches it, and the session log names the loaded skill.

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    skills::{self, SkillFolders},
    tools::ToolBox,
    Agent,
};
use api_types::{
    ApprovalDecision, ApprovalKind, ApprovalMode, SessionEnvelope, SessionEvent, SkillSource,
};
use serde_json::json;
use services::{log::LogRecord, EventService};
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

fn folder(files: &[(&str, &str)]) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-skills-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, body) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
    dir
}

fn skill_md(name: &str, description: &str, body: &str) -> String {
    format!("---\nname: {name}\ndescription: {description}\n---\n\n{body}\n")
}

fn text(chunk: &str) -> ModelEvent {
    ModelEvent::TextDelta(chunk.into())
}

fn tool_use(id: &str, name: &str, input: serde_json::Value) -> ModelEvent {
    ModelEvent::Message(vec![ContentBlock::ToolUse {
        id: id.into(),
        name: name.into(),
        input,
    }])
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

// ---- discovery ----

#[test]
fn a_project_skill_wins_over_a_user_skill_and_a_user_skill_over_a_built_in_one() {
    let project = folder(&[(
        ".agents/skills/release/SKILL.md",
        &skill_md("release", "Project release steps", "Tag it."),
    )]);
    let user = folder(&[
        (
            "release/SKILL.md",
            &skill_md("release", "User release steps", "Push it."),
        ),
        (
            "weekly-report/SKILL.md",
            &skill_md("weekly-report", "User weekly report", "Write it."),
        ),
    ]);
    let builtin = folder(&[
        (
            "weekly-report/SKILL.md",
            &skill_md("weekly-report", "Built-in weekly report", "Draft it."),
        ),
        (
            "slides/SKILL.md",
            &skill_md("slides", "Make a slide deck", "Build it."),
        ),
    ]);
    let folders = SkillFolders {
        user: Some(user.clone()),
        builtin: Some(builtin.clone()),
        ..Default::default()
    };
    let found: Vec<(String, SkillSource, String)> = folders
        .available(Some(&project))
        .into_iter()
        .map(|s| (s.name, s.source, s.description))
        .collect();
    assert_eq!(
        found,
        vec![
            (
                "release".into(),
                SkillSource::Project,
                "Project release steps".into()
            ),
            (
                "slides".into(),
                SkillSource::BuiltIn,
                "Make a slide deck".into()
            ),
            (
                "weekly-report".into(),
                SkillSource::User,
                "User weekly report".into()
            ),
        ]
    );
    // Every installed skill is still listed, hidden ones included.
    assert_eq!(folders.installed(Some(&project)).len(), 5);
    // A chat has no project, so only the user's and built-in skills.
    let chat: Vec<SkillSource> = folders.available(None).iter().map(|s| s.source).collect();
    assert_eq!(
        chat,
        vec![SkillSource::User, SkillSource::BuiltIn, SkillSource::User]
    );
}

#[test]
fn a_malformed_skill_is_skipped() {
    let user = folder(&[
        ("no-frontmatter/SKILL.md", "Just text."),
        (
            "no-description/SKILL.md",
            "---\nname: no-description\n---\nBody",
        ),
        ("Bad_Name/SKILL.md", &skill_md("Bad_Name", "Bad name", "x")),
        (
            "other-folder/SKILL.md",
            &skill_md("mismatch", "Mismatch", "x"),
        ),
        ("unclosed/SKILL.md", "---\nname: unclosed\ndescription: x\n"),
        ("good/SKILL.md", &skill_md("good", "A good skill", "x")),
        ("loose-file.md", "not a skill"),
    ]);
    let folders = SkillFolders {
        user: Some(user),
        ..Default::default()
    };
    let names: Vec<String> = folders
        .available(None)
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(names, vec!["good".to_string()]);
}

#[test]
fn a_turned_off_skill_is_not_available() {
    let user = folder(&[("notes/SKILL.md", &skill_md("notes", "Take notes", "x"))]);
    let folders = SkillFolders {
        user: Some(user.clone()),
        ..Default::default()
    };
    folders.disabled.write().unwrap().insert(user.join("notes"));
    assert!(folders.available(None).is_empty());
    let installed = folders.installed(None);
    assert_eq!(installed.len(), 1);
    assert!(!installed[0].enabled);
}

#[test]
fn frontmatter_takes_quoted_and_folded_values() {
    assert_eq!(
        skills::parse("---\nname: a\ndescription: \"Use when \\\"x\\\" happens: y\"\n---\n")
            .unwrap(),
        ("a".into(), "Use when \"x\" happens: y".into())
    );
    assert_eq!(
        skills::parse("---\nname: 'b'\ndescription: >\n  Two\n  lines\nlicense: MIT\n---\n")
            .unwrap(),
        ("b".into(), "Two lines".into())
    );
    assert!(skills::parse("---\nname: c\ndescription:\n---\n").is_err());
}

// ---- the agent ----

fn setup(
    root: PathBuf,
    folders: SkillFolders,
    replies: Vec<Vec<ModelEvent>>,
) -> (
    Agent,
    Arc<FakeModel>,
    broadcast::Receiver<SessionEnvelope>,
    PathBuf,
) {
    let model = Arc::new(FakeModel {
        replies: Mutex::new(replies.into()),
        ..FakeModel::default()
    });
    let logs = folder(&[]);
    let log = services::log::SessionLog::open(&logs).unwrap();
    let events = EventService::with_log(Arc::new(log));
    let rx = events.subscribe();
    let agent = Agent::new(model.clone(), events).with_skills(folders);
    agent.open_session("s1", ToolBox::new(root));
    (agent, model, rx, logs)
}

#[tokio::test]
async fn a_matching_skill_is_loaded_and_its_instructions_reach_the_model() {
    let project = folder(&[(
        ".agents/skills/weekly-report/SKILL.md",
        &skill_md(
            "weekly-report",
            "Write the weekly status report",
            "Start every report with the word BANANA.",
        ),
    )]);
    let (agent, model, mut rx, logs) = setup(
        project.clone(),
        SkillFolders::default(),
        vec![
            vec![tool_use(
                "c1",
                "skill_load",
                json!({ "name": "weekly-report" }),
            )],
            vec![text("BANANA. This week...")],
        ],
    );
    agent.send_message("s1", "write my weekly report").unwrap();
    let events = turn(&mut rx).await;

    let requests = model.requests.lock().unwrap();
    // Only the name and description are in the prompt before the load.
    let system = requests[0].system.clone().unwrap();
    assert!(system.contains("weekly-report: Write the weekly status report"));
    assert!(!system.contains("BANANA"), "{system}");
    assert!(requests[0].tools.iter().any(|t| t.name == "skill_load"));
    // The instructions and the folder come back as the tool result.
    let loaded = requests[1]
        .messages
        .iter()
        .flat_map(|m| m.content.iter())
        .find_map(|block| match block {
            ContentBlock::ToolResult { content, .. } => Some(content.clone()),
            _ => None,
        })
        .unwrap();
    assert!(loaded.contains("Start every report with the word BANANA."));
    assert!(!loaded.contains("description:"), "{loaded}");
    let dir = project.join(".agents/skills/weekly-report");
    assert!(loaded.contains(&dir.display().to_string()), "{loaded}");

    let loaded_event = events
        .iter()
        .find_map(|e| match e {
            SessionEvent::SkillLoaded {
                name,
                source,
                path,
                call_id,
                ..
            } => Some((name.clone(), *source, path.clone(), call_id.clone())),
            _ => None,
        })
        .expect("a skill_loaded event");
    assert_eq!(
        loaded_event,
        (
            "weekly-report".into(),
            SkillSource::Project,
            dir.display().to_string(),
            Some("c1".into())
        )
    );
    // The session log names it.
    let log = services::log::SessionLog::open(&logs).unwrap();
    assert!(log.read("s1").unwrap().iter().any(|record| matches!(
        record,
        LogRecord::Event { event: SessionEvent::SkillLoaded { name, .. }, .. } if name == "weekly-report"
    )));
}

#[tokio::test]
async fn an_unknown_skill_is_refused() {
    let user = folder(&[("notes/SKILL.md", &skill_md("notes", "Take notes", "x"))]);
    let (agent, _model, mut rx, _) = setup(
        folder(&[]),
        SkillFolders {
            user: Some(user),
            ..Default::default()
        },
        vec![
            vec![tool_use("c1", "skill_load", json!({ "name": "missing" }))],
            vec![text("ok")],
        ],
    );
    agent.send_message("s1", "go").unwrap();
    let events = turn(&mut rx).await;
    assert!(!events
        .iter()
        .any(|e| matches!(e, SessionEvent::SkillLoaded { .. })));
    assert!(events.iter().any(|e| matches!(
        e,
        SessionEvent::ToolResult { is_error: true, output, .. } if output.contains("no skill named")
    )));
}

#[tokio::test]
async fn without_skills_nothing_is_listed_or_offered() {
    let (agent, model, mut rx, _) = setup(
        folder(&[("README.md", "hi")]),
        SkillFolders::default(),
        vec![vec![text("hello")]],
    );
    agent.send_message("s1", "hi").unwrap();
    turn(&mut rx).await;
    let requests = model.requests.lock().unwrap();
    assert_eq!(requests[0].system, None);
    assert!(!requests[0].tools.iter().any(|t| t.name == "skill_load"));
}

#[tokio::test]
async fn a_skill_added_after_the_session_opened_is_listed_from_the_next_turn() {
    let user = folder(&[]);
    let (agent, model, mut rx, _) = setup(
        folder(&[]),
        SkillFolders {
            user: Some(user.clone()),
            ..Default::default()
        },
        vec![vec![text("one")], vec![text("two")]],
    );
    agent.send_message("s1", "first").unwrap();
    turn(&mut rx).await;
    std::fs::create_dir_all(user.join("notes")).unwrap();
    std::fs::write(
        user.join("notes/SKILL.md"),
        skill_md("notes", "Take meeting notes", "x"),
    )
    .unwrap();
    agent.send_message("s1", "second").unwrap();
    turn(&mut rx).await;
    let requests = model.requests.lock().unwrap();
    assert_eq!(requests[0].system, None);
    assert!(requests[1]
        .system
        .as_deref()
        .unwrap()
        .contains("notes: Take meeting notes"));
}

// ---- run by name ----

#[tokio::test]
async fn a_skill_run_by_name_sends_its_instructions_with_the_message() {
    let user = folder(&[(
        "weekly-report/SKILL.md",
        &skill_md(
            "weekly-report",
            "Write the weekly status report",
            "Start every report with the word BANANA.",
        ),
    )]);
    let (agent, model, mut rx, _) = setup(
        folder(&[]),
        SkillFolders {
            user: Some(user.clone()),
            ..Default::default()
        },
        vec![vec![text("BANANA.")], vec![text("ok")]],
    );
    agent
        .send_message_opts(
            "s1",
            "for this week",
            agent::MessageOptions {
                skill: Some("weekly-report".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let events = turn(&mut rx).await;
    assert!(events.iter().any(|e| matches!(
        e,
        SessionEvent::UserMessage { text, .. } if text == "/weekly-report for this week"
    )));
    assert!(events.iter().any(|e| matches!(
        e,
        SessionEvent::SkillLoaded { name, source: SkillSource::User, call_id: None, .. }
            if name == "weekly-report"
    )));
    {
        let requests = model.requests.lock().unwrap();
        let sent: Vec<String> = requests[0]
            .messages
            .last()
            .unwrap()
            .content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Text { text } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(sent[0].contains("Start every report with the word BANANA."));
        assert_eq!(sent.last().unwrap(), "for this week");
    }

    // With no text, the skill alone is the request.
    agent
        .send_message_opts(
            "s1",
            "  ",
            agent::MessageOptions {
                skill: Some("weekly-report".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let events = turn(&mut rx).await;
    assert!(events.iter().any(|e| matches!(
        e,
        SessionEvent::UserMessage { text, .. } if text == "/weekly-report"
    )));
}

#[tokio::test]
async fn an_unknown_or_turned_off_skill_cannot_be_run() {
    let user = folder(&[("notes/SKILL.md", &skill_md("notes", "Take notes", "x"))]);
    let folders = SkillFolders {
        user: Some(user.clone()),
        ..Default::default()
    };
    let disabled = folders.disabled.clone();
    let (agent, model, _rx, _) = setup(folder(&[]), folders, vec![]);
    let run = |name: &str| {
        agent.send_message_opts(
            "s1",
            "go",
            agent::MessageOptions {
                skill: Some(name.into()),
                ..Default::default()
            },
        )
    };
    assert!(matches!(run("missing"), Err(agent::AgentError::Command(_))));
    disabled.write().unwrap().insert(user.join("notes"));
    assert!(matches!(run("notes"), Err(agent::AgentError::Command(_))));
    assert!(model.requests.lock().unwrap().is_empty());
}

// ---- saving a skill drafted from the session's work ----

/// Events up to the approval request for a drafted skill:
/// (call id, name, diff, the folders it may be saved to).
async fn skill_approval(
    rx: &mut broadcast::Receiver<SessionEnvelope>,
) -> (String, String, String, Vec<SkillSource>) {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), rx.recv())
            .await
            .expect("timed out waiting for the approval request")
            .unwrap()
            .event;
        match event {
            SessionEvent::ApprovalRequested {
                call_id,
                kind,
                path,
                diff,
                skill_folders,
                ..
            } => {
                assert_eq!(kind, ApprovalKind::Skill);
                return (call_id, path.unwrap(), diff.unwrap(), skill_folders);
            }
            SessionEvent::TurnEnded { .. } => panic!("the turn ended without asking"),
            _ => {}
        }
    }
}

fn save_call(name: &str, files: serde_json::Value) -> Vec<ModelEvent> {
    vec![tool_use(
        "c1",
        "skill_save",
        json!({ "name": name, "files": files }),
    )]
}

fn tool_result(events: &[SessionEvent]) -> (String, bool) {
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
async fn a_drafted_skill_waits_for_approval_even_in_full_auto_and_saves_where_chosen() {
    let project = folder(&[("README.md", "hi")]);
    let user = folder(&[]);
    let release = skill_md(
        "release-notes",
        "Write release notes",
        "List the merged changes.",
    );
    let (agent, model, mut rx, _) = setup(
        project.clone(),
        SkillFolders {
            user: Some(user.clone()),
            ..Default::default()
        },
        vec![
            save_call(
                "release-notes",
                json!({ "scripts/collect.sh": "git log --oneline\n", "SKILL.md": release }),
            ),
            vec![text("Saved.")],
            vec![text("hi")],
        ],
    );
    agent.set_approval_mode("s1", ApprovalMode::FullAuto);
    agent.send_message("s1", "turn this into a skill").unwrap();

    let (call_id, name, diff, folders) = skill_approval(&mut rx).await;
    assert_eq!(name, "release-notes");
    assert_eq!(folders, vec![SkillSource::User, SkillSource::Project]);
    assert!(diff.contains("+List the merged changes."), "{diff}");
    assert!(diff.contains("+git log --oneline"), "{diff}");
    // SKILL.md comes first in the diff.
    assert!(diff.find("SKILL.md").unwrap() < diff.find("collect.sh").unwrap());
    // Nothing is written before the user approves.
    let saved = project.join(".agents/skills/release-notes");
    assert!(!saved.exists());
    assert!(!user.join("release-notes").exists());

    assert!(agent.answer_approval_to(
        "s1",
        &call_id,
        ApprovalDecision::Approve,
        Some(SkillSource::Project)
    ));
    let events = turn(&mut rx).await;
    let (output, is_error) = tool_result(&events);
    assert!(!is_error, "{output}");
    assert_eq!(
        std::fs::read_to_string(saved.join("SKILL.md")).unwrap(),
        release
    );
    assert_eq!(
        std::fs::read_to_string(saved.join("scripts/collect.sh")).unwrap(),
        "git log --oneline\n"
    );
    assert!(!user.join("release-notes").exists());

    // A new session lists it, so the agent can load it when it applies.
    agent.open_session("s2", ToolBox::new(project.clone()));
    agent.send_message("s2", "hi").unwrap();
    turn(&mut rx).await;
    let requests = model.requests.lock().unwrap();
    let system = requests.last().unwrap().system.clone().unwrap();
    assert!(
        system.contains("release-notes: Write release notes"),
        "{system}"
    );
}

#[tokio::test]
async fn an_approved_skill_goes_to_the_users_skills_unless_another_folder_is_chosen() {
    let user = folder(&[]);
    let (agent, _model, mut rx, _) = setup(
        folder(&[]),
        SkillFolders {
            user: Some(user.clone()),
            ..Default::default()
        },
        vec![
            save_call(
                "notes",
                json!({ "SKILL.md": skill_md("notes", "Take notes", "Write it down.") }),
            ),
            vec![text("ok")],
        ],
    );
    agent.send_message("s1", "save that as a skill").unwrap();
    let (call_id, ..) = skill_approval(&mut rx).await;
    agent.answer_approval("s1", &call_id, ApprovalDecision::Approve);
    let events = turn(&mut rx).await;
    assert!(!tool_result(&events).1);
    assert!(user.join("notes/SKILL.md").is_file());
}

#[tokio::test]
async fn a_denied_skill_is_not_saved() {
    let user = folder(&[]);
    let (agent, _model, mut rx, _) = setup(
        folder(&[]),
        SkillFolders {
            user: Some(user.clone()),
            ..Default::default()
        },
        vec![
            save_call(
                "notes",
                json!({ "SKILL.md": skill_md("notes", "Take notes", "Write it down.") }),
            ),
            vec![text("ok")],
        ],
    );
    agent.set_approval_mode("s1", ApprovalMode::FullAuto);
    agent.send_message("s1", "save that as a skill").unwrap();
    let (call_id, ..) = skill_approval(&mut rx).await;
    agent.answer_approval("s1", &call_id, ApprovalDecision::Deny);
    let events = turn(&mut rx).await;
    let (output, is_error) = tool_result(&events);
    assert!(is_error);
    assert!(output.contains("not saved"), "{output}");
    assert!(!user.join("notes").exists());
}

#[tokio::test]
async fn an_invalid_draft_is_refused_without_asking() {
    let user = folder(&[]);
    for (name, files, error) in [
        (
            "Weekly Report",
            json!({ "SKILL.md": skill_md("Weekly Report", "x", "y") }),
            "invalid skill name",
        ),
        (
            "weekly-report",
            json!({ "SKILL.md": skill_md("other", "x", "y") }),
            "names the skill",
        ),
        (
            "weekly-report",
            json!({ "SKILL.md": "no frontmatter" }),
            "invalid SKILL.md",
        ),
        (
            "weekly-report",
            json!({ "notes.md": "x" }),
            "must include SKILL.md",
        ),
        (
            "weekly-report",
            json!({ "SKILL.md": skill_md("weekly-report", "x", "y"), "../evil.sh": "x" }),
            "not a relative path",
        ),
    ] {
        let (agent, _model, mut rx, _) = setup(
            folder(&[]),
            SkillFolders {
                user: Some(user.clone()),
                ..Default::default()
            },
            vec![save_call(name, files), vec![text("ok")]],
        );
        agent.send_message("s1", "save it").unwrap();
        let events = turn(&mut rx).await;
        assert!(!events
            .iter()
            .any(|e| matches!(e, SessionEvent::ApprovalRequested { .. })));
        let (output, is_error) = tool_result(&events);
        assert!(is_error);
        assert!(output.contains(error), "{output}");
    }
    assert_eq!(std::fs::read_dir(&user).unwrap().count(), 0);
}

#[tokio::test]
async fn an_existing_skill_is_not_overwritten_unless_the_draft_replaces_it() {
    let user = folder(&[("notes/SKILL.md", &skill_md("notes", "Old", "Old body."))]);
    let folders = SkillFolders {
        user: Some(user.clone()),
        ..Default::default()
    };
    let new = skill_md("notes", "New", "New body.");
    let (agent, _model, mut rx, _) = setup(
        folder(&[]),
        folders,
        vec![
            save_call("notes", json!({ "SKILL.md": new })),
            vec![text("ok")],
            vec![tool_use(
                "c2",
                "skill_save",
                json!({ "name": "notes", "files": { "SKILL.md": new }, "replace": true }),
            )],
            vec![text("ok")],
        ],
    );
    agent.send_message("s1", "save it").unwrap();
    let events = turn(&mut rx).await;
    let (output, is_error) = tool_result(&events);
    assert!(is_error);
    assert!(output.contains("already exists"), "{output}");
    assert!(std::fs::read_to_string(user.join("notes/SKILL.md"))
        .unwrap()
        .contains("Old body."));

    agent.send_message("s1", "replace my notes skill").unwrap();
    let (call_id, _, diff, _) = skill_approval(&mut rx).await;
    assert!(
        diff.contains("-Old body.") && diff.contains("+New body."),
        "{diff}"
    );
    agent.answer_approval("s1", &call_id, ApprovalDecision::Approve);
    turn(&mut rx).await;
    assert_eq!(
        std::fs::read_to_string(user.join("notes/SKILL.md")).unwrap(),
        new
    );
}

#[tokio::test]
async fn a_read_only_turn_cannot_save_a_skill() {
    let tools = ToolBox::new(folder(&[])).read_only();
    let names: Vec<_> = tools.specs().iter().map(|s| s.name).collect();
    assert!(!names.contains(&skills::SAVE), "{names:?}");
    assert!(!tools.allows(skills::SAVE));
}

// ---- proposing an improvement to a skill, kept as versions ----

/// The approval request for a skill: (call id, diff, folders, update).
async fn skill_request(
    rx: &mut broadcast::Receiver<SessionEnvelope>,
) -> (String, String, Vec<SkillSource>, bool) {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), rx.recv())
            .await
            .expect("timed out waiting for the approval request")
            .unwrap()
            .event;
        match event {
            SessionEvent::ApprovalRequested {
                call_id,
                diff,
                skill_folders,
                skill_update,
                ..
            } => return (call_id, diff.unwrap(), skill_folders, skill_update),
            SessionEvent::TurnEnded { .. } => panic!("the turn ended without asking"),
            _ => {}
        }
    }
}

fn update_call(id: &str, name: &str, body: &str) -> Vec<ModelEvent> {
    vec![tool_use(
        id,
        "skill_save",
        json!({ "name": name, "files": { "SKILL.md": skill_md(name, "Notes", body) }, "replace": true }),
    )]
}

#[tokio::test]
async fn an_approved_update_saves_a_new_version_and_a_declined_one_changes_nothing() {
    let user = folder(&[]);
    let (agent, _model, mut rx, _) = setup(
        folder(&[]),
        SkillFolders {
            user: Some(user.clone()),
            ..Default::default()
        },
        vec![
            save_call(
                "notes",
                json!({ "SKILL.md": skill_md("notes", "Notes", "Use bullets.") }),
            ),
            vec![text("ok")],
            update_call("c2", "notes", "Use a table."),
            vec![text("ok")],
            update_call("c3", "notes", "Use prose."),
            vec![text("ok")],
        ],
    );
    let dir = user.join("notes");
    agent.send_message("s1", "save it as a skill").unwrap();
    let (call_id, _, _, update) = skill_request(&mut rx).await;
    assert!(!update);
    agent.answer_approval("s1", &call_id, ApprovalDecision::Approve);
    turn(&mut rx).await;
    assert_eq!(agent::skill_versions::list(&dir).len(), 1);

    agent
        .send_message("s1", "the output should be a table")
        .unwrap();
    let (call_id, diff, folders, update) = skill_request(&mut rx).await;
    assert!(update);
    assert_eq!(folders, vec![SkillSource::User]);
    assert!(
        diff.contains("-Use bullets.") && diff.contains("+Use a table."),
        "{diff}"
    );
    agent.answer_approval("s1", &call_id, ApprovalDecision::Approve);
    let events = turn(&mut rx).await;
    assert!(!tool_result(&events).1);
    let versions = agent::skill_versions::list(&dir);
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[1].session_id.as_deref(), Some("s1"));
    let latest = agent::skill_versions::files(&dir, &versions[1].id).unwrap();
    assert!(latest[0].1.contains("Use a table."));
    assert!(std::fs::read_to_string(dir.join("SKILL.md"))
        .unwrap()
        .contains("Use a table."));

    // Declined: the skill and its versions stay as they were.
    agent.send_message("s1", "now use prose").unwrap();
    let (call_id, ..) = skill_request(&mut rx).await;
    agent.answer_approval("s1", &call_id, ApprovalDecision::Deny);
    let events = turn(&mut rx).await;
    assert!(tool_result(&events).1);
    assert_eq!(agent::skill_versions::list(&dir), versions);
    assert!(std::fs::read_to_string(dir.join("SKILL.md"))
        .unwrap()
        .contains("Use a table."));
}

#[tokio::test]
async fn updating_a_hand_written_project_skill_keeps_its_original_as_a_version() {
    let project = folder(&[(
        ".agents/skills/notes/SKILL.md",
        &skill_md("notes", "Notes", "Use bullets."),
    )]);
    let user = folder(&[]);
    let (agent, _model, mut rx, _) = setup(
        project.clone(),
        SkillFolders {
            user: Some(user.clone()),
            ..Default::default()
        },
        vec![update_call("c1", "notes", "Use a table."), vec![text("ok")]],
    );
    agent
        .send_message("s1", "the output should be a table")
        .unwrap();
    let (call_id, _, folders, update) = skill_request(&mut rx).await;
    assert!(update);
    // The update goes back to the project, though the user has a folder too.
    assert_eq!(folders, vec![SkillSource::Project]);
    agent.answer_approval_to(
        "s1",
        &call_id,
        ApprovalDecision::Approve,
        Some(SkillSource::User),
    );
    turn(&mut rx).await;

    let dir = project.join(".agents/skills/notes");
    assert!(!user.join("notes").exists());
    let versions = agent::skill_versions::list(&dir);
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].session_id, None);
    let original = agent::skill_versions::files(&dir, &versions[0].id).unwrap();
    assert!(original[0].1.contains("Use bullets."));
    // The versions sit apart from the skills, so no skill is found there.
    assert!(project
        .join(".agents/skills/.ingenious-versions/notes")
        .is_dir());
    let names: Vec<_> = SkillFolders::default()
        .available(Some(&project))
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(names, vec!["notes"]);
}

#[test]
fn restoring_a_version_saves_it_as_a_new_one_and_keeps_the_history() {
    use agent::skill_versions;
    let root = folder(&[(
        "notes/SKILL.md",
        &skill_md("notes", "Notes", "Use bullets."),
    )]);
    let dir = root.join("notes");
    let save = |body: &str, now: i64| {
        skill_versions::record_original(&dir, now).unwrap();
        let files = vec![("SKILL.md".to_string(), skill_md("notes", "Notes", body))];
        let version = skill_versions::record(&dir, &dir, &files, now, Some("s1"), None).unwrap();
        std::fs::write(dir.join("SKILL.md"), &files[0].1).unwrap();
        version
    };
    save("Use a table.", 1_000);
    save("Use a list.", 2_000);
    let before = skill_versions::list(&dir);
    assert_eq!(before.len(), 3);
    assert_eq!(before[1].session_id.as_deref(), Some("s1"));

    let diff = skill_versions::diff(&dir, Some(&before[1].id), &before[2].id).unwrap();
    assert!(diff.contains("a/notes/SKILL.md"), "{diff}");
    assert!(diff.contains("-Use a table.") && diff.contains("+Use a list."));

    let restored = skill_versions::restore(&dir, &before[0].id, 3_000).unwrap();
    assert_eq!(
        restored.restored_from.as_deref(),
        Some(before[0].id.as_str())
    );
    let after = skill_versions::list(&dir);
    assert_eq!(after.len(), 4);
    assert_eq!(&after[..3], &before[..]);
    assert_eq!(after[3], restored);
    let current = std::fs::read_to_string(dir.join("SKILL.md")).unwrap();
    assert!(current.contains("Use bullets."));
    assert_eq!(
        skill_versions::diff(&dir, Some(&before[0].id), &restored.id).unwrap(),
        ""
    );
}

#[test]
fn restoring_keeps_hand_edits_made_since_the_last_version() {
    use agent::skill_versions;
    let root = folder(&[(
        "notes/SKILL.md",
        &skill_md("notes", "Notes", "Use bullets."),
    )]);
    let dir = root.join("notes");
    skill_versions::record_original(&dir, 1_000).unwrap();
    std::fs::write(dir.join("SKILL.md"), skill_md("notes", "Notes", "By hand.")).unwrap();
    let first = skill_versions::list(&dir)[0].id.clone();
    skill_versions::restore(&dir, &first, 2_000).unwrap();
    let versions = skill_versions::list(&dir);
    assert_eq!(versions.len(), 3);
    let kept = skill_versions::files(&dir, &versions[1].id).unwrap();
    assert!(kept[0].1.contains("By hand."));
    assert!(skill_versions::restore(&dir, "../escape", 3_000).is_err());
}
