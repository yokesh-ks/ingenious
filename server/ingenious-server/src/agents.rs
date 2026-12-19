//! HTTP API for the agents a project defines (PRD §6.2 Plugin
//! architecture): `GET /api/projects/{id}/agents` reads the project's
//! `.agents/agents/` folder each time, so an agent added or fixed on disk
//! is found the next time the project is opened. `PUT
//! /api/sessions/{id}/agent` picks the agent a session acts as (PRD §6.2
//! Composer).

use std::{path::Path as FsPath, sync::Arc};

use api_types::{ProjectAgents, Session, SessionEvent, SetSessionAgentRequest};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
    Json, Router,
};
use services::projects;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/projects/{id}/agents", get(project_agents))
        .route("/sessions/{id}/agent", put(set_session_agent))
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

/// The project's agents, and the agent files that are broken.
async fn project_agents(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<ProjectAgents> {
    let project = projects::get_project(&state.db, &id).await?;
    let scan = agent::agents::scan(FsPath::new(&project.path));
    Ok(Json((&scan).into()))
}

/// Makes a session act as one of its project's agents, or as the default
/// agent, from its next request. An agent that is missing, broken or names
/// a tool the session does not have is refused, saying why.
async fn set_session_agent(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SetSessionAgentRequest>,
) -> ApiResult<Session> {
    let session = projects::get_session(&state.db, &id).await?;
    let found = match (&body.agent, &session.project_id) {
        (None, _) => None,
        (Some(_), None) => {
            return Err(ApiFailure::new(
                StatusCode::BAD_REQUEST,
                "a chat has no project, so it has no project agents",
            ))
        }
        (Some(name), Some(project_id)) => {
            let project = projects::get_project(&state.db, project_id).await?;
            let found = agent::agents::find(FsPath::new(&project.path), name)
                .map_err(|err| ApiFailure::new(StatusCode::BAD_REQUEST, err))?;
            Some(found)
        }
    };
    crate::routes::ensure_open(&state, &id).await;
    if state.agent.is_running(&id) {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "the agent can change once this turn has finished",
        )
        .code("turn_running"));
    }
    state
        .agent
        .set_agent(&id, found)
        .map_err(|err| ApiFailure::new(StatusCode::BAD_REQUEST, err.to_string()))?;
    let mut session = projects::set_session_agent(&state.db, &id, body.agent.as_deref()).await?;
    session.running = state.agent.is_running(&id);
    session.awaiting_approval = state.agent.is_awaiting_approval(&id);
    Ok(Json(session))
}

/// Makes a session that is being opened act as the project agent it was
/// left with. One that can no longer be used is dropped, and the session
/// says why.
pub(crate) async fn restore(state: &AppState, session_id: &str, name: &str, folder: &FsPath) {
    let applied = agent::agents::find(folder, name).and_then(|found| {
        state
            .agent
            .set_agent(session_id, Some(found))
            .map_err(|err| err.to_string())
    });
    let Err(err) = applied else { return };
    tracing::warn!(%err, %session_id, "cannot restore the session's agent");
    if let Err(err) = projects::set_session_agent(&state.db, session_id, None).await {
        tracing::warn!(%err, %session_id, "cannot clear the session's agent");
    }
    state.events.publish(SessionEvent::Error {
        session_id: session_id.to_string(),
        message: format!("The session no longer acts as the {name} agent. {err}"),
    });
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, sync::Mutex, time::Duration};

    use agent::{
        model::{ModelClient, ModelError, ModelEvent, ModelRequest},
        Agent,
    };
    use reqwest::Method;
    use serde_json::{json, Value};
    use services::EventService;
    use tokio::sync::mpsc;

    use super::*;

    /// Records each request's system prompt and tool names, and replies
    /// "ok".
    #[derive(Default)]
    struct RecordingModel(Mutex<Vec<(String, Vec<String>)>>);

    impl RecordingModel {
        fn last(&self) -> (String, Vec<String>) {
            self.0.lock().unwrap().last().cloned().unwrap()
        }
    }

    impl ModelClient for RecordingModel {
        fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            let tools = request.tools.iter().map(|t| t.name.to_string()).collect();
            self.0
                .lock()
                .unwrap()
                .push((request.system.unwrap_or_default(), tools));
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("ok".into()))).await;
            });
            rx
        }
    }

    async fn start_with(model: Arc<RecordingModel>) -> (String, Arc<AppState>) {
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(model, events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new()
            .nest("/api", crate::projects::router().merge(router()))
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api"), state)
    }

    async fn start() -> String {
        start_with(Arc::default()).await.0
    }

    async fn send(method: Method, url: &str, body: Value) -> (reqwest::StatusCode, Value) {
        let res = reqwest::Client::new()
            .request(method, url)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = res.status();
        (status, res.json().await.unwrap_or(Value::Null))
    }

    /// Sends a message in `id` and waits until the model has seen `count`
    /// requests and the turn is over.
    async fn say(state: &AppState, model: &RecordingModel, id: &str, count: usize) {
        crate::routes::handle_client_message(
            state,
            &json!({ "type": "send_message", "session_id": id, "text": "hi" }).to_string(),
        )
        .await;
        for _ in 0..300 {
            if model.0.lock().unwrap().len() >= count && !state.agent.is_running(id) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the model was not called");
    }

    /// A project holding the reviewer agent, and a session in it.
    async fn session_with_reviewer(api: &str) -> (PathBuf, String) {
        let repo = repo(&[(".agents/agents/reviewer.md", REVIEWER)]);
        let pid = open(api, &repo).await;
        let (_, session) = send(
            Method::POST,
            &format!("{api}/projects/{pid}/sessions"),
            json!({}),
        )
        .await;
        (repo, session["id"].as_str().unwrap().to_string())
    }

    const REVIEWER: &str = "---\nname: reviewer\ndescription: Reviews changes\n\
                            tools: read, grep\n---\nOnly review; never edit.\n";

    /// A folder that counts as a git repository, holding `files`.
    fn repo(files: &[(&str, &str)]) -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ig-agents-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join(".git")).unwrap();
        for (name, body) in files {
            let path = dir.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, body).unwrap();
        }
        dir
    }

    async fn open(api: &str, repo: &FsPath) -> String {
        let project: Value = reqwest::Client::new()
            .post(format!("{api}/projects"))
            .json(&json!({ "path": repo }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        project["id"].as_str().unwrap().to_string()
    }

    async fn agents(api: &str, id: &str) -> Value {
        reqwest::get(format!("{api}/projects/{id}/agents"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn opening_a_project_finds_its_agents_and_reports_broken_ones() {
        let api = start().await;
        let repo = repo(&[
            (
                ".agents/agents/reviewer.md",
                "---\nname: reviewer\ndescription: Reviews changes\ntools: read, grep\n---\n\
                 Review the change.\n",
            ),
            (
                ".agents/agents/broken.md",
                "---\nname: broken\n---\nNo description.\n",
            ),
        ]);
        let id = open(&api, &repo).await;
        assert_eq!(
            agents(&api, &id).await,
            json!({
                "agents": [{
                    "name": "reviewer",
                    "description": "Reviews changes",
                    "tools": ["read", "grep"],
                    "path": ".agents/agents/reviewer.md"
                }],
                "problems": [{
                    "path": ".agents/agents/broken.md",
                    "error": "the frontmatter has no description"
                }]
            })
        );

        // The file is read from the project each time, so one added later
        // is found when the project is opened again.
        fs::write(
            repo.join(".agents/agents/writer.md"),
            "---\nname: writer\ndescription: Writes docs\n---\nWrite docs.\n",
        )
        .unwrap();
        let names: Vec<Value> = agents(&api, &id).await["agents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["name"].clone())
            .collect();
        assert_eq!(names, vec![json!("reviewer"), json!("writer")]);
        fs::remove_dir_all(repo).unwrap();
    }

    #[tokio::test]
    async fn a_chosen_agent_shapes_the_next_request_and_is_shown() {
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start_with(model.clone()).await;
        let (repo, id) = session_with_reviewer(&api).await;
        let mut events = state.events.subscribe();

        let (status, session) = send(
            Method::PUT,
            &format!("{api}/sessions/{id}/agent"),
            json!({ "agent": "reviewer" }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK);
        assert_eq!(session["agent"], "reviewer");
        let stored = projects::get_session(&state.db, &id).await.unwrap();
        assert_eq!(stored.agent.as_deref(), Some("reviewer"));

        say(&state, &model, &id, 1).await;
        let (system, tools) = model.last();
        assert!(system.contains("<agent name=\"reviewer\""), "{system}");
        assert!(system.contains("Only review; never edit."));
        assert_eq!(tools, ["read", "grep"]);
        let started = loop {
            if let SessionEvent::TurnStarted { agent, .. } = events.recv().await.unwrap().event {
                break agent;
            }
        };
        assert_eq!(started.as_deref(), Some("reviewer"));

        // Back to the default agent: its instructions and limits go.
        let (status, session) = send(
            Method::PUT,
            &format!("{api}/sessions/{id}/agent"),
            json!({ "agent": null }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK);
        assert!(session.get("agent").is_none());
        say(&state, &model, &id, 2).await;
        let (system, tools) = model.last();
        assert!(!system.contains("<agent"));
        assert!(tools.len() > 2 && tools.contains(&"bash".to_string()));
        fs::remove_dir_all(repo).unwrap();
    }

    #[tokio::test]
    async fn an_agent_naming_a_tool_the_session_lacks_is_refused() {
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start_with(model.clone()).await;
        let (repo, id) = session_with_reviewer(&api).await;
        fs::write(
            repo.join(".agents/agents/dba.md"),
            "---\nname: dba\ndescription: Queries the database\n\
             tools: read, mcp__db__query\n---\nAnswer from the database.\n",
        )
        .unwrap();

        let (status, body) = send(
            Method::PUT,
            &format!("{api}/sessions/{id}/agent"),
            json!({ "agent": "dba" }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::BAD_REQUEST);
        assert_eq!(
            body["error"],
            "The dba agent cannot run in this session: it names the tool mcp__db__query, \
             which this session does not have. Remove it from .agents/agents/dba.md, or \
             connect what provides it, then choose the agent again."
        );
        let (status, body) = send(
            Method::PUT,
            &format!("{api}/sessions/{id}/agent"),
            json!({ "agent": "ghost" }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::BAD_REQUEST);
        assert_eq!(body["error"], "This project has no agent named ghost.");

        // Nothing changed: the session still runs as the default agent.
        let stored = projects::get_session(&state.db, &id).await.unwrap();
        assert_eq!(stored.agent, None);
        say(&state, &model, &id, 1).await;
        assert!(!model.last().0.contains("<agent"));
        fs::remove_dir_all(repo).unwrap();
    }

    #[tokio::test]
    async fn a_reopened_session_keeps_its_agent_or_says_why_it_cannot() {
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start_with(model.clone()).await;
        let (repo, id) = session_with_reviewer(&api).await;
        send(
            Method::PUT,
            &format!("{api}/sessions/{id}/agent"),
            json!({ "agent": "reviewer" }),
        )
        .await;

        // As after a restart: the session opens again from what is stored.
        state.agent.close_session(&id);
        say(&state, &model, &id, 1).await;
        assert!(model.last().0.contains("<agent name=\"reviewer\""));
        assert_eq!(model.last().1, ["read", "grep"]);

        // Its file is gone by the next opening: the session drops it and
        // says so.
        state.agent.close_session(&id);
        fs::remove_file(repo.join(".agents/agents/reviewer.md")).unwrap();
        let mut events = state.events.subscribe();
        crate::routes::ensure_open(&state, &id).await;
        let message = loop {
            if let SessionEvent::Error { message, .. } = events.recv().await.unwrap().event {
                break message;
            }
        };
        assert_eq!(
            message,
            "The session no longer acts as the reviewer agent. This project has no agent \
             named reviewer."
        );
        let stored = projects::get_session(&state.db, &id).await.unwrap();
        assert_eq!(stored.agent, None);
        fs::remove_dir_all(repo).unwrap();
    }

    #[tokio::test]
    async fn a_project_without_agents_lists_none() {
        let api = start().await;
        let repo = repo(&[]);
        let id = open(&api, &repo).await;
        assert_eq!(
            agents(&api, &id).await,
            json!({ "agents": [], "problems": [] })
        );
        let missing = reqwest::get(format!("{api}/projects/nope/agents"))
            .await
            .unwrap();
        assert_eq!(missing.status(), reqwest::StatusCode::NOT_FOUND);
        fs::remove_dir_all(repo).unwrap();
    }
}
