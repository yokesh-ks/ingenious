//! A bot's computer (PRD 2.0 §9, #532): where the commands of the sessions
//! a bot works in run. A bot gets a Docker container by default, built on
//! the execution backend of #516, so it changes nothing outside the folders
//! mounted into it. The container sleeps (stops and removes itself) after
//! [`docker::IDLE_MINUTES`] with no command, and wakes on the next one.
//! This computer is used only after the person opts in, having been warned.
//! A bot in a container never falls back to this computer: when Docker is
//! missing, its commands fail and say why.

use std::sync::Arc;

use agent::docker::{self, DockerBackend};
use api_types::BotComputers;
use axum::{http::StatusCode, routing::get, Json, Router};
use db::bots::BotRow;

use crate::{projects::ApiFailure, state::AppState};

/// A bot in a Docker container.
pub const CONTAINER: &str = db::bots::CONTAINER;
/// A bot on this computer.
pub const HOST: &str = "host";
/// The image a bot's container uses when it names none: Debian with the
/// usual build and version-control tools.
pub const DEFAULT_IMAGE: &str = "buildpack-deps:bookworm";

/// What a person is told before letting a bot use this computer.
pub const HOST_WARNING: &str = "a bot on this computer can read, change and delete anything \
     your account can, and reach the network; confirm that you accept this to move it there";

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/bots/computers", get(computers))
}

/// `GET /api/bots/computers`.
async fn computers() -> Json<BotComputers> {
    Json(BotComputers {
        docker_available: tokio::task::spawn_blocking(docker::available)
            .await
            .unwrap_or(false),
        default_image: DEFAULT_IMAGE.to_owned(),
        idle_minutes: i64::from(docker::IDLE_MINUTES),
    })
}

fn bad_request(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text)
}

/// A bot's computer, as it is to be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Computer {
    pub kind: String,
    pub image: Option<String>,
}

/// The computer a bot is saved with: what the person asked for, or what
/// it had (`before`), or a container for a new bot. Moving onto this
/// computer needs `host_ok`, and a CLI engine needs this computer.
pub fn choose(
    asked: Option<&str>,
    image: Option<&str>,
    host_ok: bool,
    engine: &str,
    before: Option<&BotRow>,
) -> Result<Computer, ApiFailure> {
    let kind = match asked.map(str::trim).filter(|k| !k.is_empty()) {
        Some(kind) if kind == CONTAINER || kind == HOST => kind.to_owned(),
        Some(other) => {
            return Err(bad_request(format!(
                "{other} is not a computer; choose container or host"
            )))
        }
        None => before.map_or_else(|| CONTAINER.to_owned(), |b| b.computer.clone()),
    };
    let was_host = before.is_some_and(|b| b.computer == HOST);
    if kind == HOST && !was_host && !host_ok {
        return Err(bad_request(HOST_WARNING).code("bot_host_needs_consent"));
    }
    if kind != HOST && agent::cli_engine::command_for(engine).is_some() {
        return Err(bad_request(
            "a CLI engine runs its tools on this computer, so the bot must be allowed to use \
             this computer, or use Ingenious's own agent",
        )
        .code("bot_engine_needs_host"));
    }
    let image = match image {
        Some(image) => crate::execution::checked_image(Some(image.to_owned()))?,
        None => before.and_then(|b| b.computer_image.clone()),
    };
    Ok(Computer { kind, image })
}

/// The container session `session_id` of `bot` runs its commands in;
/// `None` when the bot uses this computer.
pub fn backend(bot: &BotRow, session_id: &str) -> Option<DockerBackend> {
    (bot.computer != HOST).then(|| DockerBackend {
        image: bot
            .computer_image
            .clone()
            .filter(|i| !i.is_empty())
            .unwrap_or_else(|| DEFAULT_IMAGE.to_owned()),
        session_id: session_id.to_owned(),
    })
}

/// The bot that works in session `session_id`, if any.
pub async fn owner(state: &AppState, session_id: &str) -> Option<BotRow> {
    db::bots::owner_of_session(&state.db, session_id)
        .await
        .unwrap_or_else(|err| {
            tracing::warn!(%err, %session_id, "cannot look up the session's bot");
            None
        })
}

/// Moves the bot's open sessions to its computer from their next command,
/// and stops the containers it no longer uses.
pub async fn follow(state: &AppState, before: &BotRow, after: &BotRow) {
    if (&before.computer, &before.computer_image) == (&after.computer, &after.computer_image) {
        return;
    }
    let sessions = db::bots::sessions_of_bot(&state.db, &after.id)
        .await
        .unwrap_or_default();
    for session_id in sessions {
        docker::stop_session(&session_id);
        let Some(mut policy) = state.agent.policy(&session_id) else {
            continue;
        };
        policy.docker = backend(after, &session_id);
        let _ = state.agent.set_sandbox_policy(&session_id, policy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::response::IntoResponse;

    fn bot(computer: &str) -> BotRow {
        BotRow {
            id: "b1".into(),
            name: "Ada".into(),
            persona: String::new(),
            model_provider: None,
            model_name: None,
            model_effort: None,
            folder: "/tmp/ada".into(),
            approval_mode: "ask".into(),
            engine: "ingenious".into(),
            connected_apps: String::new(),
            session_id: None,
            created_at: 0,
            updated_at: 0,
            computer: computer.into(),
            computer_image: None,
        }
    }

    fn refused(result: Result<Computer, ApiFailure>) -> StatusCode {
        result.unwrap_err().into_response().status()
    }

    #[test]
    fn a_new_bot_gets_a_container_and_this_computer_needs_consent() {
        let made = choose(None, None, false, "ingenious", None).unwrap();
        assert_eq!((made.kind.as_str(), made.image), (CONTAINER, None));
        assert_eq!(
            refused(choose(Some(HOST), None, false, "ingenious", None)),
            StatusCode::BAD_REQUEST
        );
        let host = choose(Some(HOST), None, true, "ingenious", None).unwrap();
        assert_eq!(host.kind, HOST);
        // A bot already on this computer stays there without asking again.
        let kept = choose(None, None, false, "ingenious", Some(&bot(HOST))).unwrap();
        assert_eq!(kept.kind, HOST);
        let kept = choose(Some(HOST), None, false, "ingenious", Some(&bot(HOST))).unwrap();
        assert_eq!(kept.kind, HOST);
        assert_eq!(
            refused(choose(Some("vm"), None, true, "ingenious", None)),
            StatusCode::BAD_REQUEST
        );
    }

    #[test]
    fn a_cli_engine_needs_this_computer() {
        let engine = "custom:/usr/bin/true";
        assert_eq!(
            refused(choose(None, None, false, engine, None)),
            StatusCode::BAD_REQUEST
        );
        assert!(choose(Some(HOST), None, true, engine, None).is_ok());
    }

    #[test]
    fn the_image_is_checked_kept_and_defaulted() {
        let mut before = bot(CONTAINER);
        before.computer_image = Some("rust:1.85".into());
        let kept = choose(None, None, false, "ingenious", Some(&before)).unwrap();
        assert_eq!(kept.image.as_deref(), Some("rust:1.85"));
        let cleared = choose(None, Some(" "), false, "ingenious", Some(&before)).unwrap();
        assert_eq!(cleared.image, None);
        assert_eq!(
            refused(choose(
                None,
                Some("rust; rm -rf /"),
                false,
                "ingenious",
                None
            )),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(backend(&before, "s1").unwrap().image, "rust:1.85");
        assert_eq!(backend(&bot(CONTAINER), "s1").unwrap().image, DEFAULT_IMAGE);
        assert!(backend(&bot(HOST), "s1").is_none());
    }
}
