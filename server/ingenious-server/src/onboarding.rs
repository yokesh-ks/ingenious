//! What the first-run guide checks (PRD §6.2 Onboarding):
//! `GET /api/prerequisites` says whether git can run and whether the
//! agent's commands have a sandbox. It needs no session or provider.
//! `GET /api/onboarding/checklist` says which first-run steps are done
//! (#608). `POST /api/playbooks/validate` checks a playbook file and
//! `GET /api/playbooks/bundled` lists the ones Ingenious ships (#610).

use std::sync::Arc;

use agent::sandbox::Sandbox;
use api_types::{
    FirstRunChecklist, Playbook, PlaybookCheck, Prerequisite, PrerequisiteKind, ValidatePlaybook,
};
use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};

use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/prerequisites", get(prerequisites))
        .route("/onboarding/checklist", get(checklist))
        .route("/playbooks/validate", post(validate_playbook))
        .route("/playbooks/bundled", get(bundled_playbooks))
}

/// Checks a playbook file: the playbook when it is valid, or every
/// problem with its line.
async fn validate_playbook(Json(body): Json<ValidatePlaybook>) -> Json<PlaybookCheck> {
    Json(match agent::playbooks::parse(&body.text) {
        Ok(playbook) => PlaybookCheck {
            playbook: Some(playbook),
            problems: Vec::new(),
        },
        Err(problems) => PlaybookCheck {
            playbook: None,
            problems,
        },
    })
}

/// The playbooks Ingenious ships with.
async fn bundled_playbooks() -> Json<Vec<Playbook>> {
    Json(agent::playbooks::bundled())
}

async fn prerequisites(State(state): State<Arc<AppState>>) -> Json<Vec<Prerequisite>> {
    let git = tokio::task::spawn_blocking(git::version)
        .await
        .unwrap_or_else(|err| Err(err.to_string()));
    Json(check(git, state.agent.sandbox()))
}

/// Which first-run steps are done, read from what exists: a provider
/// that can serve a session, an open project, a chat and a project
/// session, archived ones included.
async fn checklist(
    State(state): State<Arc<AppState>>,
) -> Result<Json<FirstRunChecklist>, crate::projects::ApiFailure> {
    let internal = |e: sqlx::Error| crate::projects::ApiFailure::internal(e.to_string());
    let has = |sql: &'static str| {
        let pool = state.db.clone();
        async move { sqlx::query_scalar::<_, bool>(sql).fetch_one(&pool).await }
    };
    let project = has("SELECT EXISTS (SELECT 1 FROM projects)")
        .await
        .map_err(internal)?;
    let chat = has("SELECT EXISTS (SELECT 1 FROM sessions WHERE kind = 'chat')")
        .await
        .map_err(internal)?;
    let session = has("SELECT EXISTS (SELECT 1 FROM sessions WHERE kind = 'project')")
        .await
        .map_err(internal)?;
    // A local runtime started since the last look counts too.
    crate::settings::refresh_ollama(&state).await;
    Ok(Json(FirstRunChecklist {
        provider: state.agent.providers().catalog().default.is_some(),
        project,
        chat,
        session,
    }))
}

/// The prerequisites, given what running `git --version` gave and the
/// sandbox the agent's commands run in.
fn check(git: Result<String, String>, sandbox: &Sandbox) -> Vec<Prerequisite> {
    let git = match git {
        Ok(version) => Prerequisite {
            kind: PrerequisiteKind::Git,
            ok: true,
            detail: version,
        },
        Err(err) => Prerequisite {
            kind: PrerequisiteKind::Git,
            ok: false,
            detail: format!(
                "git cannot be run ({err}). Install git and restart Ingenious: projects are \
                 git repositories."
            ),
        },
    };
    let sandbox = match sandbox {
        Sandbox::Unavailable(reason) => Prerequisite {
            kind: PrerequisiteKind::Sandbox,
            ok: false,
            detail: format!("The agent's commands will not run: {reason}."),
        },
        found => Prerequisite {
            kind: PrerequisiteKind::Sandbox,
            ok: true,
            detail: format!("Commands run in {}.", found.name()),
        },
    };
    vec![git, sandbox]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn met_prerequisites_say_what_was_found() {
        let found = check(
            Ok("git version 2.43.0".into()),
            &Sandbox::Bubblewrap("/usr/bin/bwrap".into()),
        );
        assert_eq!(
            found,
            vec![
                Prerequisite {
                    kind: PrerequisiteKind::Git,
                    ok: true,
                    detail: "git version 2.43.0".into(),
                },
                Prerequisite {
                    kind: PrerequisiteKind::Sandbox,
                    ok: true,
                    detail: "Commands run in bubblewrap.".into(),
                },
            ]
        );
    }

    #[test]
    fn missing_prerequisites_say_what_to_do() {
        let found = check(
            Err("cannot run git: No such file or directory".into()),
            &Sandbox::Unavailable("bubblewrap (bwrap) is not installed".into()),
        );
        assert!(!found[0].ok);
        assert_eq!(
            found[0].detail,
            "git cannot be run (cannot run git: No such file or directory). Install git and \
             restart Ingenious: projects are git repositories."
        );
        assert!(!found[1].ok);
        assert_eq!(
            found[1].detail,
            "The agent's commands will not run: bubblewrap (bwrap) is not installed."
        );
    }

    #[tokio::test]
    async fn the_checklist_ticks_as_projects_chats_and_sessions_appear() {
        crate::test_support::chat_data_dir();
        let events = services::EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: agent::Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let read = || async { checklist(State(state.clone())).await.unwrap().0 };
        assert_eq!(read().await, FirstRunChecklist::default());

        let repo = std::env::temp_dir().join(format!("ig-checklist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        git::init(&repo).unwrap();
        let project = services::projects::open_project(&state.db, &repo.to_string_lossy())
            .await
            .unwrap();
        let add = |id: &'static str, project: Option<String>, kind: &'static str| {
            let pool = state.db.clone();
            async move {
                sqlx::query(
                    "INSERT INTO sessions (id, project_id, title, created_at, updated_at, kind) \
                     VALUES (?1, ?2, 't', 1, 1, ?3)",
                )
                .bind(id)
                .bind(project)
                .bind(kind)
                .execute(&pool)
                .await
                .unwrap();
            }
        };
        add("c1", None, "chat").await;
        let found = read().await;
        assert!(found.project && found.chat && !found.session && !found.provider);
        add("s1", Some(project.id), "project").await;
        assert!(read().await.session);
        assert!(!read().await.complete());
        std::fs::remove_dir_all(repo).ok();
    }

    #[tokio::test]
    async fn the_checks_are_served_without_any_session() {
        let events = services::EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: agent::Agent::with_providers(Default::default(), events.clone())
                .with_sandbox(Sandbox::Unavailable("no sandbox here".into())),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new().nest("/api", router()).with_state(state);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let served: Vec<Prerequisite> = reqwest::get(format!("http://{addr}/api/prerequisites"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        // This machine has git, as the other tests need it too.
        assert_eq!(served[0].kind, PrerequisiteKind::Git);
        assert!(served[0].ok, "{}", served[0].detail);
        assert!(served[0].detail.starts_with("git version"));
        assert_eq!(
            served[1],
            Prerequisite {
                kind: PrerequisiteKind::Sandbox,
                ok: false,
                detail: "The agent's commands will not run: no sandbox here.".into(),
            }
        );

        let client = reqwest::Client::new();
        let check = |text: &'static str| {
            let client = client.clone();
            async move {
                client
                    .post(format!("http://{addr}/api/playbooks/validate"))
                    .json(&ValidatePlaybook { text: text.into() })
                    .send()
                    .await
                    .unwrap()
                    .json::<PlaybookCheck>()
                    .await
                    .unwrap()
            }
        };
        let good = check("---\nname: hi\ndescription: Says hi.\n---\n## Greet\nSay hi.\n").await;
        assert_eq!(good.playbook.unwrap().steps[0].title, "Greet");
        assert!(good.problems.is_empty());
        let bad = check("---\nname: hi\n---\n").await;
        assert!(bad.playbook.is_none());
        assert!(bad
            .problems
            .iter()
            .any(|p| p.message.contains("description")));
        let bundled: Vec<Playbook> = reqwest::get(format!("http://{addr}/api/playbooks/bundled"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(bundled.len(), agent::playbooks::BUNDLED.len());
    }
}
