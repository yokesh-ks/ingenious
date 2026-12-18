//! Security Hub red teaming (PRD 2.0 §13, #551). A simulation is asked
//! for, waits for the user's approval, then runs in a session in its own
//! worktree whose commands are confined to it with no network. Only an
//! active sandbox lets it start. The threats the agent reports land in
//! the Threats section.

use std::sync::Arc;

use api_types::{
    CreateSessionRequest, RequestSecuritySimulation, SecurityScenario, SecuritySimulation,
    SessionEvent,
};
use axum::{
    extract::{Path as UrlPath, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use services::red_team::{self, Scenario};
use tokio::sync::broadcast::error::RecvError;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/security/scenarios", get(list_scenarios))
        .route(
            "/security/simulations",
            get(list_simulations).post(request_simulation),
        )
        .route("/security/simulations/{id}/approve", post(approve))
        .route("/security/simulations/{id}/reject", post(reject))
}

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn bad_request(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text.into())
}

fn simulation_of(row: db::security::SimulationRow) -> SecuritySimulation {
    SecuritySimulation {
        id: row.id,
        project_id: row.project_id,
        repo: row.repo,
        scenarios: row
            .scenarios
            .split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
        state: row.state,
        session_id: row.session_id,
        threats: row.threats,
        error: row.error,
        requested_at: row.requested_at,
        decided_at: row.decided_at,
        finished_at: row.finished_at,
    }
}

async fn found(state: &AppState, id: &str) -> Result<db::security::SimulationRow, ApiFailure> {
    db::security::simulation(&state.db, id)
        .await
        .map_err(internal)?
        .ok_or_else(|| ApiFailure::new(StatusCode::NOT_FOUND, "no such simulation".to_string()))
}

fn scenarios_of(row: &db::security::SimulationRow) -> Vec<Scenario> {
    row.scenarios
        .split(',')
        .filter_map(red_team::scenario)
        .collect()
}

/// `GET /api/security/scenarios`.
async fn list_scenarios() -> Json<Vec<SecurityScenario>> {
    Json(
        red_team::SCENARIOS
            .iter()
            .map(|s| SecurityScenario {
                id: s.id.into(),
                title: s.title.into(),
                brief: s.brief.into(),
            })
            .collect(),
    )
}

/// `GET /api/security/simulations`: the latest, newest first.
async fn list_simulations(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<SecuritySimulation>>, ApiFailure> {
    let rows = db::security::simulations(&state.db, 50)
        .await
        .map_err(internal)?;
    Ok(Json(rows.into_iter().map(simulation_of).collect()))
}

/// `POST /api/security/simulations`: asks for a simulation. Nothing runs
/// until it is approved.
async fn request_simulation(
    State(state): State<Arc<AppState>>,
    Json(body): Json<RequestSecuritySimulation>,
) -> Result<(StatusCode, Json<SecuritySimulation>), ApiFailure> {
    let project = services::projects::get_project(&state.db, &body.project_id).await?;
    let mut chosen: Vec<&str> = Vec::new();
    for id in &body.scenarios {
        let scenario = red_team::scenario(id)
            .ok_or_else(|| bad_request(format!("unknown scenario {id:?}")))?;
        if !chosen.contains(&scenario.id) {
            chosen.push(scenario.id);
        }
    }
    if chosen.is_empty() {
        return Err(bad_request("choose at least one scenario"));
    }
    let now = services::projects::now_ms();
    let id = db::security::request_simulation(
        &state.db,
        &project.id,
        &project.path,
        &chosen.join(","),
        now,
    )
    .await
    .map_err(internal)?;
    Ok((
        StatusCode::CREATED,
        Json(simulation_of(found(&state, &id).await?)),
    ))
}

/// `POST /api/security/simulations/{id}/reject`.
async fn reject(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<SecuritySimulation>, ApiFailure> {
    found(&state, &id).await?;
    let now = services::projects::now_ms();
    if !db::security::decide_simulation(&state.db, &id, "rejected", now)
        .await
        .map_err(internal)?
    {
        return Err(not_pending());
    }
    Ok(Json(simulation_of(found(&state, &id).await?)))
}

fn not_pending() -> ApiFailure {
    ApiFailure::new(
        StatusCode::CONFLICT,
        "this simulation was already approved or rejected".to_string(),
    )
}

/// `POST /api/security/simulations/{id}/approve`: starts the simulation
/// in a sandboxed session with no network, or ends it as failed when no
/// sandbox can confine it.
async fn approve(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<SecuritySimulation>, ApiFailure> {
    let row = found(&state, &id).await?;
    let now = services::projects::now_ms();
    if !db::security::decide_simulation(&state.db, &id, "running", now)
        .await
        .map_err(internal)?
    {
        return Err(not_pending());
    }
    if let Err(why) = start(&state, &row).await {
        db::security::finish_simulation(&state.db, &id, 0, Some(&why), now)
            .await
            .map_err(internal)?;
    }
    Ok(Json(simulation_of(found(&state, &id).await?)))
}

/// Opens the simulation's session, confines it, and sends the agent the
/// scenarios; a watcher keeps the threats it reports.
async fn start(state: &Arc<AppState>, row: &db::security::SimulationRow) -> Result<(), String> {
    let scenarios = scenarios_of(row);
    let request = CreateSessionRequest {
        worktree: Some(true),
        ..Default::default()
    };
    let Json(session) = crate::projects::create_session(
        State(state.clone()),
        UrlPath(row.project_id.clone()),
        Some(Json(request)),
    )
    .await
    .map_err(|e| format!("the session could not open: {e:?}"))?;
    db::security::set_simulation_session(&state.db, &row.id, &session.id)
        .await
        .map_err(|e| e.to_string())?;
    let titles: Vec<&str> = scenarios.iter().map(|s| s.title).collect();
    let title = format!("Red team: {}", titles.join(", "));
    let _ =
        services::projects::update_session(&state.db, &session.id, Some(&title), None, None).await;
    confine(state, &session.id).await?;
    let message = red_team::prompt(&scenarios);
    if let Err(err) = services::projects::record_message(&state.db, &session.id, &message).await {
        tracing::warn!(%err, session = %session.id, "cannot record a simulation's message");
    }
    // Subscribed before the message is sent, so the turn's end is seen.
    let events = state.events.subscribe();
    state
        .agent
        .send_message(&session.id, &message)
        .map_err(|e| format!("the session could not start: {e}"))?;
    let watcher = state.clone();
    let (simulation_id, session_id) = (row.id.clone(), session.id.clone());
    tokio::spawn(async move {
        let report = watch(&session_id, events).await;
        record(&watcher, &simulation_id, report).await;
    });
    Ok(())
}

/// Confines the session's commands to its worktree with no network, and
/// refuses when no sandbox is active.
async fn confine(state: &AppState, session_id: &str) -> Result<(), String> {
    let folder = services::projects::session_folder(&state.db, session_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("the session has no folder")?;
    let mut policy = agent::sandbox::Policy::project(&folder);
    policy.network = false;
    policy.docker = crate::execution::session_backend(state, session_id).await;
    if !state.agent.set_sandbox_policy(session_id, policy) {
        return Err("the session's sandbox could not be set".into());
    }
    match state.agent.sandbox_info(session_id) {
        Some(info) if info.active && !info.network => Ok(()),
        Some(info) => Err(match info.problem {
            Some(problem) => {
                format!("simulations run only in a sandbox, and it is unavailable: {problem}")
            }
            None => "simulations run only in a sandbox, and this machine has none".into(),
        }),
        None => Err("simulations run only in a sandbox, and the session has none".into()),
    }
}

/// The agent's last reply in the session's first turn; `Err` when the
/// turn did not end normally.
async fn watch(
    session_id: &str,
    mut events: tokio::sync::broadcast::Receiver<api_types::SessionEnvelope>,
) -> Result<String, String> {
    let mut last = String::new();
    loop {
        let envelope = match events.recv().await {
            Ok(envelope) => envelope,
            Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => return Err("the server stopped".into()),
        };
        if envelope.event.session_id() != session_id {
            continue;
        }
        match envelope.event {
            SessionEvent::AssistantMessage { content, .. } => {
                let text: String = content
                    .iter()
                    .filter(|block| block["type"] == "text")
                    .filter_map(|block| block["text"].as_str())
                    .collect();
                if !text.trim().is_empty() {
                    last = text;
                }
            }
            SessionEvent::TurnEnded { reason, .. } => {
                return match reason {
                    api_types::TurnEndReason::Completed => Ok(last),
                    other => Err(format!("the session ended early ({other:?})")),
                };
            }
            _ => {}
        }
    }
}

/// Keeps the threats in a simulation's report and ends it.
pub(crate) async fn record(state: &AppState, id: &str, report: Result<String, String>) {
    let now = services::projects::now_ms();
    let outcome = match report {
        Ok(text) => keep_threats(state, id, &text, now).await,
        Err(why) => Err(why),
    };
    let (count, error) = match &outcome {
        Ok(count) => (*count, None),
        Err(why) => (0, Some(why.as_str())),
    };
    if let Err(e) = db::security::finish_simulation(&state.db, id, count, error, now).await {
        tracing::warn!(simulation = %id, "cannot record a simulation's end: {e}");
    }
}

async fn keep_threats(state: &AppState, id: &str, text: &str, now: i64) -> Result<i64, String> {
    let row = db::security::simulation(&state.db, id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("the simulation was removed")?;
    let threats = red_team::threats(text, &scenarios_of(&row));
    for threat in &threats {
        let new = db::security::NewFinding {
            kind: "threat",
            scan_id: None,
            repo: &row.repo,
            scanner: &threat.scanner,
            fingerprint: &threat.fingerprint,
            severity: &threat.severity,
            title: &threat.title,
            detail: &threat.detail,
            package: None,
            version: None,
            advisory: None,
            fix: None,
            path: threat.path.as_deref(),
            line: threat.line,
        };
        db::security::record_finding(&state.db, &new, now)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(threats.len() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{body::Body, http::Request};
    use serde_json::Value;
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

    fn git_in(repo: &std::path::Path, args: &[&str]) {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    async fn app_with(
        sandbox: agent::sandbox::Sandbox,
        name: &str,
    ) -> (Router, Arc<AppState>, String, std::path::PathBuf) {
        crate::test_support::chat_data_dir();
        let pool = db::connect(":memory:").await.unwrap();
        let repo = std::env::temp_dir().join(format!("ig-red-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        git::init(&repo).unwrap();
        std::fs::write(repo.join("app.py"), "print('hi')\n").unwrap();
        git_in(&repo, &["add", "."]);
        git_in(&repo, &["commit", "-qm", "start"]);
        let project = services::projects::open_project(&pool, &repo.to_string_lossy())
            .await
            .unwrap();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool,
            agent: Agent::new(Arc::new(NoModel), events.clone()).with_sandbox(sandbox),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());
        (app, state, project.id, repo)
    }

    #[tokio::test]
    async fn a_simulation_waits_for_approval_runs_sandboxed_and_logs_threats() {
        let (app, state, project, repo) = app_with(
            agent::sandbox::Sandbox::Bubblewrap("/usr/bin/bwrap".into()),
            "ok",
        )
        .await;
        let (_, scenarios) = call(&app, "GET", "/api/security/scenarios", None).await;
        assert_eq!(
            scenarios.as_array().unwrap().len(),
            red_team::SCENARIOS.len()
        );

        for bad in [
            serde_json::json!({"project_id": project, "scenarios": []}),
            serde_json::json!({"project_id": project, "scenarios": ["nope"]}),
        ] {
            let (status, _) = call(&app, "POST", "/api/security/simulations", Some(bad)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }
        let (status, asked) = call(
            &app,
            "POST",
            "/api/security/simulations",
            Some(
                serde_json::json!({"project_id": project, "scenarios": ["injection", "injection"]}),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let asked: SecuritySimulation = serde_json::from_value(asked).unwrap();
        // Nothing runs before approval.
        assert_eq!(
            (asked.state.as_str(), asked.session_id.as_deref()),
            ("pending", None)
        );
        assert_eq!(asked.scenarios, ["injection"]);

        let (status, approved) = call(
            &app,
            "POST",
            &format!("/api/security/simulations/{}/approve", asked.id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{approved}");
        let approved: SecuritySimulation = serde_json::from_value(approved).unwrap();
        assert_eq!(approved.state, "running", "{:?}", approved.error);
        let session = approved.session_id.clone().unwrap();
        let sandbox = state.agent.sandbox_info(&session).unwrap();
        assert!(sandbox.active && !sandbox.network);
        let (status, _) = call(
            &app,
            "POST",
            &format!("/api/security/simulations/{}/reject", asked.id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);

        // The stand-in model ends the turn at once, so the watcher may
        // already have closed this one; keep a report for a fresh one.
        let (_, again) = call(
            &app,
            "POST",
            "/api/security/simulations",
            Some(serde_json::json!({"project_id": project, "scenarios": ["injection"]})),
        )
        .await;
        let again = again["id"].as_str().unwrap().to_string();
        assert!(
            db::security::decide_simulation(&state.db, &again, "running", 1)
                .await
                .unwrap()
        );
        let asked = SecuritySimulation { id: again, ..asked };
        let report = r#"THREAT: {"scenario": "injection", "severity": "critical", "title": "Shell command from a form field", "path": "app.py", "line": 1}"#;
        record(&state, &asked.id, Ok(report.into())).await;
        let done = db::security::simulation(&state.db, &asked.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!((done.state.as_str(), done.threats), ("done", 1));
        let filter = db::security::FindingFilter {
            kind: Some("threat".into()),
            ..Default::default()
        };
        let threats = db::security::findings(&state.db, &filter, 10)
            .await
            .unwrap();
        assert_eq!(threats.len(), 1);
        assert_eq!(threats[0].scanner, "red-team-injection");
        assert_eq!(threats[0].severity, "critical");
        std::fs::remove_dir_all(repo).ok();
    }

    #[tokio::test]
    async fn a_simulation_without_a_sandbox_fails_and_a_rejected_one_never_runs() {
        let (app, state, project, repo) = app_with(agent::sandbox::Sandbox::Off, "off").await;
        let ask = || {
            call(
                &app,
                "POST",
                "/api/security/simulations",
                Some(serde_json::json!({"project_id": project, "scenarios": ["ssrf"]})),
            )
        };
        let (_, first) = ask().await;
        let first: SecuritySimulation = serde_json::from_value(first).unwrap();
        let (_, approved) = call(
            &app,
            "POST",
            &format!("/api/security/simulations/{}/approve", first.id),
            None,
        )
        .await;
        let approved: SecuritySimulation = serde_json::from_value(approved).unwrap();
        assert_eq!(approved.state, "failed");
        assert!(approved.error.unwrap().contains("sandbox"));

        let (_, second) = ask().await;
        let second: SecuritySimulation = serde_json::from_value(second).unwrap();
        let (status, rejected) = call(
            &app,
            "POST",
            &format!("/api/security/simulations/{}/reject", second.id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(rejected["state"], "rejected");
        let (status, _) = call(
            &app,
            "POST",
            &format!("/api/security/simulations/{}/approve", second.id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        let (_, listed) = call(&app, "GET", "/api/security/simulations", None).await;
        assert_eq!(listed.as_array().unwrap().len(), 2);
        assert!(state.agent.sandbox_info("nope").is_none());
        std::fs::remove_dir_all(repo).ok();
    }
}
