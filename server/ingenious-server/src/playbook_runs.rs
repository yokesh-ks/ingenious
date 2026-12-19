//! Running playbooks (PRD 2.0 §19, #611). A run opens one project session
//! and sends each step's prompt in order, waiting for the agent's turn to
//! end before the next. A risky step waits for the user's approval (or a
//! skip). A run that was stopped, failed, or left running when the server
//! stopped can be resumed from its current step.
//!
//! - `GET /api/playbooks` lists the gallery: bundled playbooks and those of
//!   installed packages that are switched on (#612)
//! - `GET /api/playbooks/runs`, `GET /api/playbooks/runs/{id}`
//! - `POST /api/playbooks/runs` with a playbook's `name` (and `package_id`
//!   for a package's), or a playbook file's `text`, and a `project_id`
//! - `POST /api/playbooks/runs/{id}/approve` runs the waiting risky step
//! - `POST /api/playbooks/runs/{id}/skip` skips it
//! - `POST /api/playbooks/runs/{id}/stop` pauses the run
//! - `POST /api/playbooks/runs/{id}/resume` runs the current step again

use std::sync::Arc;

use std::path::Path;

use api_types::{
    CreateSessionRequest, GalleryPlaybook, Playbook, PlaybookRun, PlaybookRunStep, SessionEvent,
    StartPlaybookRun,
};
use axum::{
    extract::{Path as UrlPath, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use db::playbook_runs::{RunRow, RunState};
use tokio::sync::broadcast::error::RecvError;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/playbooks", get(gallery))
        .route("/playbooks/runs", get(list).post(start))
        .route("/playbooks/runs/{id}", get(one))
        .route("/playbooks/runs/{id}/approve", post(approve))
        .route("/playbooks/runs/{id}/skip", post(skip))
        .route("/playbooks/runs/{id}/stop", post(stop))
        .route("/playbooks/runs/{id}/resume", post(resume))
}

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn bad_request(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text.into())
}

fn conflict(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::CONFLICT, text.into())
}

/// The run's playbook; a stored run's source was valid when it started.
fn playbook_of(row: &RunRow) -> Option<Playbook> {
    agent::playbooks::parse(&row.source).ok()
}

/// True when a run can be resumed: it was stopped or failed, or it says it
/// is running but its session's agent is not.
fn resumable(state: &AppState, row: &RunRow) -> bool {
    match row.status.as_str() {
        "paused" | "failed" => true,
        "running" => !row
            .session_id
            .as_deref()
            .is_some_and(|s| state.agent.is_running(s)),
        _ => false,
    }
}

fn run_of(state: &AppState, row: RunRow) -> PlaybookRun {
    let states = row.step_states();
    let steps = playbook_of(&row)
        .map(|p| p.steps)
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(i, step)| PlaybookRunStep {
            title: step.title,
            risky: step.risky,
            status: states.get(i).cloned().unwrap_or_else(|| "pending".into()),
        })
        .collect();
    PlaybookRun {
        resumable: resumable(state, &row),
        id: row.id,
        name: row.name,
        title: row.title,
        project_id: row.project_id,
        session_id: row.session_id,
        status: row.status,
        current_step: row.step,
        steps,
        error: row.error,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

async fn found(state: &AppState, id: &str) -> Result<RunRow, ApiFailure> {
    db::playbook_runs::run(&state.db, id)
        .await
        .map_err(internal)?
        .ok_or_else(|| ApiFailure::new(StatusCode::NOT_FOUND, "no such playbook run"))
}

async fn list(State(state): State<Arc<AppState>>) -> Result<Json<Vec<PlaybookRun>>, ApiFailure> {
    let rows = db::playbook_runs::runs(&state.db).await.map_err(internal)?;
    Ok(Json(rows.into_iter().map(|r| run_of(&state, r)).collect()))
}

async fn one(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<PlaybookRun>, ApiFailure> {
    Ok(Json(run_of(&state, found(&state, &id).await?)))
}

/// The playbook files of one installed package: each `.md` entry point
/// inside its folder, as `(entry, text)`.
fn package_files(dir: &Path, entrypoints: &[String]) -> Vec<(String, String)> {
    let Ok(root) = dir.canonicalize() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entrypoints {
        if !entry.ends_with(".md") {
            continue;
        }
        // Entry points are checked to be relative, and this keeps a link
        // from leading out of the package.
        let Ok(path) = root.join(entry).canonicalize() else {
            continue;
        };
        if !path.starts_with(&root) {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&path) {
            out.push((entry.clone(), text));
        }
    }
    out
}

/// Every playbook in the gallery, with its source: bundled ones first, then
/// those of installed packages that are switched on, by package. A package
/// file that is not a valid playbook is left out.
pub(crate) async fn gallery_in(
    state: &AppState,
    packages: &Path,
) -> Vec<(GalleryPlaybook, String)> {
    let mut out: Vec<(GalleryPlaybook, String)> = agent::playbooks::BUNDLED
        .iter()
        .filter_map(|(_, text)| {
            let playbook = agent::playbooks::parse(text).ok()?;
            Some((
                GalleryPlaybook {
                    playbook,
                    package_id: None,
                    package_name: None,
                },
                text.to_string(),
            ))
        })
        .collect();
    let loaded = match services::packages::loadable(&state.db, packages).await {
        Ok(loaded) => loaded,
        Err(e) => {
            tracing::warn!("cannot read the installed packages' playbooks: {e}");
            return out;
        }
    };
    let manifests = packages::installed(packages).unwrap_or_default();
    for package in loaded
        .iter()
        .filter(|p| p.capabilities.iter().any(|c| c == "playbook"))
    {
        let Some(manifest) = manifests.iter().find(|m| m.id == package.id) else {
            continue;
        };
        let entries: Vec<String> = manifest.entrypoints.values().cloned().collect();
        for (entry, text) in package_files(&packages.join(&package.id), &entries) {
            match agent::playbooks::parse(&text) {
                Ok(playbook) => out.push((
                    GalleryPlaybook {
                        playbook,
                        package_id: Some(package.id.clone()),
                        package_name: Some(package.name.clone()),
                    },
                    text,
                )),
                Err(problems) => tracing::warn!(
                    package = %package.id,
                    %entry,
                    "a package playbook is not valid: {:?}",
                    problems.first()
                ),
            }
        }
    }
    out
}

async fn gallery(State(state): State<Arc<AppState>>) -> Json<Vec<GalleryPlaybook>> {
    let found = gallery_in(&state, &services::packages::installed_dir()).await;
    Json(found.into_iter().map(|(entry, _)| entry).collect())
}

/// The playbook to run, with its source: one from the gallery by name (and
/// package), or a file's text.
async fn chosen(
    state: &AppState,
    packages: &Path,
    body: &StartPlaybookRun,
) -> Result<(Playbook, String), ApiFailure> {
    let source = match (&body.name, &body.text) {
        (_, Some(text)) if !text.trim().is_empty() => text.clone(),
        (Some(name), _) => gallery_in(state, packages)
            .await
            .into_iter()
            .find(|(entry, _)| entry.playbook.name == *name && entry.package_id == body.package_id)
            .map(|(_, text)| text)
            .ok_or_else(|| bad_request(format!("no playbook in the gallery is named {name:?}")))?,
        _ => return Err(bad_request("give a playbook's name or its text")),
    };
    let playbook = agent::playbooks::parse(&source).map_err(|problems| {
        let first = problems
            .first()
            .map(|p| format!("line {}: {}", p.line, p.message))
            .unwrap_or_default();
        bad_request(format!("the playbook is not valid: {first}"))
    })?;
    Ok((playbook, source))
}

async fn start(
    State(state): State<Arc<AppState>>,
    Json(body): Json<StartPlaybookRun>,
) -> Result<(StatusCode, Json<PlaybookRun>), ApiFailure> {
    let (playbook, source) = chosen(&state, &services::packages::installed_dir(), &body).await?;
    let project = services::projects::get_project(&state.db, &body.project_id).await?;
    let id = db::new_id(&state.db).await.map_err(internal)?;
    let now = services::projects::now_ms();
    db::playbook_runs::add_run(
        &state.db,
        &id,
        &playbook.name,
        &playbook.title,
        &source,
        &project.id,
        playbook.steps.len(),
        "running",
        now,
    )
    .await
    .map_err(internal)?;
    let Json(session) = crate::projects::create_session(
        State(state.clone()),
        UrlPath(project.id.clone()),
        Some(Json(CreateSessionRequest::default())),
    )
    .await?;
    let title = format!("Playbook: {}", playbook.title);
    let _ =
        services::projects::update_session(&state.db, &session.id, Some(&title), None, None).await;
    db::playbook_runs::set_run_session(&state.db, &id, &session.id, now)
        .await
        .map_err(internal)?;
    tokio::spawn(advance(state.clone(), id.clone()));
    Ok((
        StatusCode::CREATED,
        Json(run_of(&state, found(&state, &id).await?)),
    ))
}

/// Moves a run from one of `from` to `status`, with `change` applied to
/// its current step and step statuses. 409 when it was not in `from`.
async fn shift(
    state: &AppState,
    row: &RunRow,
    from: &[&str],
    status: &str,
    change: impl FnOnce(&mut i64, &mut Vec<String>),
) -> Result<bool, ApiFailure> {
    let (mut step, mut steps) = (row.step, row.step_states());
    change(&mut step, &mut steps);
    let next = RunState {
        status,
        step,
        steps: &steps,
        error: None,
    };
    db::playbook_runs::move_run(
        &state.db,
        &row.id,
        from,
        &next,
        services::projects::now_ms(),
    )
    .await
    .map_err(internal)
}

fn set(steps: &mut [String], at: i64, status: &str) {
    if let Some(s) = usize::try_from(at).ok().and_then(|i| steps.get_mut(i)) {
        *s = status.into();
    }
}

async fn approve(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<PlaybookRun>, ApiFailure> {
    let row = found(&state, &id).await?;
    if !shift(&state, &row, &["waiting"], "running", |step, steps| {
        set(steps, *step, "approved")
    })
    .await?
    {
        return Err(conflict("no step is waiting for approval"));
    }
    tokio::spawn(advance(state.clone(), id.clone()));
    one(State(state), UrlPath(id)).await
}

async fn skip(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<PlaybookRun>, ApiFailure> {
    let row = found(&state, &id).await?;
    if !shift(&state, &row, &["waiting"], "running", |step, steps| {
        set(steps, *step, "skipped");
        *step += 1;
    })
    .await?
    {
        return Err(conflict("no step is waiting for approval"));
    }
    tokio::spawn(advance(state.clone(), id.clone()));
    one(State(state), UrlPath(id)).await
}

async fn stop(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<PlaybookRun>, ApiFailure> {
    let row = found(&state, &id).await?;
    if !shift(
        &state,
        &row,
        &["running", "waiting"],
        "paused",
        |step, steps| set(steps, *step, "pending"),
    )
    .await?
    {
        return Err(conflict("the run is not running"));
    }
    if let Some(session) = &row.session_id {
        state.agent.interrupt(session);
    }
    one(State(state), UrlPath(id)).await
}

async fn resume(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<PlaybookRun>, ApiFailure> {
    let row = found(&state, &id).await?;
    if !resumable(&state, &row) {
        return Err(conflict("the run cannot be resumed now"));
    }
    // A risky step asks again, since the first approval was for a try
    // that did not finish.
    if !shift(
        &state,
        &row,
        &[row.status.as_str()],
        "running",
        |step, steps| set(steps, *step, "pending"),
    )
    .await?
    {
        return Err(conflict("the run changed; try again"));
    }
    tokio::spawn(advance(state.clone(), id.clone()));
    one(State(state), UrlPath(id)).await
}

/// The prompt sent for step `at` (from 0) of `playbook`.
pub(crate) fn step_prompt(playbook: &Playbook, at: usize) -> String {
    let step = &playbook.steps[at];
    let mut text = format!(
        "Playbook \"{}\", step {} of {}: {}\n\n",
        playbook.title,
        at + 1,
        playbook.steps.len(),
        step.title
    );
    if at == 0 && !playbook.overview.is_empty() {
        text.push_str(&playbook.overview);
        text.push_str("\n\n");
    }
    text.push_str(&step.prompt);
    text
}

/// How a step's turn ended.
enum Ended {
    Done,
    Interrupted,
    Failed(String),
}

/// Runs the run's steps from its current one until it waits, stops, fails
/// or is done. Each call holds the run while its status is `running`.
pub(crate) async fn advance(state: Arc<AppState>, id: String) {
    loop {
        let Ok(Some(row)) = db::playbook_runs::run(&state.db, &id).await else {
            return;
        };
        if row.status != "running" {
            return;
        }
        let Some(playbook) = playbook_of(&row) else {
            finish(
                &state,
                &row,
                "failed",
                Some("the playbook can no longer be read"),
            )
            .await;
            return;
        };
        let at = row.step.max(0) as usize;
        if at >= playbook.steps.len() {
            finish(&state, &row, "done", None).await;
            return;
        }
        let mut steps = row.step_states();
        let approved = steps.get(at).is_some_and(|s| s == "approved");
        if playbook.steps[at].risky && !approved {
            set(&mut steps, row.step, "waiting");
            put(
                &state,
                &row,
                &["running"],
                "waiting",
                row.step,
                &steps,
                None,
            )
            .await;
            return;
        }
        let Some(session) = row.session_id.clone() else {
            finish(&state, &row, "failed", Some("the run has no session")).await;
            return;
        };
        set(&mut steps, row.step, "running");
        if !put(
            &state,
            &row,
            &["running"],
            "running",
            row.step,
            &steps,
            None,
        )
        .await
        {
            return;
        }
        let ended = run_step(&state, &session, &step_prompt(&playbook, at)).await;
        // The user may have stopped the run while the step ran.
        let Ok(Some(now)) = db::playbook_runs::run(&state.db, &id).await else {
            return;
        };
        if now.status != "running" || now.step != row.step {
            return;
        }
        match ended {
            Ended::Done => {
                set(&mut steps, row.step, "done");
                put(
                    &state,
                    &now,
                    &["running"],
                    "running",
                    row.step + 1,
                    &steps,
                    None,
                )
                .await;
            }
            Ended::Interrupted => {
                set(&mut steps, row.step, "pending");
                put(&state, &now, &["running"], "paused", row.step, &steps, None).await;
                return;
            }
            Ended::Failed(why) => {
                set(&mut steps, row.step, "failed");
                put(
                    &state,
                    &now,
                    &["running"],
                    "failed",
                    row.step,
                    &steps,
                    Some(&why),
                )
                .await;
                return;
            }
        }
    }
}

async fn put(
    state: &AppState,
    row: &RunRow,
    from: &[&str],
    status: &str,
    step: i64,
    steps: &[String],
    error: Option<&str>,
) -> bool {
    let next = RunState {
        status,
        step,
        steps,
        error,
    };
    match db::playbook_runs::move_run(
        &state.db,
        &row.id,
        from,
        &next,
        services::projects::now_ms(),
    )
    .await
    {
        Ok(moved) => moved,
        Err(e) => {
            tracing::warn!(run = %row.id, "cannot save a playbook run: {e}");
            false
        }
    }
}

async fn finish(state: &AppState, row: &RunRow, status: &str, error: Option<&str>) {
    let steps = row.step_states();
    put(state, row, &["running"], status, row.step, &steps, error).await;
}

/// Sends one step's prompt and waits for the turn to end.
async fn run_step(state: &AppState, session: &str, prompt: &str) -> Ended {
    if let Err(err) = services::projects::record_message(&state.db, session, prompt).await {
        tracing::warn!(%err, %session, "cannot record a playbook step's message");
    }
    // Subscribed before the message is sent, so the turn's end is seen.
    let mut events = state.events.subscribe();
    if let Err(e) = state.agent.send_message(session, prompt) {
        return Ended::Failed(format!("the step could not start: {e}"));
    }
    loop {
        let envelope = match events.recv().await {
            Ok(envelope) => envelope,
            Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => return Ended::Failed("the server stopped".into()),
        };
        if envelope.event.session_id() != session {
            continue;
        }
        if let SessionEvent::TurnEnded { reason, .. } = envelope.event {
            return match reason {
                api_types::TurnEndReason::Completed => Ended::Done,
                api_types::TurnEndReason::Interrupted => Ended::Interrupted,
                other => Ended::Failed(format!("the step ended early ({other:?})")),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{body::Body, http::Request};
    use serde_json::{json, Value};
    use services::EventService;
    use tower::ServiceExt;

    struct NoModel;
    impl agent::model::ModelClient for NoModel {
        fn stream(
            &self,
            _: agent::model::ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<agent::model::ModelEvent, agent::model::ModelError>>
        {
            tokio::sync::mpsc::channel(1).1
        }
    }

    async fn call(
        app: &Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
            .unwrap();
        let res = app.clone().oneshot(request).await.unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn app_with(name: &str) -> (Router, Arc<AppState>, String, std::path::PathBuf) {
        crate::test_support::chat_data_dir();
        let pool = db::connect(":memory:").await.unwrap();
        let repo = std::env::temp_dir().join(format!("ig-play-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        git::init(&repo).unwrap();
        let project = services::projects::open_project(&pool, &repo.to_string_lossy())
            .await
            .unwrap();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool,
            agent: Agent::new(Arc::new(NoModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());
        (app, state, project.id, repo)
    }

    /// Reads the run until its status is `status`.
    async fn until(app: &Router, id: &str, status: &str) -> Value {
        for _ in 0..200 {
            let (_, run) = call(app, "GET", &format!("/api/playbooks/runs/{id}"), None).await;
            if run["status"] == status {
                return run;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("run {id} never became {status}");
    }

    fn statuses(run: &Value) -> Vec<String> {
        run["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["status"].as_str().unwrap().to_string())
            .collect()
    }

    const THREE: &str = "---\nname: three\ndescription: Three steps.\n---\nWhy.\n\n## One\nDo one.\n\n## Two [risky]\nDo two.\n\n## Three\nDo three.\n";

    #[tokio::test]
    async fn steps_run_in_order_and_a_risky_step_waits_for_approval() {
        let (app, _state, project, repo) = app_with("order").await;
        let (status, run) = call(
            &app,
            "POST",
            "/api/playbooks/runs",
            Some(json!({ "project_id": project, "text": THREE })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{run}");
        let id = run["id"].as_str().unwrap().to_string();
        assert_eq!(run["title"], "three");

        let run = until(&app, &id, "waiting").await;
        assert_eq!(statuses(&run), ["done", "waiting", "pending"]);
        assert_eq!(run["current_step"], 1);
        assert_eq!(run["resumable"], false);
        assert!(run["session_id"].is_string());
        // Still waiting a moment later: nothing runs the risky step.
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let run = until(&app, &id, "waiting").await;
        assert_eq!(statuses(&run), ["done", "waiting", "pending"]);

        let (status, _) = call(
            &app,
            "POST",
            &format!("/api/playbooks/runs/{id}/approve"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let run = until(&app, &id, "done").await;
        assert_eq!(statuses(&run), ["done", "done", "done"]);
        assert_eq!(run["current_step"], 3);
        let (status, _) = call(
            &app,
            "POST",
            &format!("/api/playbooks/runs/{id}/approve"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        std::fs::remove_dir_all(repo).ok();
    }

    #[tokio::test]
    async fn a_risky_step_can_be_skipped_and_a_stopped_run_resumed() {
        let (app, state, project, repo) = app_with("resume").await;
        let (_, run) = call(
            &app,
            "POST",
            "/api/playbooks/runs",
            Some(json!({ "project_id": project, "text": THREE })),
        )
        .await;
        let id = run["id"].as_str().unwrap().to_string();
        until(&app, &id, "waiting").await;
        let (status, run) = call(
            &app,
            "POST",
            &format!("/api/playbooks/runs/{id}/stop"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            (run["status"].as_str(), run["resumable"].as_bool()),
            (Some("paused"), Some(true))
        );
        assert_eq!(statuses(&run), ["done", "pending", "pending"]);

        // Resuming asks for the risky step's approval again; skipping it
        // runs the rest.
        call(
            &app,
            "POST",
            &format!("/api/playbooks/runs/{id}/resume"),
            None,
        )
        .await;
        until(&app, &id, "waiting").await;
        call(
            &app,
            "POST",
            &format!("/api/playbooks/runs/{id}/skip"),
            None,
        )
        .await;
        let run = until(&app, &id, "done").await;
        assert_eq!(statuses(&run), ["done", "skipped", "done"]);

        // A run left running when the server stopped can be resumed.
        let row = db::playbook_runs::run(&state.db, &id)
            .await
            .unwrap()
            .unwrap();
        let steps = vec!["done".to_string(), "skipped".into(), "running".into()];
        db::playbook_runs::move_run(
            &state.db,
            &id,
            &["done"],
            &RunState {
                status: "running",
                step: 2,
                steps: &steps,
                error: None,
            },
            row.updated_at + 1,
        )
        .await
        .unwrap();
        let (_, run) = call(&app, "GET", &format!("/api/playbooks/runs/{id}"), None).await;
        assert_eq!(run["resumable"], true);
        let (status, _) = call(
            &app,
            "POST",
            &format!("/api/playbooks/runs/{id}/resume"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let run = until(&app, &id, "done").await;
        assert_eq!(statuses(&run), ["done", "skipped", "done"]);
        let (status, _) = call(
            &app,
            "POST",
            &format!("/api/playbooks/runs/{id}/resume"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        std::fs::remove_dir_all(repo).ok();
    }

    #[tokio::test]
    async fn a_bundled_playbook_starts_by_name_and_bad_input_is_refused() {
        let (app, _state, project, repo) = app_with("bundled").await;
        let (status, run) = call(
            &app,
            "POST",
            "/api/playbooks/runs",
            Some(json!({ "project_id": project, "name": "release-notes" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{run}");
        assert_eq!(run["name"], "release-notes");
        let (status, _) = call(
            &app,
            "POST",
            "/api/playbooks/runs",
            Some(json!({ "project_id": project, "name": "nope" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, body) = call(
            &app,
            "POST",
            "/api/playbooks/runs",
            Some(json!({ "project_id": project, "text": "---\nname: x\n---\n" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body.to_string().contains("not valid"), "{body}");
        let (_, runs) = call(&app, "GET", "/api/playbooks/runs", None).await;
        assert_eq!(runs.as_array().unwrap().len(), 1);
        let (status, _) = call(&app, "GET", "/api/playbooks/runs/nope", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        std::fs::remove_dir_all(repo).ok();
    }

    #[tokio::test]
    async fn the_gallery_adds_playbooks_from_installed_packages() {
        let (_app, state, project, repo) = app_with("gallery").await;
        let packages = std::env::temp_dir().join(format!("ig-play-pkgs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&packages);
        // A scaffolded playbook package is a valid playbook as it is.
        packages::init(
            &packages.join("local.morning"),
            "@me/morning_notes",
            "playbook",
            Some("local.morning"),
            "Me",
        )
        .unwrap();
        packages::init(
            &packages.join("local.broken"),
            "broken",
            "playbook",
            Some("local.broken"),
            "Me",
        )
        .unwrap();
        std::fs::write(
            packages.join("local.broken/PLAYBOOK.md"),
            "# no front matter\n",
        )
        .unwrap();

        let found = gallery_in(&state, &packages).await;
        let names: Vec<(Option<&str>, &str)> = found
            .iter()
            .map(|(g, _)| (g.package_id.as_deref(), g.playbook.name.as_str()))
            .collect();
        assert_eq!(
            names.len(),
            agent::playbooks::BUNDLED.len() + 1,
            "{names:?}"
        );
        assert_eq!(
            names.last(),
            Some(&(Some("local.morning"), "morning-notes"))
        );
        let (entry, _) = found.last().unwrap();
        assert_eq!(entry.package_name.as_deref(), Some("@me/morning_notes"));
        assert!(entry.playbook.steps.last().unwrap().risky);

        // A package's playbook runs by its name and package.
        let body = StartPlaybookRun {
            project_id: project,
            name: Some("morning-notes".into()),
            text: None,
            package_id: Some("local.morning".into()),
        };
        let (playbook, _) = chosen(&state, &packages, &body).await.unwrap();
        assert_eq!(playbook.name, "morning-notes");
        let bundled_only = StartPlaybookRun {
            package_id: None,
            ..body.clone()
        };
        assert!(chosen(&state, &packages, &bundled_only).await.is_err());

        // A package switched off adds nothing.
        services::packages::set_enabled(&state.db, &packages, "local.morning", false, 1)
            .await
            .unwrap();
        assert_eq!(
            gallery_in(&state, &packages).await.len(),
            agent::playbooks::BUNDLED.len()
        );
        std::fs::remove_dir_all(packages).ok();
        std::fs::remove_dir_all(repo).ok();
    }

    #[test]
    fn the_first_step_carries_the_overview() {
        let playbook = agent::playbooks::parse(THREE).unwrap();
        let first = step_prompt(&playbook, 0);
        assert!(first.starts_with("Playbook \"three\", step 1 of 3: One\n\nWhy.\n\nDo one."));
        assert!(!step_prompt(&playbook, 2).contains("Why."));
    }
}
