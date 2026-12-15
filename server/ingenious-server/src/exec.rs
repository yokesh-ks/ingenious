//! `ingenious-server exec` — runs one task with no browser, for scripts
//! and CI pipelines (PRD §6.1 Headless mode). It reuses the same agent
//! loop, sandbox and approval modes as the web UI (`routes.rs`), just
//! printing progress to stdout instead of streaming it to a socket.

use std::{path::PathBuf, sync::Arc, time::Duration};

use agent::tools::ToolBox;
use api_types::{ApprovalMode, SessionEvent, TurnEndReason};
use clap::Args;
use tokio::{sync::broadcast, time::Instant};
use tracing::warn;

use crate::state::AppState;

#[derive(clap::ValueEnum, Clone, Copy, Debug)]
#[value(rename_all = "kebab-case")]
pub(crate) enum ApprovalModeArg {
    Ask,
    AutoEdit,
    FullAuto,
}

impl From<ApprovalModeArg> for ApprovalMode {
    fn from(mode: ApprovalModeArg) -> Self {
        match mode {
            ApprovalModeArg::Ask => ApprovalMode::Ask,
            ApprovalModeArg::AutoEdit => ApprovalMode::AutoEdit,
            ApprovalModeArg::FullAuto => ApprovalMode::FullAuto,
        }
    }
}

#[derive(Args, Debug)]
pub struct ExecArgs {
    /// The task for the agent to run
    pub task: String,

    /// The project folder to run in (a git repository); defaults to the
    /// current directory
    #[arg(long)]
    pub project_dir: Option<PathBuf>,

    /// Path to the SQLite database file
    #[arg(long, default_value = "ingenious.db")]
    pub db_path: String,

    /// Same choice the web UI's session header offers; nobody is present
    /// to answer a prompt here, so the default runs everything in the
    /// sandbox without asking
    #[arg(long, value_enum, default_value = "full-auto")]
    pub approval_mode: ApprovalModeArg,

    /// How long an unanswered approval or question waits before the run
    /// ends instead of hanging
    #[arg(long, default_value_t = 30)]
    pub approval_timeout_secs: u64,
}

/// Opens the project and a session, then runs the task to completion.
/// Returns the process exit code.
pub async fn run(state: Arc<AppState>, args: ExecArgs) -> i32 {
    let project_dir = match args
        .project_dir
        .clone()
        .or_else(|| std::env::current_dir().ok())
    {
        Some(dir) => dir,
        None => {
            eprintln!("error: cannot determine the current directory; pass --project-dir");
            return 1;
        }
    };

    let project =
        match services::projects::open_project(&state.db, &project_dir.to_string_lossy()).await {
            Ok(project) => project,
            Err(err) => {
                eprintln!("error: --project-dir {}: {err}", project_dir.display());
                return 1;
            }
        };

    let (session, folder) =
        match services::projects::create_session(&state.db, &project.id, None).await {
            Ok(created) => created,
            Err(err) => {
                eprintln!("error: cannot create a session: {err}");
                return 1;
            }
        };

    state.agent.open_session(&session.id, ToolBox::new(folder));
    let mode: ApprovalMode = args.approval_mode.into();
    state.agent.set_approval_mode(&session.id, mode);
    if let Err(err) = services::projects::set_approval_mode(&state.db, &session.id, mode).await {
        warn!(%err, session_id = %session.id, "cannot persist the session's approval mode");
    }

    run_turn(
        &state,
        &session.id,
        &args.task,
        Duration::from_secs(args.approval_timeout_secs),
    )
    .await
}

/// Sends `task` to `session_id` and prints its progress until the turn
/// ends. An approval or question nobody answers within `timeout` stops
/// the run instead of waiting forever.
async fn run_turn(state: &AppState, session_id: &str, task: &str, timeout: Duration) -> i32 {
    // Subscribe before sending: a broadcast channel drops anything
    // published before a receiver exists.
    let mut events = state.events.subscribe();

    if let Err(err) = state.agent.send_message(session_id, task) {
        eprintln!("error: {err}");
        return 1;
    }

    const FAR_FUTURE_SECS: u64 = 365 * 24 * 60 * 60;
    let far_future = || Instant::now() + Duration::from_secs(FAR_FUTURE_SECS);
    let mut deadline = far_future();
    let mut waiting_for_an_answer = false;

    loop {
        tokio::select! {
            received = events.recv() => {
                match received {
                    Ok(envelope) => {
                        if envelope.event.session_id() != session_id {
                            continue;
                        }
                        match &envelope.event {
                            SessionEvent::ApprovalRequested { .. } | SessionEvent::QuestionAsked { .. } => {
                                waiting_for_an_answer = true;
                                deadline = Instant::now() + timeout;
                                print_progress(&envelope.event);
                            }
                            SessionEvent::ApprovalResolved { .. } | SessionEvent::QuestionAnswered { .. } => {
                                waiting_for_an_answer = false;
                                deadline = far_future();
                            }
                            SessionEvent::TurnEnded { reason, .. } => {
                                print_progress(&envelope.event);
                                return exit_code_for(reason);
                            }
                            SessionEvent::Error { message, .. } => {
                                eprintln!("error: {message}");
                                return 1;
                            }
                            other => print_progress(other),
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(skipped)) => {
                        warn!(skipped, "exec fell behind the event stream; events dropped");
                    }
                    Err(broadcast::error::RecvError::Closed) => return 1,
                }
            }
            _ = tokio::time::sleep_until(deadline), if waiting_for_an_answer => {
                eprintln!(
                    "error: nobody answered within {}s; ending the run",
                    timeout.as_secs()
                );
                state.agent.interrupt(session_id);
                waiting_for_an_answer = false;
                deadline = far_future();
            }
        }
    }
}

fn exit_code_for(reason: &TurnEndReason) -> i32 {
    match reason {
        TurnEndReason::Completed => 0,
        TurnEndReason::Interrupted | TurnEndReason::Error { .. } => 1,
    }
}

/// Prints one line of progress per event that a person watching a
/// terminal would want to see.
fn print_progress(event: &SessionEvent) {
    match event {
        SessionEvent::ToolCall { name, args, .. } => println!("> {name} {args}"),
        SessionEvent::ToolResult {
            output,
            is_error,
            exit_code,
            ..
        } => {
            let status = exit_code
                .map(|c| format!(" (exit {c})"))
                .unwrap_or_default();
            let label = if *is_error { "error" } else { "ok" };
            println!("{label}{status}: {}", output.trim());
        }
        SessionEvent::AssistantMessage { content, .. } => {
            for block in content {
                if block.get("type").and_then(|t| t.as_str()) == Some("text") {
                    if let Some(text) = block.get("text").and_then(|t| t.as_str()) {
                        println!("{text}");
                    }
                }
            }
        }
        SessionEvent::ApprovalRequested {
            kind,
            command,
            path,
            ..
        } => {
            let subject = command.as_deref().or(path.as_deref()).unwrap_or_default();
            println!("waiting for approval ({kind:?}): {subject}");
        }
        SessionEvent::QuestionAsked { .. } => println!("waiting for an answer"),
        SessionEvent::TurnEnded { reason, .. } => println!("# turn ended: {reason:?}"),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::VecDeque, sync::Mutex, time::Duration};

    use agent::{
        model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
        Agent,
    };
    use services::EventService;
    use tokio::sync::mpsc;

    use super::*;

    /// Replies with one scripted list of steps per request.
    struct ScriptedModel(Mutex<VecDeque<Vec<ModelEvent>>>);

    impl ModelClient for ScriptedModel {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            let steps = self.0.lock().unwrap().pop_front().unwrap_or_default();
            let (tx, rx) = mpsc::channel(8);
            tokio::spawn(async move {
                for step in steps {
                    let _ = tx.send(Ok(step)).await;
                }
            });
            rx
        }
    }

    async fn state_with(model: ScriptedModel) -> (Arc<AppState>, String) {
        let events = EventService::new();
        let agent = Agent::new(Arc::new(model), events.clone());
        let session_id = "exec-test".to_string();
        agent.open_session(&session_id, ToolBox::new(std::env::temp_dir()));
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent,
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        (state, session_id)
    }

    #[tokio::test]
    async fn a_completed_turn_exits_zero() {
        let model = ScriptedModel(Mutex::new(VecDeque::from([vec![ModelEvent::Message(
            vec![ContentBlock::Text {
                text: "done".into(),
            }],
        )]])));
        let (state, session_id) = state_with(model).await;

        let code = run_turn(&state, &session_id, "say done", Duration::from_secs(5)).await;

        assert_eq!(code, 0);
    }

    #[tokio::test]
    async fn an_unanswered_approval_ends_the_run_instead_of_hanging() {
        let model = ScriptedModel(Mutex::new(VecDeque::from([vec![ModelEvent::Message(
            vec![ContentBlock::ToolUse {
                id: "call-1".into(),
                name: agent::tools::BASH.into(),
                input: serde_json::json!({ "command": "true" }),
            }],
        )]])));
        let (state, session_id) = state_with(model).await;
        state
            .agent
            .set_approval_mode(&session_id, ApprovalMode::Ask);

        let code = run_turn(
            &state,
            &session_id,
            "run a command",
            Duration::from_millis(200),
        )
        .await;

        assert_eq!(code, 1, "an unanswered approval must not hang the run");
    }
}
