//! HTTP API for the agents a project defines (PRD §6.2 Plugin
//! architecture): `GET /api/projects/{id}/agents` reads the project's
//! `.agents/agents/` folder each time, so an agent added or fixed on disk
//! is found the next time the project is opened.

use std::{path::Path as FsPath, sync::Arc};

use api_types::ProjectAgents;
use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};
use services::projects;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/projects/{id}/agents", get(project_agents))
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

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use agent::{
        model::{ModelClient, ModelError, ModelEvent, ModelRequest},
        Agent,
    };
    use serde_json::{json, Value};
    use services::EventService;
    use tokio::sync::mpsc;

    use super::*;

    struct Silent;

    impl ModelClient for Silent {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            mpsc::channel(1).1
        }
    }

    async fn start() -> String {
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(Silent), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new()
            .nest("/api", crate::projects::router().merge(router()))
            .with_state(state);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}/api")
    }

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
