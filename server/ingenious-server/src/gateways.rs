//! The messaging gateway (PRD 2.0 §9, #527, #529): one local service that
//! bridges bots to messaging platforms: Telegram, Discord, Slack and email.
//!
//! A gateway is a platform account, such as a Telegram bot token, whose
//! messages go to one bot. While it is switched on, the server reads its
//! new messages and answers each in a session of the bot's: one session per
//! platform chat, so a conversation carries on where it left off. Messages
//! go through the agent just as typed in the app, so its slash commands
//! (`/init`, `/review`) work the same; the gateway adds `/new` to start a
//! fresh conversation, `/stop` to stop a reply, and `/help`. Tokens and
//! passwords are kept in the secret store and never sent back.
//!
//! Only paired people are answered (#528). In `pairing` mode an unknown
//! sender is given a code instead of a reply; the owner approves that code
//! on the gateway page, and from then on the sender is paired. In
//! `allowlist` mode unknown senders are refused without a code. Paired
//! senders are listed on the gateway page and can be removed.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use api_types::{
    CreateSessionRequest, Gateway, GatewayChat, GatewayPairing, GatewaySender, SaveGateway,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get},
    Json, Router,
};
use db::{
    bots::BotRow,
    gateways::{GatewayFields, GatewayRow, PairingRow},
};
use tokio::{sync::mpsc, task::AbortHandle};

use crate::gateway_platforms::{self, Event, Incoming, Link};
use crate::{projects::ApiFailure, state::AppState};

pub use crate::gateway_platforms::PLATFORMS;
/// Who may message a gateway's bot.
pub const ACCESS: &[&str] = &["pairing", "allowlist"];
/// How long a pairing code can be approved.
const PAIRING_MS: i64 = 60 * 60 * 1000;
/// The most pairing codes waiting at once; past it unknown senders are told
/// to try later, so strangers cannot fill the list.
const MAX_PAIRINGS: usize = 20;
/// How long to wait after a platform could not be reached.
const RETRY: Duration = Duration::from_secs(10);

/// What a bot is told when it answers through a gateway.
pub const GATEWAY_HINT: &str = "You are answering in a messaging app, through Ingenious's \
     gateway. Reply in plain text without Markdown tables, and keep replies short enough to \
     read on a phone.";

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/gateways", get(list).post(create))
        .route("/gateways/{id}", get(read).put(edit).delete(remove))
        .route("/gateways/{id}/chats", get(chats))
        .route("/gateways/{id}/chats/{chat}", delete(forget_chat))
        .route("/gateways/{id}/senders", get(senders))
        .route("/gateways/{id}/senders/{sender}", delete(remove_sender))
        .route("/gateways/{id}/pairings", get(pairings))
        .route(
            "/gateways/{id}/pairings/{code}",
            axum::routing::post(approve).delete(decline),
        )
}

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn bad_request(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text)
}

fn not_found() -> ApiFailure {
    ApiFailure::new(StatusCode::NOT_FOUND, "no such gateway")
}

/// The secret a gateway's token is kept under.
fn token_name(id: &str) -> String {
    format!("gateway-token:{id}")
}

/// The secret a Slack gateway's app-level token, or a WhatsApp app's
/// secret, is kept under.
pub(crate) fn app_token_name(id: &str) -> String {
    format!("gateway-app-token:{id}")
}

/// The reading tasks running, by gateway.
fn running() -> &'static Mutex<HashMap<String, AbortHandle>> {
    static RUNNING: OnceLock<Mutex<HashMap<String, AbortHandle>>> = OnceLock::new();
    RUNNING.get_or_init(Default::default)
}

/// The chats a reply is being written for now, as `gateway chat`.
fn busy() -> &'static Mutex<HashSet<String>> {
    static BUSY: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    BUSY.get_or_init(Default::default)
}

fn gateway_of(row: GatewayRow) -> Gateway {
    let settings = settings_of(&row);
    Gateway {
        id: row.id,
        platform: row.platform,
        name: row.name,
        bot_id: row.bot_id,
        enabled: row.enabled,
        account: row.account,
        status: row.status,
        created_at: row.created_at,
        settings,
        access: row.access,
    }
}

async fn found(state: &AppState, id: &str) -> Result<GatewayRow, ApiFailure> {
    db::gateways::get(&state.db, id)
        .await
        .map_err(internal)?
        .ok_or_else(not_found)
}

async fn secret(state: &AppState, name: &str) -> Result<Option<String>, String> {
    match &state.settings.secrets {
        Some(store) => store.get(name).await,
        None => Ok(None),
    }
}

fn settings_of(row: &GatewayRow) -> BTreeMap<String, String> {
    serde_json::from_str(&row.settings).unwrap_or_default()
}

/// Gateway `row`'s way into its platform, with its secrets.
async fn link(state: &AppState, row: &GatewayRow) -> Result<Link, String> {
    let token = secret(state, &token_name(&row.id))
        .await?
        .ok_or("its token is missing")?;
    let app_token = secret(state, &app_token_name(&row.id)).await?;
    Ok(Link {
        gateway: row.id.clone(),
        platform: row.platform.clone(),
        api_base: row.api_base.clone(),
        token,
        app_token,
        settings: settings_of(row),
    })
}

async fn list(State(state): State<Arc<AppState>>) -> Result<Json<Vec<Gateway>>, ApiFailure> {
    let rows = db::gateways::list(&state.db).await.map_err(internal)?;
    Ok(Json(rows.into_iter().map(gateway_of).collect()))
}

async fn read(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Gateway>, ApiFailure> {
    Ok(Json(gateway_of(found(&state, &id).await?)))
}

/// Checks a gateway's name, access and bot.
async fn check(state: &AppState, body: &SaveGateway) -> Result<(), ApiFailure> {
    if body.name.trim().is_empty() {
        return Err(bad_request("give the gateway a name"));
    }
    if let Some(access) = &body.access {
        if !ACCESS.contains(&access.as_str()) {
            return Err(bad_request("access is pairing or allowlist"));
        }
    }
    crate::bots::found(state, &body.bot_id).await?;
    Ok(())
}

/// A given token, trimmed; an empty one is a mistake.
fn given(token: Option<&str>, platform: &str) -> Result<Option<String>, ApiFailure> {
    match token.map(str::trim) {
        Some("") if gateway_platforms::token_optional(platform) => Ok(None),
        Some("") => Err(bad_request(gateway_platforms::token_hint(platform))),
        other => Ok(other.map(str::to_owned)),
    }
}

/// The account `link` reaches, which shows its credentials work.
async fn verify(link: &Link) -> Result<String, ApiFailure> {
    link.account().await.map_err(|e| {
        let platform = gateway_platforms::label(&link.platform);
        bad_request(format!("{platform} did not accept the details: {e}"))
    })
}

/// Whether `platform` has a second secret.
fn keeps_app_token(platform: &str) -> bool {
    matches!(platform, "slack" | "whatsapp")
}

/// Keeps gateway `id`'s new secrets.
async fn keep_secrets(state: &AppState, id: &str, link: &Link) -> Result<(), ApiFailure> {
    let store = state
        .settings
        .secrets
        .as_ref()
        .ok_or_else(|| internal("tokens cannot be stored here"))?;
    store
        .set(&token_name(id), &link.token)
        .await
        .map_err(internal)?;
    if let Some(app_token) = &link.app_token {
        store
            .set(&app_token_name(id), app_token)
            .await
            .map_err(internal)?;
    }
    Ok(())
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveGateway>,
) -> Result<(StatusCode, Json<Gateway>), ApiFailure> {
    let platform = body.platform.as_deref().unwrap_or("telegram");
    if !PLATFORMS.contains(&platform) {
        return Err(bad_request(format!(
            "{platform} is not a platform the gateway knows"
        )));
    }
    check(&state, &body).await?;
    let token = match given(body.token.as_deref(), platform)? {
        Some(token) => token,
        None if gateway_platforms::token_optional(platform) => String::new(),
        None => return Err(bad_request(gateway_platforms::token_hint(platform))),
    };
    let app_token = given(body.app_token.as_deref(), platform)?;
    if app_token.is_none() {
        match platform {
            "slack" => {
                return Err(bad_request(
                    "give the Slack app's app-level token, which starts with xapp-",
                ))
            }
            "whatsapp" => {
                return Err(bad_request(
                    "give the app secret from the Meta app's basic settings",
                ))
            }
            _ => {}
        }
    }
    let mut settings =
        gateway_platforms::clean_settings(platform, body.settings.clone().unwrap_or_default())
            .map_err(bad_request)?;
    if platform == "whatsapp" {
        settings.insert("verify_token".into(), crate::whatsapp::new_verify_token());
    }
    if state.settings.secrets.is_none() {
        return Err(internal("tokens cannot be stored here"));
    }
    let id = crate::bots::uuid_like();
    let link = Link {
        gateway: id.clone(),
        platform: platform.to_owned(),
        api_base: gateway_platforms::api_base(platform),
        token,
        app_token: app_token.filter(|_| keeps_app_token(platform)),
        settings,
    };
    let account = verify(&link).await?;
    keep_secrets(&state, &id, &link).await?;
    let settings = serde_json::to_string(&link.settings).map_err(internal)?;
    let fields = GatewayFields {
        platform,
        name: body.name.trim(),
        bot_id: &body.bot_id,
        enabled: body.enabled,
        api_base: &link.api_base,
        account: &account,
        access: body.access.as_deref().unwrap_or("pairing"),
        settings: &settings,
    };
    db::gateways::add(&state.db, &id, &fields, services::projects::now_ms())
        .await
        .map_err(internal)?;
    restart(state.clone(), &id);
    Ok((
        StatusCode::CREATED,
        Json(gateway_of(found(&state, &id).await?)),
    ))
}

async fn edit(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveGateway>,
) -> Result<Json<Gateway>, ApiFailure> {
    let before = found(&state, &id).await?;
    check(&state, &body).await?;
    let platform = before.platform.as_str();
    let token = given(body.token.as_deref(), platform)?;
    let app_token =
        given(body.app_token.as_deref(), platform)?.filter(|_| keeps_app_token(platform));
    let old_settings = settings_of(&before);
    let settings = match body.settings.clone() {
        Some(settings) => {
            let mut settings =
                gateway_platforms::clean_settings(platform, settings).map_err(bad_request)?;
            if let Some(verify_token) = old_settings.get("verify_token") {
                settings.insert("verify_token".into(), verify_token.clone());
            }
            settings
        }
        None => old_settings.clone(),
    };
    let changed = token.is_some() || app_token.is_some() || settings != old_settings;
    let account = if changed {
        let mut link = link(&state, &before).await.map_err(bad_request)?;
        link.token = token.unwrap_or(link.token);
        link.app_token = app_token.or(link.app_token);
        link.settings = settings.clone();
        let account = verify(&link).await?;
        keep_secrets(&state, &id, &link).await?;
        account
    } else {
        before.account.clone()
    };
    let settings = serde_json::to_string(&settings).map_err(internal)?;
    let fields = GatewayFields {
        platform,
        name: body.name.trim(),
        bot_id: &body.bot_id,
        enabled: body.enabled,
        api_base: &before.api_base,
        account: &account,
        access: body.access.as_deref().unwrap_or(&before.access),
        settings: &settings,
    };
    db::gateways::update(&state.db, &id, &fields, services::projects::now_ms())
        .await
        .map_err(internal)?;
    restart(state.clone(), &id);
    Ok(Json(gateway_of(found(&state, &id).await?)))
}

async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    found(&state, &id).await?;
    forget(&state, &id).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Stops gateway `id`, and removes it with its chats and token.
pub(crate) async fn forget(state: &AppState, id: &str) {
    if let Some(task) = running().lock().unwrap().remove(id) {
        task.abort();
    }
    if let Err(err) = db::gateways::remove(&state.db, id).await {
        tracing::warn!(%err, gateway = %id, "cannot remove the gateway");
    }
    if let Some(store) = &state.settings.secrets {
        let _ = store.remove(&token_name(id)).await;
        let _ = store.remove(&app_token_name(id)).await;
    }
}

/// Removes bot `bot_id`'s gateways, when the bot is removed.
pub(crate) async fn forget_bot(state: &AppState, bot_id: &str) {
    for id in db::gateways::of_bot(&state.db, bot_id)
        .await
        .unwrap_or_default()
    {
        forget(state, &id).await;
    }
}

async fn chats(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<GatewayChat>>, ApiFailure> {
    found(&state, &id).await?;
    let rows = db::gateways::chats(&state.db, &id)
        .await
        .map_err(internal)?;
    Ok(Json(
        rows.into_iter()
            .map(|row| GatewayChat {
                chat: row.chat,
                title: row.title,
                session_id: row.session_id,
                last_at: row.last_at,
            })
            .collect(),
    ))
}

/// Forgets a chat's conversation, so its next message starts a new one.
async fn forget_chat(
    State(state): State<Arc<AppState>>,
    Path((id, chat)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    found(&state, &id).await?;
    db::gateways::forget_chat(&state.db, &id, &chat)
        .await
        .map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn senders(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<GatewaySender>>, ApiFailure> {
    found(&state, &id).await?;
    let rows = db::gateways::senders(&state.db, &id)
        .await
        .map_err(internal)?;
    Ok(Json(
        rows.into_iter()
            .map(|row| GatewaySender {
                sender: row.sender,
                name: row.name,
                paired_at: row.paired_at,
            })
            .collect(),
    ))
}

/// Stops a sender messaging the bot; in pairing mode they can ask again.
async fn remove_sender(
    State(state): State<Arc<AppState>>,
    Path((id, sender)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    found(&state, &id).await?;
    if !db::gateways::remove_sender(&state.db, &id, &sender)
        .await
        .map_err(internal)?
    {
        return Err(ApiFailure::new(StatusCode::NOT_FOUND, "no such sender"));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// The pairing codes that can still be approved.
async fn pairings(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<GatewayPairing>>, ApiFailure> {
    found(&state, &id).await?;
    let since = services::projects::now_ms() - PAIRING_MS;
    let rows = db::gateways::pairings(&state.db, &id, since)
        .await
        .map_err(internal)?;
    Ok(Json(
        rows.into_iter()
            .map(|row| GatewayPairing {
                sender: row.sender,
                name: row.name,
                code: row.code,
                created_at: row.created_at,
            })
            .collect(),
    ))
}

/// Approves pairing code `code`: its sender may message the bot from now
/// on, and is told so.
async fn approve(
    State(state): State<Arc<AppState>>,
    Path((id, code)): Path<(String, String)>,
) -> Result<Json<GatewaySender>, ApiFailure> {
    let gateway = found(&state, &id).await?;
    let now = services::projects::now_ms();
    let pairing = db::gateways::take_pairing(&state.db, &id, code.trim())
        .await
        .map_err(internal)?
        .filter(|p| p.created_at > now - PAIRING_MS)
        .ok_or_else(|| {
            ApiFailure::new(
                StatusCode::NOT_FOUND,
                "no such pairing code, or it is more than an hour old",
            )
        })?;
    db::gateways::add_sender(&state.db, &id, &pairing.sender, &pairing.name, now)
        .await
        .map_err(internal)?;
    if let Ok(link) = link(&state, &gateway).await {
        let bot = bot_name(&state, &gateway).await;
        let text = format!("You're paired with {bot}. Send a message to start.");
        send(&state, &gateway, &link, &pairing.chat, &text, None).await;
    }
    Ok(Json(GatewaySender {
        sender: pairing.sender,
        name: pairing.name,
        paired_at: now,
    }))
}

/// Turns pairing code `code` down; its sender can ask for a new one.
async fn decline(
    State(state): State<Arc<AppState>>,
    Path((id, code)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    found(&state, &id).await?;
    db::gateways::take_pairing(&state.db, &id, code.trim())
        .await
        .map_err(internal)?
        .ok_or_else(|| ApiFailure::new(StatusCode::NOT_FOUND, "no such pairing code"))?;
    Ok(StatusCode::NO_CONTENT)
}

/// The name of gateway `gateway`'s bot.
async fn bot_name(state: &AppState, gateway: &GatewayRow) -> String {
    db::bots::bot(&state.db, &gateway.bot_id)
        .await
        .ok()
        .flatten()
        .map_or_else(|| "this bot".to_owned(), |b| b.name)
}

/// A six-digit pairing code.
fn new_code() -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 4];
    let _ = SystemRandom::new().fill(&mut bytes);
    format!("{:06}", u32::from_le_bytes(bytes) % 1_000_000)
}

/// What an unknown sender is told: a pairing code to have approved, or in
/// allowlist mode that the bot does not answer them.
async fn admit(state: &AppState, gateway: &GatewayRow, message: &Incoming) -> String {
    let bot = bot_name(state, gateway).await;
    if gateway.access == "allowlist" {
        return format!("Sorry, {bot} only answers people its owner has allowed.");
    }
    let now = services::projects::now_ms();
    let since = now - PAIRING_MS;
    let kept = db::gateways::pairing(&state.db, &gateway.id, &message.sender)
        .await
        .ok()
        .flatten()
        .filter(|p| p.created_at > since);
    let code = match kept {
        Some(pairing) => pairing.code,
        None => {
            let waiting = db::gateways::pairings(&state.db, &gateway.id, since)
                .await
                .unwrap_or_default();
            if waiting.len() >= MAX_PAIRINGS {
                return format!("{bot} can't take new people right now. Please try later.");
            }
            let mut code = new_code();
            while waiting.iter().any(|p| p.code == code) {
                code = new_code();
            }
            let pairing = PairingRow {
                sender: message.sender.clone(),
                name: message.sender_name.clone(),
                chat: message.chat.clone(),
                code: code.clone(),
                created_at: now,
            };
            if let Err(err) = db::gateways::set_pairing(&state.db, &gateway.id, &pairing).await {
                tracing::warn!(%err, "cannot keep a pairing code");
            }
            code
        }
    };
    pairing_prompt(&bot, &code)
}

/// What a sender who is not paired yet is told.
pub fn pairing_prompt(bot: &str, code: &str) -> String {
    format!(
        "Hi! {bot} doesn't know you yet. To pair, ask its owner to approve the code {code} in \
         Ingenious, under Bots, Messaging gateways. The code works for an hour."
    )
}

/// Starts reading every gateway that is switched on, when the server
/// starts.
pub fn spawn(state: Arc<AppState>) {
    tokio::spawn(async move {
        for row in db::gateways::list(&state.db).await.unwrap_or_default() {
            if row.enabled {
                restart(state.clone(), &row.id);
            }
        }
    });
}

/// Stops gateway `id`'s reading, and starts it again if it is switched on.
pub(crate) fn restart(state: Arc<AppState>, id: &str) {
    let gateway = id.to_owned();
    let task = tokio::spawn(async move { read_messages(state, gateway).await });
    if let Some(old) = running()
        .lock()
        .unwrap()
        .insert(id.to_owned(), task.abort_handle())
    {
        old.abort();
    }
}

/// Reads gateway `id`'s new messages and answers them, until it is
/// switched off or removed. The platform's listener and the answering run
/// in this one task, so stopping the task stops both.
async fn read_messages(state: Arc<AppState>, id: String) {
    loop {
        let Ok(Some(gateway)) = db::gateways::get(&state.db, &id).await else {
            return;
        };
        if !gateway.enabled {
            return;
        }
        let link = match link(&state, &gateway).await {
            Ok(link) => link,
            Err(err) => {
                let _ = db::gateways::set_status(&state.db, &id, Some(&err)).await;
                return;
            }
        };
        let (events, mut heard) = mpsc::channel(64);
        let listening = link.listen(gateway.last_update, events);
        let answering = async {
            while let Some(event) = heard.recv().await {
                match event {
                    Event::Ready => {
                        let stale = db::gateways::get(&state.db, &id)
                            .await
                            .ok()
                            .flatten()
                            .is_some_and(|g| g.status.is_some());
                        if stale {
                            let _ = db::gateways::set_status(&state.db, &id, None).await;
                        }
                    }
                    Event::Read(last) => {
                        let _ = db::gateways::set_read(&state.db, &id, last).await;
                    }
                    Event::Message(message) => take(&state, &gateway, &link, message).await,
                }
            }
        };
        let (listened, ()) = tokio::join!(listening, answering);
        match listened {
            Ok(()) => tokio::time::sleep(Duration::from_secs(1)).await,
            Err(err) => {
                tracing::warn!(gateway = %id, %err, "gateway");
                let _ = db::gateways::set_status(&state.db, &id, Some(&err)).await;
                tokio::time::sleep(RETRY).await;
            }
        }
    }
}

/// Handles one message: a gateway command is answered at once; anything
/// else is answered by the bot in the background, one reply per chat at a
/// time.
async fn take(state: &Arc<AppState>, gateway: &GatewayRow, link: &Link, message: Incoming) {
    if message.update_id > 0 {
        let _ = db::gateways::set_read(&state.db, &gateway.id, message.update_id).await;
    }
    let key = format!("{} {}", gateway.id, message.chat);
    let paired = db::gateways::is_paired(&state.db, &gateway.id, &message.sender)
        .await
        .unwrap_or(false);
    if !paired {
        let reply = admit(state, gateway, &message).await;
        send(state, gateway, link, &message.chat, &reply, Some(&message)).await;
        return;
    }
    if let Some(reply) = command_reply(state, gateway, &message, &key).await {
        send(state, gateway, link, &message.chat, &reply, Some(&message)).await;
        return;
    }
    if !busy().lock().unwrap().insert(key.clone()) {
        let text = "I'm still answering your last message. Send /stop to stop that reply.";
        send(state, gateway, link, &message.chat, text, Some(&message)).await;
        return;
    }
    let state = state.clone();
    let gateway = gateway.clone();
    let link = link.clone();
    tokio::spawn(async move {
        let reply = match converse(&state, &gateway, &message).await {
            Ok(reply) => reply,
            Err(err) => format!("I couldn't answer that: {err}"),
        };
        busy().lock().unwrap().remove(&key);
        send(
            &state,
            &gateway,
            &link,
            &message.chat,
            &reply,
            Some(&message),
        )
        .await;
    });
}

async fn send(
    state: &AppState,
    gateway: &GatewayRow,
    link: &Link,
    chat: &str,
    text: &str,
    answering: Option<&Incoming>,
) {
    match link.send(chat, text, answering).await {
        // Every message a bot sends outside the app is audited (#533).
        Ok(()) => {
            let target = format!("{}:{chat}", gateway.platform);
            crate::bot_audit::record_sent(state, &gateway.bot_id, target, text).await;
        }
        Err(err) => {
            tracing::warn!(gateway = %gateway.id, %err, "cannot send a reply");
            let _ = db::gateways::set_status(&state.db, &gateway.id, Some(&err)).await;
        }
    }
}

/// The command `text` is and what follows it, with a Telegram bot name
/// (`/new@ada_bot`) left off; `None` when it is not a command.
pub fn command(text: &str) -> Option<(String, &str)> {
    let text = text.trim();
    let rest = text.strip_prefix('/')?;
    let (word, args) = rest
        .split_once(char::is_whitespace)
        .map_or((rest, ""), |(w, a)| (w, a.trim()));
    let word = word.split('@').next().unwrap_or(word);
    (!word.is_empty()).then(|| (word.to_ascii_lowercase(), args))
}

/// What the gateway's own commands say, or `None` for a message the bot
/// answers (other slash commands included, as in the app).
async fn command_reply(
    state: &AppState,
    gateway: &GatewayRow,
    message: &Incoming,
    key: &str,
) -> Option<String> {
    let (word, _) = command(&message.text)?;
    let bot = bot_name(state, gateway).await;
    Some(match word.as_str() {
        "start" | "help" if gateway.platform == "slack" => help(&bot).replace("\n/", "\n!"),
        "start" | "help" => help(&bot),
        "new" => {
            let _ = db::gateways::forget_chat(&state.db, &gateway.id, &message.chat).await;
            "Started a new conversation. Your next message begins it.".to_owned()
        }
        "stop" => {
            let session = db::gateways::chat(&state.db, &gateway.id, &message.chat)
                .await
                .ok()
                .flatten();
            match session {
                Some(row) if busy().lock().unwrap().contains(key) => {
                    state.agent.interrupt(&row.session_id);
                    "Stopped.".to_owned()
                }
                _ => "Nothing is running.".to_owned(),
            }
        }
        _ => return None,
    })
}

/// What `/help` and `/start` say.
pub fn help(bot: &str) -> String {
    format!(
        "Hi, this is {bot} on Ingenious. Send a message and I'll answer; the conversation \
         carries on from one message to the next.\n\n\
         /new starts a new conversation\n\
         /stop stops the reply being written\n\
         /init and /review work as in the app\n\
         /help shows this"
    )
}

/// The bot's answer to `message`, in the session its chat continues in.
async fn converse(
    state: &AppState,
    gateway: &GatewayRow,
    message: &Incoming,
) -> Result<String, String> {
    let bot = db::bots::bot(&state.db, &gateway.bot_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("its bot was removed")?;
    let session = chat_session(state, gateway, &bot, message).await?;
    crate::bot_channels::run_turn(state, &session, &message.text).await
}

/// The session chat `message.chat` continues in: the one it had, or a new
/// one of the bot's, in the bot's folder.
async fn chat_session(
    state: &AppState,
    gateway: &GatewayRow,
    bot: &BotRow,
    message: &Incoming,
) -> Result<String, String> {
    let now = services::projects::now_ms();
    if let Ok(Some(row)) = db::gateways::chat(&state.db, &gateway.id, &message.chat).await {
        if services::projects::get_session(&state.db, &row.session_id)
            .await
            .is_ok()
        {
            crate::routes::ensure_open(state, &row.session_id).await;
            let _ = db::gateways::touch_chat(&state.db, &gateway.id, &message.chat, now).await;
            return Ok(row.session_id);
        }
    }
    let shown = crate::bots::bot_of(state, bot.clone());
    let request = CreateSessionRequest {
        model: crate::bot_chat::engine_model(state, bot).or_else(|| shown.model.clone()),
        approval_mode: Some(shown.approval_mode),
        ..Default::default()
    };
    let (choice, approval_mode) = crate::projects::new_session_choices(state, &request)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let folder = PathBuf::from(&bot.folder);
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("cannot use {}: {e}", folder.display()))?;
    let session_id = db::new_id(&state.db).await.map_err(|e| e.to_string())?;
    let platform = gateway_platforms::label(&gateway.platform);
    let title = format!("{} on {platform}: {}", bot.name, message.title);
    db::gateways::add_chat_session(
        &state.db,
        &gateway.id,
        &message.chat,
        &message.title,
        &session_id,
        &title,
        &bot.folder,
        Some((
            choice.provider.as_str(),
            choice.model.as_str(),
            choice.effort.as_str(),
        )),
        now,
    )
    .await
    .map_err(|e| e.to_string())?;
    let session = services::projects::get_session(&state.db, &session_id)
        .await
        .map_err(|e| e.to_string())?;
    let tools = crate::bot_chat::bot_tools(state, &session_id, bot, &folder).await;
    let told = format!(
        "{}\n\n{GATEWAY_HINT}",
        tools.chat_instructions().unwrap_or_default()
    );
    let tools = tools.with_chat_instructions(Some(told));
    crate::projects::start_session(state, session, tools, &choice, approval_mode)
        .await
        .map_err(|e| format!("{e:?}"))?;
    Ok(session_id)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use axum::routing::post;
    use serde_json::{json, Value};
    use tower::ServiceExt;

    use super::*;
    use crate::telegram;

    #[test]
    fn a_command_drops_the_bot_name_and_keeps_what_follows() {
        assert_eq!(command("/new@ada_bot"), Some(("new".into(), "")));
        assert_eq!(
            command(" /Review the diff "),
            Some(("review".into(), "the diff"))
        );
        assert_eq!(command("hello /new"), None);
        assert_eq!(command("/"), None);
    }

    #[test]
    fn help_names_the_commands() {
        let text = help("Ada");
        for word in ["Ada", "/new", "/stop", "/init", "/review", "/help"] {
            assert!(text.contains(word), "{word}");
        }
    }

    /// A stand-in for Telegram: it hands out queued messages once and
    /// records what the bot sends.
    #[derive(Default)]
    struct FakeTelegram {
        queued: StdMutex<Vec<Value>>,
        sent: StdMutex<Vec<(String, String)>>,
    }

    async fn fake_telegram(fake: Arc<FakeTelegram>) -> String {
        async fn method(
            State(fake): State<Arc<FakeTelegram>>,
            Path((bot, method)): Path<(String, String)>,
            Json(body): Json<Value>,
        ) -> Json<Value> {
            if bot != "botsecret-token" {
                return Json(json!({ "ok": false, "description": "Unauthorized" }));
            }
            let result = match method.as_str() {
                "getMe" => {
                    json!({ "id": 1, "is_bot": true, "first_name": "Ada", "username": "ada_bot" })
                }
                "getUpdates" => {
                    let after = body["offset"].as_i64().unwrap_or(0);
                    let ready: Vec<Value> = fake
                        .queued
                        .lock()
                        .unwrap()
                        .iter()
                        .filter(|u| u["update_id"].as_i64().unwrap() >= after)
                        .cloned()
                        .collect();
                    if ready.is_empty() {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                    json!(ready)
                }
                "sendMessage" => {
                    fake.sent.lock().unwrap().push((
                        body["chat_id"].as_str().unwrap_or_default().to_owned(),
                        body["text"].as_str().unwrap_or_default().to_owned(),
                    ));
                    json!({ "message_id": 1 })
                }
                _ => return Json(json!({ "ok": false, "description": "Not Found" })),
            };
            Json(json!({ "ok": true, "result": result }))
        }
        let app = Router::new()
            .route("/{bot}/{method}", post(method))
            .with_state(fake);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    fn update(id: i64, chat: i64, name: &str, text: &str) -> Value {
        json!({ "update_id": id, "message": {
            "message_id": id, "date": 0, "text": text,
            "chat": { "id": chat, "type": "private", "first_name": name },
            "from": { "id": chat, "is_bot": false, "first_name": name },
        }})
    }

    /// Records nothing and replies "ok".
    struct OkModel;

    impl agent::model::ModelClient for OkModel {
        fn stream(
            &self,
            _: agent::model::ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<agent::model::ModelEvent, agent::model::ModelError>>
        {
            let (tx, rx) = tokio::sync::mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx
                    .send(Ok(agent::model::ModelEvent::TextDelta("ok".into())))
                    .await;
            });
            rx
        }
    }

    async fn sent_until(fake: &FakeTelegram, count: usize) -> Vec<(String, String)> {
        for _ in 0..200 {
            let sent = fake.sent.lock().unwrap().clone();
            if sent.len() >= count {
                return sent;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("only {:?} was sent", fake.sent.lock().unwrap());
    }

    #[tokio::test]
    async fn an_email_gateway_pairs_and_answers_by_mail() {
        crate::test_support::chat_data_dir();
        let dir = std::env::temp_dir().join(format!("ig-gateways-mail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(":memory:").await.unwrap();
        let secrets =
            services::secrets::SecretStore::open(pool.clone(), &dir.join("secret.key")).unwrap();
        let events = services::EventService::new();
        let state = Arc::new(AppState {
            db: pool,
            agent: agent::Agent::new(Arc::new(OkModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: crate::settings::Settings {
                secrets: Some(secrets),
                ..Default::default()
            },
        });
        let app = Router::new()
            .nest("/api", crate::bots::router().merge(router()))
            .with_state(state.clone());
        let call = |method: &str, uri: String, body: Value| {
            let app = app.clone();
            let request = axum::http::Request::builder()
                .method(method)
                .uri(uri)
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body.to_string()))
                .unwrap();
            async move {
                let res = app.oneshot(request).await.unwrap();
                let status = res.status();
                let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
                    .await
                    .unwrap();
                (
                    status,
                    serde_json::from_slice(&bytes).unwrap_or(Value::Null),
                )
            }
        };
        let (_, bot) = call(
            "POST",
            "/api/bots".into(),
            json!({ "name": "Ada", "folder": dir.join("ada"), "persona": "I am Ada." }),
        )
        .await;
        let bot_id = bot["id"].as_str().unwrap().to_owned();
        let mailbox = crate::email::fake::Mailbox::new("pw");
        let (imap, smtp) = crate::email::fake::start(mailbox.clone()).await;
        let settings = json!({
            "address": "ada@example.com", "imap_host": "127.0.0.1", "imap_port": imap.to_string(),
            "smtp_host": "127.0.0.1", "smtp_port": smtp.to_string(), "security": "none",
        });

        // The settings are checked, and so is the password.
        let (status, refused) = call(
            "POST",
            "/api/gateways".into(),
            json!({ "platform": "email", "name": "Ada by mail", "bot_id": bot_id,
                    "token": "pw", "settings": { "address": "ada@example.com" } }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
        let (status, refused) = call(
            "POST",
            "/api/gateways".into(),
            json!({ "platform": "email", "name": "Ada by mail", "bot_id": bot_id,
                    "token": "wrong", "settings": settings }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            refused.to_string().contains("refused the sign-in"),
            "{refused}"
        );
        let (status, made) = call(
            "POST",
            "/api/gateways".into(),
            json!({ "platform": "email", "name": "Ada by mail", "bot_id": bot_id,
                    "token": "pw", "settings": settings, "enabled": true }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        assert_eq!(made["account"], "ada@example.com");
        assert_eq!(made["settings"]["imap_host"], "127.0.0.1");
        assert!(
            !made.to_string().contains("\"pw\""),
            "the password is never sent back"
        );
        let id = made["id"].as_str().unwrap().to_owned();

        let sent_until = |count: usize| {
            let mailbox = mailbox.clone();
            async move {
                for _ in 0..200 {
                    let sent = mailbox.sent.lock().unwrap().clone();
                    if sent.len() >= count {
                        return sent;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                panic!("only {:?} was sent", mailbox.sent.lock().unwrap());
            }
        };
        // Wait for the first look at the inbox, then write to the bot.
        for _ in 0..100 {
            if db::gateways::get(&state.db, &id)
                .await
                .unwrap()
                .unwrap()
                .status
                .is_none()
                && mailbox.sent.lock().unwrap().is_empty()
            {
                tokio::time::sleep(Duration::from_millis(400)).await;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        mailbox.deliver("From: Grace <grace@example.com>\r\nSubject: Hello\r\n\r\nAre you there?");
        let sent = sent_until(1).await;
        assert_eq!(sent[0].0, "grace@example.com");
        assert!(sent[0].1.contains("Subject: Re: Hello"), "{}", sent[0].1);
        let (_, waiting) = call("GET", format!("/api/gateways/{id}/pairings"), json!(null)).await;
        let code = waiting[0]["code"].as_str().unwrap().to_owned();
        let (status, _) = call(
            "POST",
            format!("/api/gateways/{id}/pairings/{code}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        sent_until(2).await;

        mailbox
            .deliver("From: Grace <grace@example.com>\r\nSubject: Hello\r\n\r\nAre you there now?");
        let sent = sent_until(3).await;
        use base64::Engine as _;
        let body = sent[2].1.split("\n\n").nth(1).unwrap().replace('\n', "");
        let body = base64::engine::general_purpose::STANDARD
            .decode(body)
            .unwrap();
        assert_eq!(String::from_utf8(body).unwrap(), "ok");
        let (_, chats) = call("GET", format!("/api/gateways/{id}/chats"), json!(null)).await;
        let session = chats[0]["session_id"].as_str().unwrap().to_owned();
        let stored = services::projects::get_session(&state.db, &session)
            .await
            .unwrap();
        assert_eq!(stored.title, "Ada on Email: Grace");
        forget(&state, &id).await;
    }

    /// A server for one test, with its bots, gateways and WhatsApp hooks.
    async fn test_app(name: &str) -> (Arc<AppState>, Router, std::path::PathBuf) {
        crate::test_support::chat_data_dir();
        let dir = std::env::temp_dir().join(format!("ig-gateways-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(":memory:").await.unwrap();
        let secrets =
            services::secrets::SecretStore::open(pool.clone(), &dir.join("secret.key")).unwrap();
        let events = services::EventService::new();
        let state = Arc::new(AppState {
            db: pool,
            agent: agent::Agent::new(Arc::new(OkModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: crate::settings::Settings {
                secrets: Some(secrets),
                ..Default::default()
            },
        });
        let app = Router::new()
            .nest(
                "/api",
                crate::bots::router()
                    .merge(router())
                    .merge(crate::whatsapp::router())
                    .merge(crate::bot_audit::router()),
            )
            .with_state(state.clone());
        (state, app, dir)
    }

    async fn send(
        app: &Router,
        method: &str,
        uri: String,
        headers: &[(&str, String)],
        body: String,
    ) -> (StatusCode, Value, String) {
        let mut request = axum::http::Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let res = app
            .clone()
            .oneshot(request.body(axum::body::Body::from(body)).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        (
            status,
            serde_json::from_str(&text).unwrap_or(Value::Null),
            text,
        )
    }

    async fn api(app: &Router, method: &str, uri: String, body: Value) -> (StatusCode, Value) {
        let (status, value, _) = send(app, method, uri, &[], body.to_string()).await;
        (status, value)
    }

    /// What a fake platform was asked to send: who to, and what.
    type Outbox = Arc<StdMutex<Vec<(String, String)>>>;

    async fn sent(outbox: &Outbox, count: usize) -> Vec<(String, String)> {
        for _ in 0..200 {
            let sent = outbox.lock().unwrap().clone();
            if sent.len() >= count {
                return sent;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("only {:?} was sent", outbox.lock().unwrap());
    }

    async fn serve(app: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{address}")
    }

    async fn a_bot(app: &Router, dir: &std::path::Path) -> String {
        let (_, bot) = api(
            app,
            "POST",
            "/api/bots".into(),
            json!({ "name": "Ada", "folder": dir.join("ada"), "persona": "I am Ada." }),
        )
        .await;
        bot["id"].as_str().unwrap().to_owned()
    }

    /// Approves the one pairing gateway `id` is waiting on.
    async fn approve_the_pairing(app: &Router, id: &str) {
        let (_, waiting) = api(
            app,
            "GET",
            format!("/api/gateways/{id}/pairings"),
            json!(null),
        )
        .await;
        let code = waiting[0]["code"].as_str().unwrap().to_owned();
        let (status, _) = api(
            app,
            "POST",
            format!("/api/gateways/{id}/pairings/{code}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn a_whatsapp_gateway_takes_signed_deliveries_only() {
        let (state, app, dir) = test_app("whatsapp").await;
        let bot_id = a_bot(&app, &dir).await;
        let outbox: Outbox = Default::default();
        let graph = Router::new()
            .route(
                "/1234",
                get(|| async {
                    Json(json!({ "display_phone_number": "+44 7700 900000", "verified_name": "Ada" }))
                }),
            )
            .route(
                "/1234/messages",
                post({
                    let outbox = outbox.clone();
                    move |headers: axum::http::HeaderMap, Json(body): Json<Value>| async move {
                        assert_eq!(headers["authorization"], "Bearer access");
                        outbox.lock().unwrap().push((
                            body["to"].as_str().unwrap().to_owned(),
                            body["text"]["body"].as_str().unwrap().to_owned(),
                        ));
                        Json(json!({ "messages": [{ "id": "wamid.1" }] }))
                    }
                }),
            );
        std::env::set_var("INGENIOUS_WHATSAPP_API", serve(graph).await);

        // The app secret is needed, and so is a phone number ID.
        let (status, _) = api(
            &app,
            "POST",
            "/api/gateways".into(),
            json!({ "platform": "whatsapp", "name": "Ada on WhatsApp", "bot_id": bot_id,
                    "token": "access", "settings": { "phone_number_id": "1234" } }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, made) = api(
            &app,
            "POST",
            "/api/gateways".into(),
            json!({ "platform": "whatsapp", "name": "Ada on WhatsApp", "bot_id": bot_id,
                    "token": "access", "app_token": "app-secret", "enabled": true,
                    "settings": { "phone_number_id": "1234", "verify_token": "mine" } }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        assert_eq!(made["account"], "Ada (+44 7700 900000)");
        let id = made["id"].as_str().unwrap().to_owned();
        let verify_token = made["settings"]["verify_token"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_ne!(verify_token, "mine", "the gateway makes its own");

        // Meta's subscription check is answered only with that token.
        let hook = format!("/api/hooks/whatsapp/{id}");
        let (status, _, _) = send(
            &app,
            "GET",
            format!("{hook}?hub.mode=subscribe&hub.verify_token=mine&hub.challenge=42"),
            &[],
            String::new(),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _, challenge) = send(
            &app,
            "GET",
            format!("{hook}?hub.mode=subscribe&hub.verify_token={verify_token}&hub.challenge=42"),
            &[],
            String::new(),
        )
        .await;
        assert_eq!((status, challenge.as_str()), (StatusCode::OK, "42"));

        let delivery = |text: &str| {
            json!({ "entry": [{ "changes": [{ "value": {
                "contacts": [{ "wa_id": "447700900001", "profile": { "name": "Grace" } }],
                "messages": [{ "from": "447700900001", "type": "text", "text": { "body": text } }],
            } }] }] })
            .to_string()
        };
        let sign = |body: &str| {
            let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, b"app-secret");
            let tag = ring::hmac::sign(&key, body.as_bytes());
            let hex: String = tag.as_ref().iter().map(|b| format!("{b:02x}")).collect();
            format!("sha256={hex}")
        };
        // Wait for the gateway to listen.
        for _ in 0..100 {
            let body = json!({ "entry": [] }).to_string();
            let (status, _, _) = send(
                &app,
                "POST",
                hook.clone(),
                &[("x-hub-signature-256", sign(&body))],
                body,
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            let listening = crate::whatsapp::is_listening(&id);
            if listening {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        // Unsigned or wrongly signed deliveries are refused.
        let body = delivery("Are you there?");
        let (status, _, _) = send(&app, "POST", hook.clone(), &[], body.clone()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _, _) = send(
            &app,
            "POST",
            hook.clone(),
            &[("x-hub-signature-256", sign("other"))],
            body.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(outbox.lock().unwrap().is_empty());

        // A signed one is answered with a pairing code, then by the bot.
        let (status, _, _) = send(
            &app,
            "POST",
            hook.clone(),
            &[("x-hub-signature-256", sign(&body))],
            body,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(sent(&outbox, 1).await[0].0, "447700900001");
        approve_the_pairing(&app, &id).await;
        sent(&outbox, 2).await;
        let body = delivery("Are you there now?");
        send(
            &app,
            "POST",
            hook.clone(),
            &[("x-hub-signature-256", sign(&body))],
            body,
        )
        .await;
        assert_eq!(
            sent(&outbox, 3).await[2],
            ("447700900001".into(), "ok".into())
        );
        let (_, chats) = api(
            &app,
            "GET",
            format!("/api/gateways/{id}/chats"),
            json!(null),
        )
        .await;
        let session = chats[0]["session_id"].as_str().unwrap().to_owned();
        let stored = services::projects::get_session(&state.db, &session)
            .await
            .unwrap();
        assert_eq!(stored.title, "Ada on WhatsApp: Grace");
        forget(&state, &id).await;
    }

    #[tokio::test]
    async fn a_signal_gateway_answers_direct_messages() {
        let (state, app, dir) = test_app("signal").await;
        let bot_id = a_bot(&app, &dir).await;
        let outbox: Outbox = Default::default();
        let inbox: Arc<StdMutex<Vec<Value>>> = Default::default();
        let service = Router::new()
            .route(
                "/v1/accounts",
                get(|| async { Json(json!(["+447700900000"])) }),
            )
            .route(
                "/v1/receive/{number}",
                get({
                    let inbox = inbox.clone();
                    move |Path(number): Path<String>| async move {
                        assert_eq!(number, "+447700900000");
                        Json(Value::Array(std::mem::take(&mut *inbox.lock().unwrap())))
                    }
                }),
            )
            .route(
                "/v2/send",
                post({
                    let outbox = outbox.clone();
                    move |Json(body): Json<Value>| async move {
                        assert_eq!(body["number"], "+447700900000");
                        outbox.lock().unwrap().push((
                            body["recipients"][0].as_str().unwrap().to_owned(),
                            body["message"].as_str().unwrap().to_owned(),
                        ));
                        (StatusCode::CREATED, Json(json!({ "timestamp": "1" })))
                    }
                }),
            );
        let base = serve(service).await;

        // The number must be one the service knows; no token is needed.
        let (status, refused) = api(
            &app,
            "POST",
            "/api/gateways".into(),
            json!({ "platform": "signal", "name": "Ada on Signal", "bot_id": bot_id,
                    "settings": { "number": "+447700900999", "service": base } }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(refused.to_string().contains("not registered"), "{refused}");
        let (status, made) = api(
            &app,
            "POST",
            "/api/gateways".into(),
            json!({ "platform": "signal", "name": "Ada on Signal", "bot_id": bot_id,
                    "token": "", "enabled": true,
                    "settings": { "number": "+447700900000", "service": base } }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        assert_eq!(made["account"], "+447700900000");
        let id = made["id"].as_str().unwrap().to_owned();

        let message = |text: &str, group: bool| {
            let mut data = json!({ "message": text });
            if group {
                data["groupInfo"] = json!({ "groupId": "g" });
            }
            json!({ "envelope": { "sourceNumber": "+447700900001", "sourceName": "Grace",
                                  "dataMessage": data } })
        };
        inbox.lock().unwrap().push(message("Hello all", true));
        inbox.lock().unwrap().push(message("Are you there?", false));
        let replies = sent(&outbox, 1).await;
        assert_eq!(replies[0].0, "+447700900001");
        approve_the_pairing(&app, &id).await;
        sent(&outbox, 2).await;
        inbox
            .lock()
            .unwrap()
            .push(message("Are you there now?", false));
        assert_eq!(
            sent(&outbox, 3).await[2],
            ("+447700900001".into(), "ok".into())
        );
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(
            outbox.lock().unwrap().len(),
            3,
            "the group message is left alone"
        );
        // Each message sent outside the app is audited (#533).
        let (_, audit) = api(
            &app,
            "GET",
            format!("/api/bots/{bot_id}/audit"),
            Value::Null,
        )
        .await;
        let sent_out: Vec<&Value> = audit
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["action"] == "message_sent")
            .collect();
        assert_eq!(sent_out.len(), 3, "{audit}");
        assert_eq!(sent_out[0]["target"], "signal:+447700900001");
        assert_eq!(sent_out[0]["detail"], "ok");
        forget(&state, &id).await;
    }

    #[tokio::test]
    async fn a_gateway_answers_each_telegram_chat_in_its_own_session() {
        crate::test_support::chat_data_dir();
        let dir = std::env::temp_dir().join(format!("ig-gateways-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(":memory:").await.unwrap();
        let secrets =
            services::secrets::SecretStore::open(pool.clone(), &dir.join("secret.key")).unwrap();
        let events = services::EventService::new();
        let state = Arc::new(AppState {
            db: pool,
            agent: agent::Agent::new(Arc::new(OkModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: crate::settings::Settings {
                secrets: Some(secrets),
                ..Default::default()
            },
        });
        let app = Router::new()
            .nest("/api", crate::bots::router().merge(router()))
            .with_state(state.clone());
        let call = |method: &str, uri: String, body: Value| {
            let app = app.clone();
            let request = axum::http::Request::builder()
                .method(method)
                .uri(uri)
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body.to_string()))
                .unwrap();
            async move {
                let res = app.oneshot(request).await.unwrap();
                let status = res.status();
                let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
                    .await
                    .unwrap();
                (
                    status,
                    serde_json::from_slice(&bytes).unwrap_or(Value::Null),
                )
            }
        };
        let (status, bot) = call(
            "POST",
            "/api/bots".into(),
            json!({ "name": "Ada", "folder": dir.join("ada"), "persona": "I am Ada." }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{bot}");
        let bot_id = bot["id"].as_str().unwrap().to_owned();

        // A gateway needs a token, and a bot that exists.
        let (status, _) = call(
            "POST",
            "/api/gateways".into(),
            json!({ "name": "Ada on Telegram", "bot_id": bot_id, "enabled": true }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = call(
            "POST",
            "/api/gateways".into(),
            json!({ "name": "Ada", "bot_id": "nobody", "token": "x", "enabled": true }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        // Stored as the create handler would, against the fake Telegram.
        let fake = Arc::new(FakeTelegram::default());
        let base = fake_telegram(fake.clone()).await;
        assert_eq!(
            telegram::account(&base, "secret-token").await.unwrap(),
            "@ada_bot"
        );
        assert!(telegram::account(&base, "wrong").await.is_err());
        state
            .settings
            .secrets
            .as_ref()
            .unwrap()
            .set(&token_name("g1"), "secret-token")
            .await
            .unwrap();
        let fields = GatewayFields {
            platform: "telegram",
            name: "Ada on Telegram",
            bot_id: &bot_id,
            enabled: true,
            api_base: &base,
            account: "@ada_bot",
            access: "pairing",
            settings: "{}",
        };
        db::gateways::add(&state.db, "g1", &fields, 1)
            .await
            .unwrap();

        let (status, listed) = call("GET", "/api/gateways".into(), json!(null)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(listed[0]["account"], "@ada_bot");
        assert_eq!(listed[0]["access"], "pairing");
        assert!(
            !listed.to_string().contains("secret-token"),
            "the token is never sent back"
        );

        // A stranger gets a pairing code, the same one each time, instead
        // of a reply.
        fake.queued.lock().unwrap().extend([
            update(1, 42, "Grace", "/start"),
            update(2, 42, "Grace", "Hello"),
        ]);
        restart(state.clone(), "g1");
        let sent = sent_until(&fake, 2).await;
        let (_, waiting) = call("GET", "/api/gateways/g1/pairings".into(), json!(null)).await;
        assert_eq!(waiting.as_array().unwrap().len(), 1, "{waiting}");
        assert_eq!(waiting[0]["name"], "Grace");
        let code = waiting[0]["code"].as_str().unwrap().to_owned();
        assert_eq!(code.len(), 6);
        assert_eq!(sent[0].1, pairing_prompt("Ada", &code));
        assert_eq!(sent[1].1, sent[0].1);
        assert!(
            db::gateways::chat(&state.db, "g1", "42")
                .await
                .unwrap()
                .is_none(),
            "no session for a stranger"
        );

        // Approving the code pairs them, and tells them.
        let (status, paired) = call(
            "POST",
            format!("/api/gateways/g1/pairings/{code}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{paired}");
        assert_eq!(paired["sender"], "42");
        let sent = sent_until(&fake, 3).await;
        assert!(sent[2].1.starts_with("You're paired with Ada"));
        let (status, _) = call(
            "POST",
            format!("/api/gateways/g1/pairings/{code}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "a code works once");
        db::gateways::add_sender(&state.db, "g1", "43", "Linus", 2)
            .await
            .unwrap();
        let (_, listed) = call("GET", "/api/gateways/g1/senders".into(), json!(null)).await;
        assert_eq!(listed.as_array().unwrap().len(), 2);

        fake.queued.lock().unwrap().extend([
            update(3, 42, "Grace", "/start"),
            update(4, 42, "Grace", "Hello"),
            update(5, 43, "Linus", "Hi there"),
        ]);
        let sent = sent_until(&fake, 6).await;
        let sent = &sent[3..];
        assert!(sent
            .iter()
            .any(|(chat, text)| chat == "42" && text.contains("/new")));
        assert!(sent.contains(&("42".into(), "ok".into())), "{sent:?}");
        assert!(sent.contains(&("43".into(), "ok".into())), "{sent:?}");

        let (_, chats) = call("GET", "/api/gateways/g1/chats".into(), json!(null)).await;
        let chats = chats.as_array().unwrap().clone();
        assert_eq!(chats.len(), 2, "one session per chat");
        let first = chats.iter().find(|c| c["chat"] == "42").unwrap();
        assert_eq!(first["title"], "Grace");
        let session = first["session_id"].as_str().unwrap().to_owned();
        let stored = services::projects::get_session(&state.db, &session)
            .await
            .unwrap();
        assert_eq!(stored.title, "Ada on Telegram: Grace");
        let row = db::gateways::get(&state.db, "g1").await.unwrap().unwrap();
        assert!(row.last_update >= 5, "read messages are not read again");

        // The same chat carries on in its session; /new starts another.
        fake.queued
            .lock()
            .unwrap()
            .push(update(6, 42, "Grace", "Again"));
        sent_until(&fake, 7).await;
        let carried = db::gateways::chat(&state.db, "g1", "42")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(carried.session_id, session);
        fake.queued
            .lock()
            .unwrap()
            .push(update(7, 42, "Grace", "/new@ada_bot"));
        let sent = sent_until(&fake, 8).await;
        assert!(sent
            .last()
            .unwrap()
            .1
            .starts_with("Started a new conversation"));
        assert!(db::gateways::chat(&state.db, "g1", "42")
            .await
            .unwrap()
            .is_none());

        // In allowlist mode strangers are refused without a code, and a
        // removed sender is a stranger again.
        let (status, saved) = call(
            "PUT",
            "/api/gateways/g1".into(),
            json!({ "name": "Ada on Telegram", "bot_id": bot_id, "enabled": true,
                    "access": "allowlist" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{saved}");
        assert_eq!(saved["access"], "allowlist");
        assert_eq!(saved["account"], "@ada_bot", "kept without a new token");
        fake.queued
            .lock()
            .unwrap()
            .push(update(8, 44, "Ken", "hey"));
        let sent = sent_until(&fake, 9).await;
        assert_eq!(
            sent.last().unwrap(),
            &(
                "44".into(),
                "Sorry, Ada only answers people its owner has allowed.".into()
            )
        );
        assert!(db::gateways::pairing(&state.db, "g1", "44")
            .await
            .unwrap()
            .is_none());
        let (status, _) = call("DELETE", "/api/gateways/g1/senders/43".into(), json!(null)).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        fake.queued
            .lock()
            .unwrap()
            .push(update(9, 43, "Linus", "still there?"));
        let sent = sent_until(&fake, 10).await;
        assert!(sent
            .last()
            .unwrap()
            .1
            .starts_with("Sorry, Ada only answers"));
        let (status, _) = call(
            "PUT",
            "/api/gateways/g1".into(),
            json!({ "name": "Ada", "bot_id": bot_id, "enabled": true, "access": "anyone" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        // Removing the bot removes its gateway and stops it.
        let (status, _) = call("DELETE", format!("/api/bots/{bot_id}"), json!(null)).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(db::gateways::get(&state.db, "g1").await.unwrap().is_none());
        assert!(!running().lock().unwrap().contains_key("g1"));
        assert_eq!(
            state
                .settings
                .secrets
                .as_ref()
                .unwrap()
                .get(&token_name("g1"))
                .await
                .unwrap(),
            None
        );
    }
}
