//! What the first-run guide checks (PRD §6.2 Onboarding):
//! `GET /api/prerequisites` says whether git can run and whether the
//! agent's commands have a sandbox. It needs no session or provider.

use std::sync::Arc;

use agent::sandbox::Sandbox;
use api_types::{Prerequisite, PrerequisiteKind};
use axum::{extract::State, routing::get, Json, Router};

use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/prerequisites", get(prerequisites))
}

async fn prerequisites(State(state): State<Arc<AppState>>) -> Json<Vec<Prerequisite>> {
    let git = tokio::task::spawn_blocking(git::version)
        .await
        .unwrap_or_else(|err| Err(err.to_string()));
    Json(check(git, state.agent.sandbox()))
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
    }
}
