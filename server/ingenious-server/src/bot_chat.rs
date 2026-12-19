//! Bot chat (PRD 2.0 §9, #519): each bot talks in a chat of its own that
//! runs on the session engine with the bot's persona, model, folder and
//! approval mode. Its messages stream with tool, subagent and approval rows
//! like any chat's, and its transcript is kept with the session.

use std::{path::Path as FsPath, sync::Arc};

use agent::tools::ToolBox;
use api_types::{CreateSessionRequest, Session};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::post,
    Json, Router,
};
use db::bots::BotRow;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/bots/{id}/chat", post(open_chat))
}

/// The bot whose chat `session_id` is, if any.
pub(crate) async fn bot_of_chat(state: &AppState, session_id: &str) -> Option<BotRow> {
    db::bots::bot_for_session(&state.db, session_id)
        .await
        .unwrap_or_else(|err| {
            tracing::warn!(%err, %session_id, "cannot look up the chat's bot");
            None
        })
}

/// What the bot is told about itself: its name, then its persona.
pub fn instructions(bot: &BotRow) -> String {
    let persona = bot.persona.trim();
    if persona.is_empty() {
        format!("You are {}, a teammate working in this folder.", bot.name)
    } else {
        format!("You are {}.\n\n{persona}", bot.name)
    }
}

/// What every bot is told about learning from its work (#524): it may
/// propose a skill, or a better version of one, which the user approves.
pub const SKILL_HINT: &str = "When you finish a task you expect to do again, or find a better way \
     to follow a skill you used, you may propose it with skill_save: a new skill, or the \
     changed skill with replace: true. Write SKILL.md in the Agent Skills format. The user \
     sees the change as a diff, and nothing is saved unless they approve it.";

/// The provider id of bot `bot_id`'s own engine.
fn engine_provider(bot_id: &str) -> String {
    format!("bot-engine-{bot_id}")
}

/// The model a bot on a CLI engine (#520) talks to: its engine, set up as
/// a provider of its own that runs in the bot's folder. `None` for a bot
/// on Ingenious's own agent.
pub(crate) fn engine_model(state: &AppState, bot: &BotRow) -> Option<api_types::SessionModel> {
    use agent::cli_engine::{command_for, known, CliProvider, CUSTOM_PREFIX, MODEL};
    let command = command_for(&bot.engine)?;
    let name = match known(&bot.engine) {
        Some(cli) => cli.name.to_owned(),
        None => {
            let path = bot.engine.trim_start_matches(CUSTOM_PREFIX);
            let file = std::path::Path::new(path)
                .file_name()
                .map_or_else(|| path.to_owned(), |f| f.to_string_lossy().into_owned());
            format!("Custom binary ({file})")
        }
    };
    let id = engine_provider(&bot.id);
    state.agent.providers().add(Arc::new(CliProvider::new(
        id.clone(),
        name,
        command,
        std::path::PathBuf::from(&bot.folder),
    )));
    Some(api_types::SessionModel {
        provider: id,
        model: MODEL.to_owned(),
        effort: Default::default(),
    })
}

/// The tools a bot's chat works with: a chat's tools in the bot's own
/// folder, with the bot's persona as the chat's instructions.
pub(crate) async fn bot_tools(
    state: &AppState,
    session_id: &str,
    bot: &BotRow,
    folder: &FsPath,
) -> ToolBox {
    let beside_pad = services::scratchpads::for_chat(&state.db, session_id)
        .await
        .is_ok_and(|pad| pad.is_some());
    // A Security Bot also sees its repository's open findings (#552).
    let told = match crate::security_bot::findings_context(state, bot).await {
        Some(findings) => format!("{}\n\n{findings}", instructions(bot)),
        None => instructions(bot),
    };
    // What the bot knows about the user (#531).
    let told = crate::bot_memory::with_profile(state, &bot.id, told).await;
    let told = format!("{told}\n\n{SKILL_HINT}");
    // The actions of the apps the bot may use (#534).
    let apps: Vec<String> = bot
        .connected_apps
        .split(',')
        .map(str::trim)
        .filter(|app| !app.is_empty())
        .map(str::to_owned)
        .collect();
    let tools = ToolBox::for_chat(folder)
        .with_chat_instructions(Some(told))
        .with_apps(apps);
    if beside_pad {
        tools.with_scratchpad()
    } else {
        tools
    }
}

/// The session with whether it is running or waiting now.
fn live(state: &AppState, mut session: Session) -> Session {
    session.running = state.agent.is_running(&session.id);
    session.awaiting_approval = state.agent.is_awaiting_approval(&session.id);
    session
}

/// `POST /api/bots/{id}/chat`: the bot's chat, opened for the agent, made
/// the first time with the bot's model (or the saved default) and approval
/// mode, titled after the bot.
pub(crate) async fn open_chat(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Session>, ApiFailure> {
    let bot = crate::bots::found(&state, &id).await?;
    if let Some(session_id) = bot.session_id.as_deref() {
        // A chat deleted from the Chats list is made again.
        if let Ok(session) = services::projects::get_session(&state.db, session_id).await {
            crate::routes::ensure_open(&state, session_id).await;
            return Ok(Json(live(&state, session)));
        }
    }
    let shown = crate::bots::bot_of(&state, bot.clone());
    let request = CreateSessionRequest {
        model: engine_model(&state, &bot).or_else(|| shown.model.clone()),
        approval_mode: Some(shown.approval_mode),
        ..Default::default()
    };
    let (choice, approval_mode) = crate::projects::new_session_choices(&state, &request).await?;
    let folder = std::path::PathBuf::from(&bot.folder);
    std::fs::create_dir_all(&folder).map_err(|e| {
        ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("cannot use {}: {e}", folder.display()),
        )
    })?;
    let session_id = db::new_id(&state.db)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    db::bots::add_bot_chat(
        &state.db,
        &bot.id,
        &session_id,
        &bot.folder,
        &bot.name,
        Some((
            choice.provider.as_str(),
            choice.model.as_str(),
            choice.effort.as_str(),
        )),
        services::projects::now_ms(),
    )
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))?;
    let session = services::projects::get_session(&state.db, &session_id).await?;
    let tools = bot_tools(&state, &session_id, &bot, &folder).await;
    let session =
        crate::projects::start_session(&state, session, tools, &choice, approval_mode).await?;
    crate::toolsets::restore(&state, &session.id).await;
    let session = crate::projects::in_default_work_mode(&state, session).await?;
    Ok(Json(live(&state, session)))
}

/// Brings the bot's chat in line after the bot was edited: the chat moves
/// to the bot's folder and takes its model, and a chat that is not running
/// is closed so it opens again with the new persona. A running chat takes
/// the persona and folder once it opens again.
pub(crate) async fn follow_bot(state: &AppState, before: &BotRow, after: &BotRow) {
    let Some(session_id) = after.session_id.as_deref() else {
        return;
    };
    if before.folder != after.folder {
        if let Err(err) = db::bots::move_bot_chat(&state.db, session_id, &after.folder).await {
            tracing::warn!(%err, %session_id, "cannot move the bot's chat");
        }
    }
    // A bot moved off a CLI engine with no model of its own takes the
    // default one.
    let wanted = engine_model(state, after)
        .or_else(|| crate::bots::bot_of(state, after.clone()).model)
        .or_else(|| {
            (before.engine != after.engine)
                .then(|| state.agent.providers().catalog().default)
                .flatten()
        });
    if let Some(model) = wanted {
        let changed = before.engine != after.engine
            || (
                &before.model_provider,
                &before.model_name,
                &before.model_effort,
            ) != (
                &after.model_provider,
                &after.model_name,
                &after.model_effort,
            );
        if changed {
            if let Err(err) =
                services::projects::set_session_model(&state.db, session_id, &model).await
            {
                tracing::warn!(%err, %session_id, "cannot change the bot chat's model");
            }
        }
    }
    if state.agent.is_open(session_id) && !state.agent.is_running(session_id) {
        state.agent.close_session(session_id);
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::Mutex, time::Duration};

    use agent::{
        model::{ModelClient, ModelError, ModelEvent, ModelRequest},
        Agent,
    };
    use reqwest::Method;
    use serde_json::{json, Value};
    use services::{log::SessionLog, EventService};
    use tokio::sync::mpsc;

    use super::*;
    use api_types::SessionEvent;

    /// Records each request's system prompt and replies "ok".
    #[derive(Default)]
    struct RecordingModel(Mutex<Vec<String>>);

    impl RecordingModel {
        fn last(&self) -> String {
            self.0.lock().unwrap().last().cloned().unwrap()
        }
    }

    impl ModelClient for RecordingModel {
        fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            self.0
                .lock()
                .unwrap()
                .push(request.system.unwrap_or_default());
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("ok".into()))).await;
            });
            rx
        }
    }

    async fn start(model: Arc<RecordingModel>) -> (String, Arc<AppState>) {
        crate::test_support::chat_data_dir();
        // Each test keeps its own log, since tests run side by side.
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let logs =
            std::env::temp_dir().join(format!("ig-bot-chat-logs-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&logs);
        let events = EventService::with_log(Arc::new(SessionLog::open(logs).unwrap()));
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
            .nest(
                "/api",
                crate::projects::router()
                    .merge(crate::bots::router())
                    .merge(crate::bot_memory::router())
                    .merge(router()),
            )
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api"), state)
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

    /// Sends `text` in `id` and waits until the model has seen `count`
    /// requests and the turn is over.
    async fn say(state: &AppState, model: &RecordingModel, id: &str, text: &str, count: usize) {
        crate::routes::handle_client_message(
            state,
            &json!({ "type": "send_message", "session_id": id, "text": text }).to_string(),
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

    #[tokio::test]
    async fn a_bot_chats_in_its_folder_with_its_persona_and_keeps_its_transcript() {
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start(model.clone()).await;
        let folder = std::env::temp_dir().join(format!("ig-bot-chat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (status, bot) = send(
            Method::POST,
            &format!("{api}/bots"),
            json!({
                "name": "Ada",
                "persona": "Answer like a ship's navigator.",
                "folder": folder,
                "approval_mode": "auto_edit",
            }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::CREATED, "{bot}");
        let bot_id = bot["id"].as_str().unwrap().to_string();

        let (status, session) = send(
            Method::POST,
            &format!("{api}/bots/{bot_id}/chat"),
            json!({}),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK, "{session}");
        let id = session["id"].as_str().unwrap().to_string();
        assert_eq!(session["kind"], "chat");
        assert_eq!(session["title"], "Ada");
        assert_eq!(session["approval_mode"], "auto_edit");
        assert_eq!(session["folder"], folder.display().to_string());
        assert!(folder.is_dir());

        // The roster ties the chat to the bot, and opening it again reuses it.
        let (_, shown) = send(Method::GET, &format!("{api}/bots/{bot_id}"), Value::Null).await;
        assert_eq!(shown["session_id"], id.as_str());
        let (_, again) = send(
            Method::POST,
            &format!("{api}/bots/{bot_id}/chat"),
            json!({}),
        )
        .await;
        assert_eq!(again["id"], id.as_str());

        say(&state, &model, &id, "where are we?", 1).await;
        let system = model.last();
        assert!(system.contains("You are Ada."), "{system}");
        assert!(system.contains("skill_save"), "{system}");
        assert!(system.contains("ship's navigator"), "{system}");

        // The transcript is kept with the session.
        let (_, events) = send(
            Method::GET,
            &format!("{api}/sessions/{id}/events"),
            Value::Null,
        )
        .await;
        assert!(events.to_string().contains("where are we?"), "{events}");

        // An edited persona and approval mode reach the chat.
        let (status, _) = send(
            Method::PUT,
            &format!("{api}/bots/{bot_id}"),
            json!({ "name": "Ada", "persona": "Answer in rhyme.", "approval_mode": "ask" }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK);
        let (_, session) = send(
            Method::POST,
            &format!("{api}/bots/{bot_id}/chat"),
            json!({}),
        )
        .await;
        assert_eq!(session["approval_mode"], "ask");
        say(&state, &model, &id, "and now?", 2).await;
        assert!(model.last().contains("Answer in rhyme."));
        assert!(!model.last().contains("navigator"));

        // A bot that no longer exists has no chat to open.
        let (status, _) = send(Method::POST, &format!("{api}/bots/nope/chat"), json!({})).await;
        assert_eq!(status, reqwest::StatusCode::NOT_FOUND);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[tokio::test]
    async fn a_bot_shows_what_it_learned_and_its_sessions_can_be_searched() {
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start(model.clone()).await;
        let folder = std::env::temp_dir().join(format!("ig-bot-memory-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (_, bot) = send(
            Method::POST,
            &format!("{api}/bots"),
            json!({ "name": "Ada", "folder": folder }),
        )
        .await;
        let bot_id = bot["id"].as_str().unwrap().to_string();
        let (_, session) = send(
            Method::POST,
            &format!("{api}/bots/{bot_id}/chat"),
            json!({}),
        )
        .await;
        let id = session["id"].as_str().unwrap().to_string();
        say(&state, &model, &id, "the release train leaves at noon", 1).await;

        // Only what the bot's own sessions saved is the bot's.
        let now = services::projects::now_ms();
        let learned = services::agent_memory::save(&state.db, "Likes Rust", Some(&id), now)
            .await
            .unwrap();
        let other = services::agent_memory::save(&state.db, "Elsewhere", Some("other"), now)
            .await
            .unwrap();
        services::agent_memory::save(&state.db, "Added by hand", None, now)
            .await
            .unwrap();
        let memory_url = format!("{api}/bots/{bot_id}/memory");
        let (status, memory) = send(Method::GET, &memory_url, Value::Null).await;
        assert_eq!(status, reqwest::StatusCode::OK, "{memory}");
        assert_eq!(memory["profile"], "");
        let texts: Vec<&str> = memory["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["text"].as_str().unwrap())
            .collect();
        assert_eq!(texts, ["Likes Rust"]);

        // The profile is saved and the bot is told it from its next turn.
        let (status, saved) = send(
            Method::PUT,
            &format!("{api}/bots/{bot_id}/profile"),
            json!({ "profile": "  Prefers short answers.  " }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK, "{saved}");
        assert_eq!(saved["profile"], "Prefers short answers.");
        say(&state, &model, &id, "and now?", 2).await;
        assert!(
            model.last().contains("Prefers short answers."),
            "{}",
            model.last()
        );
        let (status, refused) = send(
            Method::PUT,
            &format!("{api}/bots/{bot_id}/profile"),
            json!({ "profile": "x".repeat(crate::bot_memory::MAX_PROFILE + 1) }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(refused["code"], "bot_profile_too_long", "{refused}");

        // Its entries are edited and deleted; another session's are not its.
        let (status, edited) = send(
            Method::PUT,
            &format!("{memory_url}/{}", learned.id),
            json!({ "text": "Likes Rust and Go" }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK, "{edited}");
        assert_eq!(edited["text"], "Likes Rust and Go");
        let (status, refused) = send(
            Method::DELETE,
            &format!("{memory_url}/{}", other.id),
            Value::Null,
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::NOT_FOUND);
        assert_eq!(refused["code"], "bot_memory_not_found", "{refused}");
        let (status, _) = send(
            Method::DELETE,
            &format!("{memory_url}/{}", learned.id),
            Value::Null,
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::NO_CONTENT);
        let (_, memory) = send(Method::GET, &memory_url, Value::Null).await;
        assert_eq!(memory["entries"], json!([]));

        // What was said in the bot's chat is found by its words.
        let search = |q: &str| format!("{api}/bots/{bot_id}/sessions/search?q={q}");
        let (status, found) = send(Method::GET, &search("release%20train"), Value::Null).await;
        assert_eq!(status, reqwest::StatusCode::OK, "{found}");
        assert_eq!(found.as_array().unwrap().len(), 1, "{found}");
        assert_eq!(found[0]["session_id"], id.as_str());
        assert_eq!(found[0]["path"], format!("/chats/{id}"));
        let (_, none) = send(Method::GET, &search("submarine"), Value::Null).await;
        assert_eq!(none, json!([]));
        let (status, _) = send(Method::GET, &format!("{api}/bots/nope/memory"), Value::Null).await;
        assert_eq!(status, reqwest::StatusCode::NOT_FOUND);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_bot_without_a_persona_is_still_told_its_name() {
        let mut bot = BotRow {
            id: "b".into(),
            name: "Ada".into(),
            persona: "  ".into(),
            model_provider: None,
            model_name: None,
            model_effort: None,
            folder: "/tmp/b".into(),
            approval_mode: "ask".into(),
            engine: "ingenious".into(),
            connected_apps: String::new(),
            session_id: None,
            created_at: 0,
            updated_at: 0,
            computer: "container".into(),
            computer_image: None,
        };
        assert!(instructions(&bot).starts_with("You are Ada, a teammate"));
        bot.persona = "Be brief.".into();
        assert_eq!(instructions(&bot), "You are Ada.\n\nBe brief.");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_bot_on_a_custom_cli_engine_replies_with_what_the_cli_prints() {
        use std::os::unix::fs::PermissionsExt;
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start(model.clone()).await;
        let folder = std::env::temp_dir().join(format!("ig-bot-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let cli = folder.join("fake-agent");
        std::fs::write(&cli, "#!/bin/sh\nprintf 'cli saw: '; tail -n 1\n").unwrap();
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();

        // A custom engine needs its full path.
        let (status, _) = send(
            Method::POST,
            &format!("{api}/bots"),
            json!({ "name": "Cli", "folder": folder, "engine": "custom" }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::BAD_REQUEST);
        // It runs on this computer, so the bot must be allowed there (#532).
        let (status, refused) = send(
            Method::POST,
            &format!("{api}/bots"),
            json!({ "name": "Cli", "folder": folder, "engine": format!("custom:{}", cli.display()) }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::BAD_REQUEST);
        assert!(refused.to_string().contains("CLI engine"), "{refused}");
        let (status, bot) = send(
            Method::POST,
            &format!("{api}/bots"),
            json!({
                "name": "Cli",
                "folder": folder,
                "engine": format!("custom:{}", cli.display()),
                "computer": "host",
                "host_ok": true,
            }),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::CREATED, "{bot}");
        let bot_id = bot["id"].as_str().unwrap().to_string();
        let (status, session) = send(
            Method::POST,
            &format!("{api}/bots/{bot_id}/chat"),
            json!({}),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK, "{session}");
        let id = session["id"].as_str().unwrap().to_string();
        // The engine is not offered in model pickers.
        assert!(state
            .agent
            .providers()
            .catalog()
            .providers
            .iter()
            .all(|p| !p.id.starts_with("bot-engine-")));

        let mut events = state.events.subscribe();
        crate::routes::handle_client_message(
            &state,
            &json!({ "type": "send_message", "session_id": id, "text": "hello cli" }).to_string(),
        )
        .await;
        let mut reply = None;
        let wait = tokio::time::timeout(Duration::from_secs(10), async {
            while let Ok(envelope) = events.recv().await {
                match envelope.event {
                    SessionEvent::AssistantMessage { content, .. } => {
                        reply = Some(Value::Array(content).to_string());
                    }
                    SessionEvent::TurnEnded { .. } => break,
                    _ => {}
                }
            }
        })
        .await;
        assert!(wait.is_ok(), "the turn did not end");
        let reply = reply.expect("the CLI replied");
        assert!(reply.contains("cli saw: hello cli"), "{reply}");
        assert!(
            model.0.lock().unwrap().is_empty(),
            "the CLI, not the model, answered"
        );
        std::fs::remove_dir_all(&folder).ok();
    }
}
