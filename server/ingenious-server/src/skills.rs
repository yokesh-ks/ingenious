//! Skills (PRD §6.1 Skills): the skills a session can run by name from the
//! composer.

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/sessions/{id}/skills", get(session_skills))
}

/// The skills session `id` can run now: its project's, the user's and the
/// built-in ones that are turned on, one per name.
async fn session_skills(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<api_types::Skill>>, ApiFailure> {
    crate::routes::ensure_open(&state, &id).await;
    let skills = state
        .agent
        .session_skills(&id)
        .ok_or_else(|| ApiFailure::new(StatusCode::NOT_FOUND, "no such session"))?;
    Ok(Json(skills.iter().map(|s| s.info()).collect()))
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use agent::{
        model::{ModelClient, ModelError, ModelEvent, ModelRequest},
        skills::SkillFolders,
        Agent,
    };
    use serde_json::Value;
    use services::EventService;
    use tokio::sync::mpsc;

    use super::*;

    struct NoModel;

    impl ModelClient for NoModel {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            mpsc::channel(1).1
        }
    }

    fn folder() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ig-skills-api-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    pub(crate) fn write_skill(folder: &std::path::Path, name: &str, description: &str) {
        let dir = folder.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: {description}\n---\n\nDo it.\n"),
        )
        .unwrap();
    }

    /// A server whose user skills folder holds `notes`, with a project
    /// whose `.agents/skills/` holds `release`.
    pub(crate) async fn start() -> (String, Arc<AppState>, PathBuf, PathBuf) {
        let root = folder();
        let user = root.join("user-skills");
        write_skill(&user, "notes", "Take meeting notes");
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        write_skill(&repo.join(".agents/skills"), "release", "Cut a release");
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(NoModel), events.clone()).with_skills(SkillFolders {
                user: Some(user.clone()),
                ..Default::default()
            }),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api"), state, user, repo)
    }

    pub(crate) async fn new_session(state: &AppState, repo: &std::path::Path) -> String {
        let project = services::projects::open_project(&state.db, &repo.to_string_lossy())
            .await
            .unwrap();
        let (session, _) = services::projects::create_session(&state.db, &project.id, None)
            .await
            .unwrap();
        session.id
    }

    #[tokio::test]
    async fn a_session_lists_the_skills_it_can_run() {
        let (api, state, user, repo) = start().await;
        let id = new_session(&state, &repo).await;
        let skills: Vec<Value> = reqwest::get(format!("{api}/sessions/{id}/skills"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let listed: Vec<(&str, &str, &str)> = skills
            .iter()
            .map(|s| {
                (
                    s["name"].as_str().unwrap(),
                    s["source"].as_str().unwrap(),
                    s["description"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            listed,
            vec![
                ("notes", "user", "Take meeting notes"),
                ("release", "project", "Cut a release"),
            ]
        );
        // A turned-off skill is not listed.
        state
            .agent
            .skill_folders()
            .disabled
            .write()
            .unwrap()
            .insert(user.join("notes"));
        let skills: Vec<Value> = reqwest::get(format!("{api}/sessions/{id}/skills"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0]["name"], "release");
        let missing = reqwest::get(format!("{api}/sessions/nope/skills"))
            .await
            .unwrap();
        assert_eq!(missing.status(), 404);
    }
}
