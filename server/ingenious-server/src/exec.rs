//! `ingenious exec`: runs one task without the web UI, for scripts and CI
//! pipelines (PRD §6.1 Headless mode). The run is an ordinary session of
//! the folder's project, started with the web UI's defaults, so it uses the
//! same model, approval mode and sandbox and stays in the project's history.
//!
//! With `--json`, progress goes to stderr and stdout holds one JSON object,
//! [`ExecReport`], whatever happened. Its shape is a contract for
//! pipelines: fields are only ever added, and `version` changes if one is
//! renamed or removed.

use std::{collections::BTreeMap, future::Future, io::Write, path::PathBuf, time::Duration};

use api_types::{ApprovalKind, ApprovalMode, CreateSessionRequest, SessionEvent, TurnEndReason};
use tokio::sync::broadcast::error::RecvError;

use crate::state::AppState;

/// The task ran to the end.
pub const EXIT_COMPLETED: i32 = 0;
/// The task failed, or could not start.
pub const EXIT_FAILED: i32 = 1;
/// The run stopped at an approval or a question nobody can answer.
pub const EXIT_NEEDS_INPUT: i32 = 3;
/// The run was stopped with Ctrl-C.
pub const EXIT_INTERRUPTED: i32 = 130;

#[derive(clap::Args, Debug)]
pub struct ExecArgs {
    /// What the agent should do
    pub task: String,

    /// The project folder to work in (a git repository); the current
    /// folder when left out
    #[arg(long = "cd", short = 'C', value_name = "DIR")]
    pub folder: Option<PathBuf>,

    /// How much the agent may do without asking; the saved default when
    /// left out. An approval nobody answers ends the run.
    #[arg(long, value_enum)]
    pub approval_mode: Option<ExecApprovalMode>,

    /// Print one JSON object describing the result and the changed files
    /// on stdout; progress goes to stderr
    #[arg(long)]
    pub json: bool,
}

#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecApprovalMode {
    /// Approve every edit and command
    Ask,
    /// Edits apply freely; commands need approval
    AutoEdit,
    /// Everything runs inside the sandbox without prompts
    FullAuto,
}

impl From<ExecApprovalMode> for ApprovalMode {
    fn from(mode: ExecApprovalMode) -> Self {
        match mode {
            ExecApprovalMode::Ask => ApprovalMode::Ask,
            ExecApprovalMode::AutoEdit => ApprovalMode::AutoEdit,
            ExecApprovalMode::FullAuto => ApprovalMode::FullAuto,
        }
    }
}

/// The version of the JSON report's shape.
pub const REPORT_VERSION: u32 = 1;

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecStatus {
    Completed,
    Failed,
    NeedsInput,
    Interrupted,
}

impl ExecStatus {
    pub fn exit_code(self) -> i32 {
        match self {
            Self::Completed => EXIT_COMPLETED,
            Self::Failed => EXIT_FAILED,
            Self::NeedsInput => EXIT_NEEDS_INPUT,
            Self::Interrupted => EXIT_INTERRUPTED,
        }
    }
}

/// A file the agent changed, with the lines added and removed since
/// before its first change.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ChangedFile {
    pub path: String,
    pub additions: u32,
    pub deletions: u32,
}

/// Why a run did not complete.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ExecError {
    pub code: String,
    pub message: String,
}

/// What a run did, as `--json` prints it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ExecReport {
    /// [`REPORT_VERSION`].
    pub version: u32,
    pub status: ExecStatus,
    /// The process's exit code, the same for every `status`.
    pub exit_code: i32,
    /// The run's session; `None` when it could not start.
    pub session_id: Option<String>,
    /// The agent's final reply.
    pub result: String,
    /// The files the agent changed, by path within the project, sorted.
    pub changed_files: Vec<ChangedFile>,
    /// Why the run did not complete; `None` when it did.
    pub error: Option<ExecError>,
}

impl ExecReport {
    fn failed(session_id: Option<String>, code: &str, message: impl Into<String>) -> Self {
        Self {
            version: REPORT_VERSION,
            status: ExecStatus::Failed,
            exit_code: ExecStatus::Failed.exit_code(),
            session_id,
            result: String::new(),
            changed_files: Vec::new(),
            error: Some(ExecError {
                code: code.to_string(),
                message: message.into(),
            }),
        }
    }
}

/// Why a run stopped at an approval that a wider approval mode would allow.
fn approval_needed(what: &str) -> String {
    format!(
        "the agent needs approval to {what}, and nobody can answer it in exec; \
         rerun with --approval-mode auto-edit or full-auto to allow it"
    )
}

/// Runs `ingenious exec` with the database at `db_path` and the built-in
/// skills in `builtin_skills_dir`, and returns the process's exit code.
/// Ctrl-C stops the task.
pub async fn main(db_path: &str, builtin_skills_dir: Option<PathBuf>, args: ExecArgs) -> i32 {
    let report = match crate::build_state(db_path, builtin_skills_dir).await {
        Ok(state) => {
            // The task's first request offers every MCP server that starts.
            state.agent.extensions().started().await;
            let stop = async {
                tokio::signal::ctrl_c().await.ok();
            };
            // With --json, stdout holds the report alone.
            let mut progress: Box<dyn Write> = if args.json {
                Box::new(std::io::stderr())
            } else {
                Box::new(std::io::stdout())
            };
            run(&state, &args, &mut progress, stop).await
        }
        Err(err) => ExecReport::failed(None, "START_FAILED", err.to_string()),
    };
    if let Some(error) = &report.error {
        eprintln!("error: {}", error.message);
    }
    if args.json {
        println!("{}", report_json(&report));
    }
    report.exit_code
}

/// The report as the single line `--json` prints.
pub fn report_json(report: &ExecReport) -> String {
    serde_json::to_string(report).expect("the report holds only strings and numbers")
}

/// Starts a session for `args.task` in its project, writes its progress to
/// `out` until the turn ends, and reports what happened. An approval or a
/// question ends the run, since nobody can answer it; `stop` finishing
/// stops the task.
pub async fn run(
    state: &AppState,
    args: &ExecArgs,
    out: &mut dyn Write,
    stop: impl Future<Output = ()>,
) -> ExecReport {
    let session_id = match start(state, args).await {
        Ok(id) => id,
        Err(message) => return ExecReport::failed(None, "START_FAILED", message),
    };
    let mut progress = Progress::new(out);
    progress.header(state, &session_id);
    // Subscribed before the message is sent, so no event is missed.
    let mut events = state.events.subscribe();
    if let Err(err) = state.agent.send_message(&session_id, &args.task) {
        return ExecReport::failed(Some(session_id), "START_FAILED", err.to_string());
    }

    let mut changed: BTreeMap<String, ChangedFile> = BTreeMap::new();
    let mut result = String::new();
    let mut needs_input = None;
    let mut stopped_by_user = false;
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    tokio::pin!(stop);

    let ending = loop {
        let envelope = tokio::select! {
            received = events.recv() => received,
            _ = &mut stop, if !stopped_by_user => {
                stopped_by_user = true;
                progress.line("stopping…");
                state.agent.interrupt(&session_id);
                continue;
            }
            _ = tick.tick() => {
                // A lagging receiver can lose the turn's end; a turn that is
                // no longer running has ended.
                if state.agent.is_running(&session_id) {
                    continue;
                }
                match events.try_recv() {
                    Ok(envelope) => Ok(envelope),
                    Err(_) => break None,
                }
            }
        };
        let event = match envelope {
            Ok(envelope) => envelope.event,
            Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => break None,
        };
        if event.session_id() != session_id {
            continue;
        }
        progress.event(&event);
        match event {
            SessionEvent::AssistantMessage { content, .. } => {
                let text = reply_text(&content);
                if !text.trim().is_empty() {
                    result = text.trim().to_string();
                }
            }
            SessionEvent::FileChanged {
                path,
                additions,
                deletions,
                ..
            } => {
                changed.insert(
                    path.clone(),
                    ChangedFile {
                        path,
                        additions,
                        deletions,
                    },
                );
            }
            SessionEvent::ChangesReverted { paths, .. } => {
                for path in paths {
                    changed.remove(&path);
                }
            }
            SessionEvent::ApprovalRequested {
                kind,
                command,
                path,
                ..
            } if needs_input.is_none() => {
                needs_input = Some(match kind {
                    ApprovalKind::Command => {
                        approval_needed(&format!("run `{}`", command.unwrap_or_default()))
                    }
                    ApprovalKind::Edit => {
                        approval_needed(&format!("edit {}", path.unwrap_or_default()))
                    }
                    // Saving a skill always asks, in every approval mode.
                    ApprovalKind::Skill => "the agent asked to save a skill, which always needs \
                                            an answer, and nobody can answer it in exec"
                        .to_string(),
                    // Each tab in the user's own browser always asks.
                    ApprovalKind::BrowserTab => "the agent asked to open a tab in your browser, \
                                                 which always needs an answer, and nobody can \
                                                 answer it in exec"
                        .to_string(),
                    // A page on an ask-first domain always asks.
                    ApprovalKind::WebFetch => format!(
                        "the agent asked to fetch {}, which your WebFetch settings ask about \
                         first, and nobody can answer it in exec",
                        command.unwrap_or_default()
                    ),
                });
                state.agent.interrupt(&session_id);
            }
            SessionEvent::QuestionAsked { .. } if needs_input.is_none() => {
                needs_input = Some(
                    "the agent asked a question, and nobody can answer it in exec; \
                     put what it needs in the task"
                        .to_string(),
                );
                state.agent.interrupt(&session_id);
            }
            SessionEvent::TurnEnded { reason, .. } => break Some(reason),
            _ => {}
        }
    };
    progress.finish();

    let mut report = ExecReport {
        version: REPORT_VERSION,
        status: ExecStatus::Completed,
        exit_code: EXIT_COMPLETED,
        session_id: Some(session_id),
        result,
        changed_files: changed.into_values().collect(),
        error: None,
    };
    let fail = |report: &mut ExecReport, status: ExecStatus, code: &str, message: String| {
        report.status = status;
        report.exit_code = status.exit_code();
        report.error = Some(ExecError {
            code: code.to_string(),
            message,
        });
    };
    match (ending, needs_input) {
        (_, Some(message)) => fail(&mut report, ExecStatus::NeedsInput, "NEEDS_INPUT", message),
        (Some(TurnEndReason::Completed), None) => {}
        (Some(TurnEndReason::Interrupted), None) => fail(
            &mut report,
            ExecStatus::Interrupted,
            "INTERRUPTED",
            "the run was stopped before it finished".into(),
        ),
        (Some(TurnEndReason::Error { code, message }), None) => {
            fail(&mut report, ExecStatus::Failed, &code, message)
        }
        (None, None) => fail(
            &mut report,
            ExecStatus::Failed,
            "UNKNOWN_ENDING",
            "the turn ended, but how it ended was lost".into(),
        ),
    }
    report
}

/// Creates the session for a run: the folder's project, opened as the web
/// UI opens it, with the saved defaults and the run's approval mode.
async fn start(state: &AppState, args: &ExecArgs) -> Result<String, String> {
    let folder = match &args.folder {
        Some(folder) => folder.clone(),
        None => std::env::current_dir().map_err(|err| format!("no current folder: {err}"))?,
    };
    let folder = std::path::absolute(&folder).unwrap_or(folder);
    let project = services::projects::open_project(&state.db, &folder.to_string_lossy())
        .await
        .map_err(|err| format!("{}: {err}", folder.display()))?;
    let body = CreateSessionRequest {
        model: None,
        approval_mode: args.approval_mode.map(Into::into),
        ..Default::default()
    };
    let (choice, approval_mode) = crate::projects::new_session_choices(state, &body)
        .await
        .map_err(|err| err.message().to_string())?;
    let (session, folder) =
        services::projects::create_session(&state.db, &project.id, Some(&choice))
            .await
            .map_err(|err| err.to_string())?;
    let session = crate::projects::start_session(
        state,
        session,
        agent::tools::ToolBox::new(folder),
        &choice,
        approval_mode,
    )
    .await
    .map_err(|err| err.message().to_string())?;
    Ok(session.id)
}

/// The text blocks of an assistant message, joined.
fn reply_text(content: &[serde_json::Value]) -> String {
    content
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect()
}

/// Writes a run's progress as it happens: the agent's text as it streams,
/// and a line for each tool it calls and each file it changes.
struct Progress<'a> {
    out: &'a mut dyn Write,
    /// False while a streamed reply has not ended its line.
    line_start: bool,
}

impl<'a> Progress<'a> {
    fn new(out: &'a mut dyn Write) -> Self {
        Self {
            out,
            line_start: true,
        }
    }

    fn line(&mut self, text: &str) {
        if !self.line_start {
            let _ = writeln!(self.out);
        }
        let _ = writeln!(self.out, "{text}");
        let _ = self.out.flush();
        self.line_start = true;
    }

    fn finish(&mut self) {
        if !self.line_start {
            let _ = writeln!(self.out);
            self.line_start = true;
        }
        let _ = self.out.flush();
    }

    /// What the run works with: its session, approval mode and sandbox.
    fn header(&mut self, state: &AppState, session_id: &str) {
        let mode = state
            .agent
            .approval_mode(session_id)
            .unwrap_or_default()
            .as_str();
        let sandbox = state.agent.sandbox_info(session_id).map_or_else(
            || "none".to_string(),
            |info| {
                format!(
                    "{}{}, writes {}{}",
                    info.name,
                    if info.active { "" } else { " (inactive)" },
                    info.writable.join(", "),
                    if info.network { ", network on" } else { "" },
                )
            },
        );
        self.line(&format!(
            "session {session_id}; approval mode {mode}; sandbox {sandbox}"
        ));
    }

    fn event(&mut self, event: &SessionEvent) {
        match event {
            SessionEvent::Output { chunk, .. } => {
                let _ = write!(self.out, "{chunk}");
                let _ = self.out.flush();
                self.line_start = chunk.ends_with('\n');
            }
            SessionEvent::ToolCall { name, args, .. } => {
                self.line(&format!("> {name} {}", summarize(args)));
            }
            SessionEvent::ToolResult {
                output, is_error, ..
            } if *is_error => {
                let first = output.lines().next().unwrap_or_default();
                self.line(&format!("  failed: {}", truncate(first, 200)));
            }
            SessionEvent::FileChanged {
                path,
                additions,
                deletions,
                ..
            } => {
                self.line(&format!("  changed {path} (+{additions} -{deletions})"));
            }
            SessionEvent::ApprovalRequested { .. } => {
                self.line("  waiting for approval: nobody can answer in exec, so the run stops");
            }
            SessionEvent::QuestionAsked { .. } => {
                self.line("  asked a question: nobody can answer in exec, so the run stops");
            }
            SessionEvent::Compacted { .. } => self.line("(the conversation was summarised)"),
            SessionEvent::TurnEnded { reason, .. } => self.line(&match reason {
                TurnEndReason::Completed => "done".to_string(),
                TurnEndReason::Interrupted => "stopped".to_string(),
                TurnEndReason::Error { message, .. } => format!("failed: {message}"),
            }),
            _ => {}
        }
    }
}

/// A one-line description of a tool call's arguments.
fn summarize(args: &serde_json::Value) -> String {
    for key in ["command", "file_path", "path", "pattern", "url", "task"] {
        if let Some(value) = args[key].as_str() {
            return truncate(value.lines().next().unwrap_or_default(), 120);
        }
    }
    truncate(&args.to_string(), 120)
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(max).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::VecDeque,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc, Mutex,
        },
    };

    use agent::{
        model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
        Agent,
    };
    use clap::Parser;
    use serde_json::json;
    use services::EventService;
    use tokio::sync::mpsc;

    use super::*;

    /// Replies with each scripted message in turn, then with "done".
    #[derive(Default)]
    struct Script(Mutex<VecDeque<ModelEvent>>);

    impl Script {
        fn new(replies: impl IntoIterator<Item = ModelEvent>) -> Arc<Self> {
            Arc::new(Self(Mutex::new(replies.into_iter().collect())))
        }
    }

    impl ModelClient for Script {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            let event = self
                .0
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| ModelEvent::TextDelta("done".into()));
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(event)).await;
            });
            rx
        }
    }

    /// Never finishes a reply.
    #[derive(Default)]
    struct Hang(Mutex<Vec<mpsc::Sender<Result<ModelEvent, ModelError>>>>);

    impl ModelClient for Hang {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            let (tx, rx) = mpsc::channel(1);
            self.0.lock().unwrap().push(tx);
            rx
        }
    }

    fn call(id: &str, name: &str, input: serde_json::Value) -> ModelEvent {
        ModelEvent::Message(vec![ContentBlock::ToolUse {
            id: id.into(),
            name: name.into(),
            input,
        }])
    }

    /// A fresh git repository folder.
    fn repo() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ig-exec-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        dir.canonicalize().unwrap()
    }

    async fn state(model: Arc<dyn ModelClient>) -> AppState {
        let events = EventService::new();
        AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(model, events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        }
    }

    fn args(task: &str, folder: &std::path::Path, mode: Option<ExecApprovalMode>) -> ExecArgs {
        ExecArgs {
            task: task.into(),
            folder: Some(folder.to_path_buf()),
            approval_mode: mode,
            json: false,
        }
    }

    /// Runs `args` to its end, failing the test if it hangs.
    async fn run_to_end(
        state: &AppState,
        args: &ExecArgs,
        stop: impl Future<Output = ()>,
    ) -> (ExecReport, String) {
        let mut out = Vec::new();
        let report =
            tokio::time::timeout(Duration::from_secs(20), run(state, args, &mut out, stop))
                .await
                .expect("the run ended");
        (report, String::from_utf8(out).unwrap())
    }

    fn never() -> impl Future<Output = ()> {
        std::future::pending()
    }

    #[tokio::test]
    async fn a_run_prints_its_progress_and_ends_with_the_agents_reply() {
        let folder = repo();
        let model = Script::new([
            call(
                "w1",
                "write",
                json!({ "file_path": "hello.txt", "content": "hi\n" }),
            ),
            ModelEvent::TextDelta("Wrote hello.txt.".into()),
        ]);
        let state = state(model).await;
        let args = args("write hello.txt", &folder, Some(ExecApprovalMode::FullAuto));

        let (report, out) = run_to_end(&state, &args, never()).await;

        assert_eq!(report.status, ExecStatus::Completed, "{out}");
        assert_eq!(report.status.exit_code(), 0);
        assert_eq!(report.result, "Wrote hello.txt.");
        assert_eq!(report.error, None);
        assert_eq!(
            report.changed_files,
            vec![ChangedFile {
                path: "hello.txt".into(),
                additions: 1,
                deletions: 0,
            }]
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("hello.txt")).unwrap(),
            "hi\n"
        );
        let session = report.session_id.unwrap();
        for expected in [
            format!("session {session}; approval mode full_auto"),
            "> write hello.txt".into(),
            "  changed hello.txt (+1 -0)".into(),
            "Wrote hello.txt.".into(),
            "done".into(),
        ] {
            assert!(out.contains(&expected), "{expected:?} missing from:\n{out}");
        }
        // The run is an ordinary session of the folder's project.
        let projects = services::projects::recent_projects(&state.db)
            .await
            .unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].path, folder.to_string_lossy());
        let sessions = services::projects::list_sessions(&state.db, &projects[0].id)
            .await
            .unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, session);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn an_approval_nobody_answers_ends_the_run() {
        let folder = repo();
        let model = Script::new([call("b1", "bash", json!({ "command": "ls" }))]);
        let state = state(model).await;
        let args = args("list the files", &folder, Some(ExecApprovalMode::Ask));

        let (report, out) = run_to_end(&state, &args, never()).await;

        assert_eq!(report.status, ExecStatus::NeedsInput, "{out}");
        assert_eq!(report.status.exit_code(), EXIT_NEEDS_INPUT);
        let error = report.error.unwrap();
        assert_eq!(error.code, "NEEDS_INPUT");
        assert!(error.message.contains("approval to run `ls`"), "{error:?}");
        assert!(out.contains("waiting for approval"), "{out}");
        assert!(!state.agent.is_running(&report.session_id.unwrap()));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn a_question_nobody_answers_ends_the_run() {
        let folder = repo();
        let model = Script::new([call(
            "q1",
            "ask_user_question",
            json!({ "questions": [{
                "id": "which",
                "question": "Which file?",
                "options": [{ "label": "a" }, { "label": "b" }]
            }] }),
        )]);
        let state = state(model).await;
        let args = args("tidy up", &folder, Some(ExecApprovalMode::FullAuto));

        let (report, out) = run_to_end(&state, &args, never()).await;

        assert_eq!(report.status, ExecStatus::NeedsInput, "{out}");
        assert!(report.error.unwrap().message.contains("asked a question"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn a_run_takes_the_saved_approval_mode_and_the_web_uis_sandbox() {
        let folder = repo();
        let state = state(Script::new([])).await;
        db::set_setting(
            &state.db,
            "session-defaults",
            &json!({ "model": null, "approval_mode": "auto_edit" }).to_string(),
        )
        .await
        .unwrap();
        let project = services::projects::open_project(&state.db, &folder.to_string_lossy())
            .await
            .unwrap();
        services::projects::set_project_network(&state.db, &project.id, true)
            .await
            .unwrap();

        let (saved, _) = run_to_end(&state, &args("hi", &folder, None), never()).await;
        let (flagged, _) = run_to_end(
            &state,
            &args("hi", &folder, Some(ExecApprovalMode::Ask)),
            never(),
        )
        .await;

        assert_eq!(saved.status, ExecStatus::Completed);
        let saved = saved.session_id.unwrap();
        assert_eq!(
            state.agent.approval_mode(&saved),
            Some(ApprovalMode::AutoEdit)
        );
        assert_eq!(
            state.agent.approval_mode(&flagged.session_id.unwrap()),
            Some(ApprovalMode::Ask)
        );
        // The same sandbox as a session the web UI opens in this project.
        let sandbox = state.agent.sandbox_info(&saved).unwrap();
        assert_eq!(
            sandbox.writable,
            vec![folder.to_string_lossy().into_owned()]
        );
        assert!(sandbox.network);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn stopping_a_run_interrupts_the_task() {
        let folder = repo();
        let state = state(Arc::new(Hang::default())).await;
        let args = args("wait", &folder, Some(ExecApprovalMode::FullAuto));

        let (report, out) = run_to_end(&state, &args, async {}).await;

        assert_eq!(report.status, ExecStatus::Interrupted, "{out}");
        assert_eq!(report.status.exit_code(), EXIT_INTERRUPTED);
        assert!(out.contains("stopping"), "{out}");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn a_run_outside_a_git_repository_fails_to_start() {
        let folder = repo();
        std::fs::remove_dir_all(folder.join(".git")).unwrap();
        let state = state(Script::new([])).await;

        let (report, _) = run_to_end(&state, &args("hi", &folder, None), never()).await;

        assert_eq!(report.status, ExecStatus::Failed);
        assert_eq!(report.status.exit_code(), EXIT_FAILED);
        assert_eq!(report.error.unwrap().code, "START_FAILED");
        assert_eq!(report.session_id, None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn the_json_report_names_the_result_and_the_changed_files() {
        let folder = repo();
        let model = Script::new([
            call(
                "w1",
                "write",
                json!({ "file_path": "src/a.txt", "content": "one\ntwo\n" }),
            ),
            call(
                "w2",
                "write",
                json!({ "file_path": "b.txt", "content": "b\n" }),
            ),
            ModelEvent::TextDelta("Wrote both.".into()),
        ]);
        let state = state(model).await;
        let args = args("write two files", &folder, Some(ExecApprovalMode::FullAuto));

        let (report, _) = run_to_end(&state, &args, never()).await;
        let parsed: serde_json::Value = serde_json::from_str(&report_json(&report)).unwrap();

        assert_eq!(
            parsed,
            json!({
                "version": 1,
                "status": "completed",
                "exit_code": 0,
                "session_id": report.session_id,
                "result": "Wrote both.",
                "changed_files": [
                    { "path": "b.txt", "additions": 1, "deletions": 0 },
                    { "path": "src/a.txt", "additions": 2, "deletions": 0 },
                ],
                "error": null,
            })
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn the_json_report_carries_a_failure_and_its_exit_code() {
        let folder = repo();
        let model = Script::new([call("b1", "bash", json!({ "command": "ls" }))]);
        let state = state(model).await;
        let args = args("list the files", &folder, Some(ExecApprovalMode::Ask));

        let (report, _) = run_to_end(&state, &args, never()).await;
        let line = report_json(&report);
        let parsed: serde_json::Value = serde_json::from_str(&line).unwrap();

        // One object on one line, so a pipeline can read it whole.
        assert!(!line.contains('\n'));
        assert_eq!(parsed["status"], "needs_input");
        assert_eq!(parsed["exit_code"], EXIT_NEEDS_INPUT);
        assert_eq!(parsed["error"]["code"], "NEEDS_INPUT");
        assert!(parsed["error"]["message"]
            .as_str()
            .unwrap()
            .contains("approval to run `ls`"));
        assert_eq!(parsed["changed_files"], json!([]));

        let failed = ExecReport::failed(None, "START_FAILED", "no such folder");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&report_json(&failed)).unwrap(),
            json!({
                "version": 1,
                "status": "failed",
                "exit_code": 1,
                "session_id": null,
                "result": "",
                "changed_files": [],
                "error": { "code": "START_FAILED", "message": "no such folder" },
            })
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn exec_takes_the_task_the_folder_and_the_approval_mode() {
        let parsed = crate::Args::try_parse_from([
            "ingenious-server",
            "exec",
            "list the files",
            "--cd",
            "/tmp/project",
            "--approval-mode",
            "full-auto",
            "--db-path",
            "/tmp/ig.db",
            "--json",
        ])
        .unwrap();
        assert_eq!(parsed.db_path, "/tmp/ig.db");
        let Some(crate::Command::Exec(exec)) = parsed.command else {
            panic!("not exec: {parsed:?}");
        };
        assert_eq!(exec.task, "list the files");
        assert_eq!(exec.folder, Some(PathBuf::from("/tmp/project")));
        assert_eq!(exec.approval_mode, Some(ExecApprovalMode::FullAuto));
        assert!(exec.json);
        // Without a subcommand it is the server, as before.
        assert!(
            crate::Args::try_parse_from(["ingenious-server", "--port", "4000"])
                .unwrap()
                .command
                .is_none()
        );
    }
}
