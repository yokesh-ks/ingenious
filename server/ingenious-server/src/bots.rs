//! Bots (PRD 2.0 §9, #518): the roster of local-first AI teammates. Each
//! bot keeps a persona, a model, a workspace folder, an approval mode, an
//! engine and the apps it may use, and the roster shows what it is doing.

use std::{path::PathBuf, sync::Arc};

use api_types::{ApprovalMode, Bot, BotEngine, ReasoningEffort, SaveBot, SessionModel};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use db::bots::{BotFields, BotRow};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/bots", get(list_bots).post(create_bot))
        .route("/bots/engines", get(list_engines))
        .route("/bots/{id}", get(get_bot).put(edit_bot).delete(remove_bot))
}

/// The engine every bot can run on: Ingenious's own agent.
pub const DEFAULT_ENGINE: &str = "ingenious";

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn bad_request(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text.into())
}

fn not_found() -> ApiFailure {
    ApiFailure::new(StatusCode::NOT_FOUND, "no such bot".to_owned())
}

/// The engine id of a custom binary, chosen with its path (#520).
pub const CUSTOM_ENGINE: &str = "custom";

/// The engines a bot can run on: Ingenious's own agent, each CLI agent
/// Ingenious knows (available when installed), and a custom binary.
pub fn engines() -> Vec<BotEngine> {
    let mut all = vec![BotEngine {
        id: DEFAULT_ENGINE.into(),
        name: "Ingenious".into(),
        available: true,
    }];
    for cli in agent::cli_engine::KNOWN {
        all.push(BotEngine {
            id: cli.id.into(),
            name: cli.name.into(),
            available: agent::cli_engine::find(cli.program).is_some(),
        });
    }
    all.push(BotEngine {
        id: CUSTOM_ENGINE.into(),
        name: "Custom binary".into(),
        available: true,
    });
    all
}

/// Checks a saved engine: a listed one, or `custom:` and a full path.
fn check_engine(engine: &str) -> Result<(), ApiFailure> {
    if let Some(path) = engine.strip_prefix(agent::cli_engine::CUSTOM_PREFIX) {
        let path = std::path::Path::new(path.trim());
        if path.as_os_str().is_empty() || !path.is_absolute() {
            return Err(bad_request("give the custom binary's full path"));
        }
        return Ok(());
    }
    if engine == CUSTOM_ENGINE {
        return Err(bad_request("give the custom binary's full path"));
    }
    if !engines().iter().any(|e| e.id == engine) {
        return Err(bad_request(format!("unknown engine {engine:?}")));
    }
    Ok(())
}

/// What a bot is doing, as a DotMatrix state.
fn state_of(state: &AppState, row: &BotRow) -> &'static str {
    match row.session_id.as_deref() {
        Some(id) if state.agent.is_awaiting_approval(id) => "waiting",
        Some(id) if state.agent.is_running(id) => "thinking",
        _ => "idle",
    }
}

pub(crate) fn bot_of(state: &AppState, row: BotRow) -> Bot {
    let model = match (&row.model_provider, &row.model_name) {
        (Some(provider), Some(model)) => Some(SessionModel {
            provider: provider.clone(),
            model: model.clone(),
            effort: row
                .model_effort
                .as_deref()
                .and_then(|e| e.parse().ok())
                .unwrap_or_default(),
        }),
        _ => None,
    };
    Bot {
        state: state_of(state, &row).into(),
        approval_mode: row.approval_mode.parse().unwrap_or(ApprovalMode::Ask),
        connected_apps: row
            .connected_apps
            .split(',')
            .filter(|a| !a.is_empty())
            .map(str::to_owned)
            .collect(),
        id: row.id,
        name: row.name,
        persona: row.persona,
        model,
        folder: row.folder,
        engine: row.engine,
        session_id: row.session_id,
        created_at: row.created_at,
        updated_at: row.updated_at,
        computer: row.computer,
        computer_image: row.computer_image,
    }
}

pub(crate) async fn found(state: &AppState, id: &str) -> Result<BotRow, ApiFailure> {
    db::bots::bot(&state.db, id)
        .await
        .map_err(internal)?
        .ok_or_else(not_found)
}

/// The bot's fields checked and tidied: a name, a known engine, an
/// absolute folder, and app ids without repeats.
struct Checked {
    name: String,
    persona: String,
    model: Option<SessionModel>,
    folder: Option<PathBuf>,
    approval_mode: ApprovalMode,
    engine: String,
    apps: String,
    computer: Option<String>,
    computer_image: Option<String>,
    host_ok: bool,
}

fn check(body: SaveBot) -> Result<Checked, ApiFailure> {
    let name = body.name.trim().to_owned();
    if name.is_empty() {
        return Err(bad_request("give the bot a name"));
    }
    if name.chars().count() > 60 {
        return Err(bad_request("keep the bot's name to 60 characters"));
    }
    let engine = body
        .engine
        .map(|e| e.trim().to_owned())
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| DEFAULT_ENGINE.to_owned());
    check_engine(&engine)?;
    let folder = body
        .folder
        .map(|f| f.trim().to_owned())
        .filter(|f| !f.is_empty())
        .map(PathBuf::from);
    if folder.as_ref().is_some_and(|f| !f.is_absolute()) {
        return Err(bad_request("the bot's folder must be a full path"));
    }
    if let Some(model) = &body.model {
        if model.provider.trim().is_empty() || model.model.trim().is_empty() {
            return Err(bad_request("choose a provider and a model, or neither"));
        }
    }
    let mut apps: Vec<String> = Vec::new();
    for app in body.connected_apps {
        let app = app.trim().to_lowercase();
        if app.is_empty() || app.contains(',') {
            return Err(bad_request(format!("{app:?} is not an app id")));
        }
        if !apps.contains(&app) {
            apps.push(app);
        }
    }
    Ok(Checked {
        name,
        persona: body.persona.trim().to_owned(),
        model: body.model,
        folder,
        approval_mode: body.approval_mode,
        engine,
        apps: apps.join(","),
        computer: body.computer,
        computer_image: body.computer_image,
        host_ok: body.host_ok,
    })
}

/// The computer `checked` asks for, from what bot `before` had.
fn computer(
    checked: &Checked,
    before: Option<&BotRow>,
) -> Result<crate::bot_computer::Computer, ApiFailure> {
    crate::bot_computer::choose(
        checked.computer.as_deref(),
        checked.computer_image.as_deref(),
        checked.host_ok,
        &checked.engine,
        before,
    )
}

fn fields<'a>(
    checked: &'a Checked,
    folder: &'a str,
    computer: &'a crate::bot_computer::Computer,
) -> BotFields<'a> {
    BotFields {
        name: &checked.name,
        persona: &checked.persona,
        model: checked
            .model
            .as_ref()
            .map(|m| (m.provider.as_str(), m.model.as_str(), effort_name(m.effort))),
        folder,
        approval_mode: checked.approval_mode.as_str(),
        engine: &checked.engine,
        connected_apps: &checked.apps,
        computer: &computer.kind,
        computer_image: computer.image.as_deref(),
    }
}

fn effort_name(effort: ReasoningEffort) -> &'static str {
    effort.as_str()
}

/// Makes the bot's folder, so its sessions can start in it.
fn make_folder(folder: &std::path::Path) -> Result<(), ApiFailure> {
    std::fs::create_dir_all(folder)
        .map_err(|e| bad_request(format!("cannot use {}: {e}", folder.display())))
}

/// `GET /api/bots/engines`.
async fn list_engines() -> Json<Vec<BotEngine>> {
    Json(engines())
}

/// `GET /api/bots`: the roster, by name.
async fn list_bots(State(state): State<Arc<AppState>>) -> Result<Json<Vec<Bot>>, ApiFailure> {
    let rows = db::bots::bots(&state.db).await.map_err(internal)?;
    Ok(Json(
        rows.into_iter().map(|row| bot_of(&state, row)).collect(),
    ))
}

/// `GET /api/bots/{id}`.
async fn get_bot(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Bot>, ApiFailure> {
    let row = found(&state, &id).await?;
    Ok(Json(bot_of(&state, row)))
}

/// `POST /api/bots`: adds a bot, with a folder of its own in the data
/// folder unless one is given.
async fn create_bot(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveBot>,
) -> Result<(StatusCode, Json<Bot>), ApiFailure> {
    let checked = check(body)?;
    let computer = computer(&checked, None)?;
    let id = uuid_like();
    let folder = checked
        .folder
        .clone()
        .unwrap_or_else(|| utils::data_dir().join("bots").join(&id));
    make_folder(&folder)?;
    let folder = folder.display().to_string();
    let now = services::projects::now_ms();
    db::bots::add_bot(&state.db, &id, &fields(&checked, &folder, &computer), now)
        .await
        .map_err(internal)?;
    let row = found(&state, &id).await?;
    Ok((StatusCode::CREATED, Json(bot_of(&state, row))))
}

/// `PUT /api/bots/{id}`: replaces the bot's fields; an empty folder keeps
/// the one it has.
async fn edit_bot(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveBot>,
) -> Result<Json<Bot>, ApiFailure> {
    let row = found(&state, &id).await?;
    let checked = check(body)?;
    let computer = computer(&checked, Some(&row))?;
    crate::security_bot::check_edit(&state, &id, checked.approval_mode).await?;
    let folder = match &checked.folder {
        Some(folder) => {
            make_folder(folder)?;
            folder.display().to_string()
        }
        None => row.folder.clone(),
    };
    let now = services::projects::now_ms();
    db::bots::update_bot(&state.db, &id, &fields(&checked, &folder, &computer), now)
        .await
        .map_err(internal)?;
    if let Some(session) = row.session_id.as_deref() {
        // The bot's chat follows its new approval mode.
        state
            .agent
            .set_approval_mode(session, checked.approval_mode);
        if let Err(err) =
            services::projects::set_approval_mode(&state.db, session, checked.approval_mode).await
        {
            tracing::warn!(%err, %session, "cannot change the bot chat's approval mode");
        }
    }
    let edited = found(&state, &id).await?;
    crate::bot_chat::follow_bot(&state, &row, &edited).await;
    crate::bot_computer::follow(&state, &row, &edited).await;
    Ok(Json(bot_of(&state, edited)))
}

/// `DELETE /api/bots/{id}`: takes the bot off the roster. Its folder and
/// past chats are kept.
async fn remove_bot(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    if !db::bots::remove_bot(&state.db, &id)
        .await
        .map_err(internal)?
    {
        return Err(not_found());
    }
    crate::bot_routines::forget_bot(&state, &id).await;
    crate::gateways::forget_bot(&state, &id).await;
    Ok(StatusCode::NO_CONTENT)
}

/// A random id in the store's usual shape: 32 lowercase hex digits.
pub(crate) fn uuid_like() -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .expect("the system's random source works");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{body::Body, http::Request};
    use serde_json::{json, Value};
    use services::EventService;
    use tower::ServiceExt;

    async fn app() -> (Router, Arc<AppState>) {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        (
            Router::new()
                .nest("/api", router())
                .with_state(state.clone()),
            state,
        )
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

    #[tokio::test]
    async fn a_bot_works_in_a_container_until_allowed_onto_this_computer() {
        let (app, state) = app().await;
        let app = app.merge(
            Router::new()
                .nest("/api", crate::bot_computer::router())
                .with_state(state.clone()),
        );
        let (status, computers) = call(&app, "GET", "/api/bots/computers", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            computers["default_image"],
            crate::bot_computer::DEFAULT_IMAGE
        );
        assert_eq!(computers["idle_minutes"], 30);

        let (_, made) = call(&app, "POST", "/api/bots", Some(json!({"name": "Ada"}))).await;
        assert_eq!(made["computer"], "container");
        let id = made["id"].as_str().unwrap().to_owned();
        let session = "bot-session";
        db::bots::set_bot_session(&state.db, &id, Some(session))
            .await
            .unwrap();
        let backend = crate::execution::session_backend(&state, session).await;
        assert_eq!(
            backend.map(|b| b.image).as_deref(),
            Some(crate::bot_computer::DEFAULT_IMAGE)
        );

        // This computer needs the person to accept the warning.
        let (status, refused) = call(
            &app,
            "PUT",
            &format!("/api/bots/{id}"),
            Some(json!({"name": "Ada", "computer": "host"})),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(refused["code"], "bot_host_needs_consent", "{refused}");
        let (_, moved) = call(
            &app,
            "PUT",
            &format!("/api/bots/{id}"),
            Some(json!({"name": "Ada", "computer": "host", "host_ok": true})),
        )
        .await;
        assert_eq!(moved["computer"], "host");
        assert!(crate::execution::session_backend(&state, session)
            .await
            .is_none());
        // Editing other fields keeps it there.
        let (_, kept) = call(
            &app,
            "PUT",
            &format!("/api/bots/{id}"),
            Some(json!({"name": "Ada Lovelace"})),
        )
        .await;
        assert_eq!(kept["computer"], "host");

        let (_, back) = call(
            &app,
            "PUT",
            &format!("/api/bots/{id}"),
            Some(json!({"name": "Ada", "computer": "container", "computer_image": "rust:1.85"})),
        )
        .await;
        assert_eq!(
            (&back["computer"], &back["computer_image"]),
            (&json!("container"), &json!("rust:1.85"))
        );
        let backend = crate::execution::session_backend(&state, session).await;
        assert_eq!(backend.map(|b| b.image).as_deref(), Some("rust:1.85"));
    }

    #[tokio::test]
    async fn bots_are_created_edited_and_deleted_with_their_fields() {
        let (app, _) = app().await;
        let (_, engines) = call(&app, "GET", "/api/bots/engines", None).await;
        assert_eq!(engines[0]["id"], DEFAULT_ENGINE);

        for bad in [
            json!({"name": "  "}),
            json!({"name": "a", "engine": "nope"}),
            json!({"name": "a", "folder": "relative/path"}),
            json!({"name": "a", "model": {"provider": "", "model": "m", "effort": "medium"}}),
        ] {
            let (status, _) = call(&app, "POST", "/api/bots", Some(bad)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }

        let (status, made) = call(
            &app,
            "POST",
            "/api/bots",
            Some(json!({
                "name": " Scout ",
                "persona": "Finds things.",
                "model": {"provider": "anthropic", "model": "m1", "effort": "high"},
                "approval_mode": "auto_edit",
                "connected_apps": ["GitHub", "github", "slack"],
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        let made: Bot = serde_json::from_value(made).unwrap();
        assert_eq!(made.name, "Scout");
        assert_eq!(made.engine, DEFAULT_ENGINE);
        assert_eq!(made.approval_mode, ApprovalMode::AutoEdit);
        assert_eq!(made.connected_apps, ["github", "slack"]);
        assert_eq!(made.model.as_ref().unwrap().effort, ReasoningEffort::High);
        assert_eq!(made.state, "idle");
        // A bot gets a folder of its own in the data folder.
        assert!(std::path::Path::new(&made.folder).is_dir());
        assert!(made.folder.ends_with(&made.id));

        let elsewhere = std::env::temp_dir().join(format!("ig-bot-{}", std::process::id()));
        let (status, edited) = call(
            &app,
            "PUT",
            &format!("/api/bots/{}", made.id),
            Some(json!({"name": "Scout", "folder": elsewhere.display().to_string()})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{edited}");
        let edited: Bot = serde_json::from_value(edited).unwrap();
        assert_eq!(edited.folder, elsewhere.display().to_string());
        assert!(elsewhere.is_dir());
        assert_eq!((edited.model, edited.persona.as_str()), (None, ""));
        assert_eq!(edited.approval_mode, ApprovalMode::Ask);

        // An empty folder keeps the one the bot has.
        let (_, kept) = call(
            &app,
            "PUT",
            &format!("/api/bots/{}", made.id),
            Some(json!({"name": "Scout", "folder": ""})),
        )
        .await;
        assert_eq!(kept["folder"], elsewhere.display().to_string());

        let (_, roster) = call(&app, "GET", "/api/bots", None).await;
        assert_eq!(roster.as_array().unwrap().len(), 1);
        let (status, _) = call(&app, "DELETE", &format!("/api/bots/{}", made.id), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = call(&app, "GET", &format!("/api/bots/{}", made.id), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = call(&app, "DELETE", &format!("/api/bots/{}", made.id), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        std::fs::remove_dir_all(elsewhere).ok();
    }
}
