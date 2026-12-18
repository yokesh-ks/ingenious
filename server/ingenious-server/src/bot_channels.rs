//! Bot channels (PRD 2.0 §9, #521): places such as Work, Personal or one
//! per project, each with its own transcript, instructions, folder, roster
//! and responder rules. When the user posts, the responder rules pick the
//! bot that answers: an @mention first, then the first rule whose keyword
//! the message holds, then the channel's default bot, then the first bot of
//! the roster. Each bot answers a channel in a session of its own that
//! works in the channel's folder, so its tool rows and approvals can be
//! followed there, and its reply joins the channel's transcript.
//!
//! A bot hands the conversation to another by @mentioning it in its reply,
//! and in Auto mode the bots take turns by themselves until one ends its
//! reply with `[done]` or the channel's turn limit is reached (#522).

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};

use agent::tools::ToolBox;
use api_types::{
    BotChannel, BotChannelMessage, CreateSessionRequest, PostBotChannelMessage, ResponderRule,
    SaveBotChannel, SessionEvent, TurnEndReason,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use db::{
    bot_channels::{ChannelFields, ChannelRow, MessageRow},
    bots::BotRow,
};
use tokio::sync::broadcast::error::RecvError;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/bot-channels", get(list_channels).post(create_channel))
        .route(
            "/bot-channels/{id}",
            get(get_channel).put(edit_channel).delete(remove_channel),
        )
        .route(
            "/bot-channels/{id}/messages",
            get(list_messages).post(post_message),
        )
        .route("/bot-channels/{id}/stop", post(stop_channel))
}

/// The most messages a transcript answers.
const TRANSCRIPT: i64 = 200;
/// The most earlier messages a bot is shown before it answers.
const CONTEXT: usize = 20;
/// The turn limit of a channel that sets none.
pub const TURN_LIMIT: i64 = 6;
/// The highest turn limit a channel may set.
pub const MAX_TURNS: i64 = 20;
/// What a bot ends its reply with when nothing more is needed (#522).
pub const DONE: &str = "[done]";

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn bad_request(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text)
}

fn not_found() -> ApiFailure {
    ApiFailure::new(StatusCode::NOT_FOUND, "no such channel")
}

/// The bot answering in each channel now, by channel id.
fn answering() -> &'static Mutex<HashMap<String, String>> {
    static ANSWERING: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    ANSWERING.get_or_init(Default::default)
}

fn answering_in(channel_id: &str) -> Option<String> {
    answering().lock().unwrap().get(channel_id).cloned()
}

/// The channels asked to stop after the turn running now.
fn stopping() -> &'static Mutex<std::collections::HashSet<String>> {
    static STOPPING: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    STOPPING.get_or_init(Default::default)
}

fn channel_of(row: ChannelRow) -> BotChannel {
    BotChannel {
        answering: answering_in(&row.id),
        roster: row.roster_ids(),
        rules: row
            .rule_pairs()
            .into_iter()
            .map(|(keyword, bot_id)| ResponderRule { keyword, bot_id })
            .collect(),
        id: row.id,
        name: row.name,
        instructions: row.instructions,
        folder: row.folder,
        default_bot: row.default_bot,
        auto: row.auto,
        turn_limit: row.turn_limit,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

pub(crate) async fn found(state: &AppState, id: &str) -> Result<ChannelRow, ApiFailure> {
    db::bot_channels::channel(&state.db, id)
        .await
        .map_err(internal)?
        .ok_or_else(not_found)
}

/// A channel's fields, checked: a name, a full folder path, bots that
/// exist, rules for bots in the roster, and a default bot in the roster.
struct Checked {
    name: String,
    instructions: String,
    folder: Option<PathBuf>,
    roster: Vec<String>,
    rules: Vec<(String, String)>,
    default_bot: Option<String>,
    auto: bool,
    turn_limit: i64,
}

async fn check(state: &AppState, body: SaveBotChannel) -> Result<Checked, ApiFailure> {
    let name = body.name.trim().to_owned();
    if name.is_empty() {
        return Err(bad_request("give the channel a name"));
    }
    if name.chars().count() > 60 {
        return Err(bad_request("keep the channel's name to 60 characters"));
    }
    let folder = body
        .folder
        .map(|f| f.trim().to_owned())
        .filter(|f| !f.is_empty())
        .map(PathBuf::from);
    if folder.as_ref().is_some_and(|f| !f.is_absolute()) {
        return Err(bad_request("the channel's folder must be a full path"));
    }
    let bots = db::bots::bots(&state.db).await.map_err(internal)?;
    let mut roster: Vec<String> = Vec::new();
    for id in body.roster {
        let id = id.trim().to_owned();
        if !bots.iter().any(|b| b.id == id) {
            return Err(bad_request(format!("there is no bot {id:?}")));
        }
        if !roster.contains(&id) {
            roster.push(id);
        }
    }
    let mut rules = Vec::new();
    for rule in body.rules {
        let keyword = rule.keyword.trim().to_owned();
        if keyword.is_empty() {
            continue;
        }
        if keyword.contains(['\t', '\n', '\r']) {
            return Err(bad_request("a rule's keyword must be on one line"));
        }
        if !roster.contains(&rule.bot_id) {
            return Err(bad_request(format!(
                "the rule for {keyword:?} names a bot that is not in the channel"
            )));
        }
        rules.push((keyword, rule.bot_id));
    }
    let default_bot = body.default_bot.filter(|b| !b.trim().is_empty());
    if default_bot.as_ref().is_some_and(|b| !roster.contains(b)) {
        return Err(bad_request("the default bot must be in the channel"));
    }
    let turn_limit = body.turn_limit.unwrap_or(TURN_LIMIT);
    if !(1..=MAX_TURNS).contains(&turn_limit) {
        return Err(bad_request(format!(
            "the turn limit must be from 1 to {MAX_TURNS}"
        )));
    }
    Ok(Checked {
        name,
        instructions: body.instructions.trim().to_owned(),
        folder,
        roster,
        rules,
        default_bot,
        auto: body.auto,
        turn_limit,
    })
}

fn make_folder(folder: &std::path::Path) -> Result<(), ApiFailure> {
    std::fs::create_dir_all(folder)
        .map_err(|e| bad_request(format!("cannot use {}: {e}", folder.display())))
}

fn fields<'a>(checked: &'a Checked, folder: &'a str) -> ChannelFields<'a> {
    ChannelFields {
        name: &checked.name,
        instructions: &checked.instructions,
        folder,
        roster: &checked.roster,
        rules: &checked.rules,
        default_bot: checked.default_bot.as_deref(),
        auto: checked.auto,
        turn_limit: checked.turn_limit,
    }
}

/// `GET /api/bot-channels`: every channel, by name.
async fn list_channels(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<BotChannel>>, ApiFailure> {
    let rows = db::bot_channels::channels(&state.db)
        .await
        .map_err(internal)?;
    Ok(Json(rows.into_iter().map(channel_of).collect()))
}

/// `POST /api/bot-channels`: adds a channel, with a folder of its own in
/// the data folder unless one is given.
async fn create_channel(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveBotChannel>,
) -> Result<(StatusCode, Json<BotChannel>), ApiFailure> {
    let checked = check(&state, body).await?;
    let id = crate::bots::uuid_like();
    let folder = checked
        .folder
        .clone()
        .unwrap_or_else(|| utils::data_dir().join("bot-channels").join(&id));
    make_folder(&folder)?;
    let folder = folder.display().to_string();
    let now = services::projects::now_ms();
    db::bot_channels::add_channel(&state.db, &id, &fields(&checked, &folder), now)
        .await
        .map_err(internal)?;
    Ok((
        StatusCode::CREATED,
        Json(channel_of(found(&state, &id).await?)),
    ))
}

async fn get_channel(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<BotChannel>, ApiFailure> {
    Ok(Json(channel_of(found(&state, &id).await?)))
}

/// `PUT /api/bot-channels/{id}`: replaces the channel's fields; an empty
/// folder keeps the one it has. The channel's sessions open again with the
/// new instructions.
async fn edit_channel(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveBotChannel>,
) -> Result<Json<BotChannel>, ApiFailure> {
    let row = found(&state, &id).await?;
    let checked = check(&state, body).await?;
    let folder = match &checked.folder {
        Some(folder) => {
            make_folder(folder)?;
            folder.display().to_string()
        }
        None => row.folder.clone(),
    };
    let now = services::projects::now_ms();
    db::bot_channels::update_channel(&state.db, &id, &fields(&checked, &folder), now)
        .await
        .map_err(internal)?;
    for bot in row.roster_ids() {
        if let Ok(Some(session)) = db::bot_channels::channel_session(&state.db, &id, &bot).await {
            if folder != row.folder {
                if let Err(err) = db::bots::move_bot_chat(&state.db, &session, &folder).await {
                    tracing::warn!(%err, %session, "cannot move the channel's session");
                }
            }
            if state.agent.is_open(&session) && !state.agent.is_running(&session) {
                state.agent.close_session(&session);
            }
        }
    }
    Ok(Json(channel_of(found(&state, &id).await?)))
}

/// `DELETE /api/bot-channels/{id}`: removes the channel and its
/// transcript. Its bots' sessions stay in the Chats list.
async fn remove_channel(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    if answering_in(&id).is_some() {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "a bot is answering in this channel",
        ));
    }
    if !db::bot_channels::remove_channel(&state.db, &id)
        .await
        .map_err(internal)?
    {
        return Err(not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

/// A transcript message as the channel page shows it.
fn message_of(
    row: MessageRow,
    bots: &[BotRow],
    sessions: &HashMap<String, String>,
) -> BotChannelMessage {
    let bot_name = row
        .bot_id
        .as_ref()
        .and_then(|id| bots.iter().find(|b| &b.id == id))
        .map(|b| b.name.clone());
    let session_id = row.bot_id.as_ref().and_then(|id| sessions.get(id)).cloned();
    BotChannelMessage {
        id: row.id,
        author: row.author,
        bot_id: row.bot_id,
        bot_name,
        text: row.text,
        session_id,
        created_at: row.created_at,
    }
}

async fn sessions_of(state: &AppState, channel: &ChannelRow) -> HashMap<String, String> {
    let mut sessions = HashMap::new();
    for bot in channel.roster_ids() {
        if let Ok(Some(session)) =
            db::bot_channels::channel_session(&state.db, &channel.id, &bot).await
        {
            sessions.insert(bot, session);
        }
    }
    sessions
}

/// `GET /api/bot-channels/{id}/messages`: the transcript, oldest first.
async fn list_messages(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<BotChannelMessage>>, ApiFailure> {
    let channel = found(&state, &id).await?;
    let rows = db::bot_channels::messages(&state.db, &id, TRANSCRIPT)
        .await
        .map_err(internal)?;
    let bots = db::bots::bots(&state.db).await.map_err(internal)?;
    let sessions = sessions_of(&state, &channel).await;
    Ok(Json(
        rows.into_iter()
            .map(|row| message_of(row, &bots, &sessions))
            .collect(),
    ))
}

/// Whether `text` @mentions `name`, ignoring case, with the name ending at
/// a word's end.
pub fn mentions(text: &str, name: &str) -> bool {
    let text = text.to_lowercase();
    let wanted = format!("@{}", name.to_lowercase());
    text.match_indices(&wanted).any(|(at, found)| {
        text[at + found.len()..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric() && c != '_')
    })
}

/// The roster bot `text` @mentions, the longest name first so "@Ada Lovelace"
/// beats "@Ada".
pub fn mentioned<'a>(text: &str, roster: &'a [BotRow]) -> Option<&'a BotRow> {
    let mut by_length: Vec<&BotRow> = roster.iter().collect();
    by_length.sort_by_key(|b| std::cmp::Reverse(b.name.chars().count()));
    by_length.into_iter().find(|b| mentions(text, &b.name))
}

/// The bot that answers `text` in `channel`, by the responder rules.
pub fn responder(text: &str, channel: &ChannelRow, roster: &[BotRow]) -> Option<String> {
    if let Some(bot) = mentioned(text, roster) {
        return Some(bot.id.clone());
    }
    let lower = text.to_lowercase();
    let in_roster = |id: &str| roster.iter().any(|b| b.id == id);
    for (keyword, bot) in channel.rule_pairs() {
        if lower.contains(&keyword.to_lowercase()) && in_roster(&bot) {
            return Some(bot);
        }
    }
    if let Some(bot) = channel.default_bot.as_deref().filter(|b| in_roster(b)) {
        return Some(bot.to_owned());
    }
    roster.first().map(|b| b.id.clone())
}

/// The roster's bots, in roster order.
async fn roster_bots(state: &AppState, channel: &ChannelRow) -> Result<Vec<BotRow>, ApiFailure> {
    let all = db::bots::bots(&state.db).await.map_err(internal)?;
    Ok(channel
        .roster_ids()
        .into_iter()
        .filter_map(|id| all.iter().find(|b| b.id == id).cloned())
        .collect())
}

/// `POST /api/bot-channels/{id}/messages`: adds the user's message to the
/// transcript, and the bot the responder rules pick starts answering.
async fn post_message(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<PostBotChannelMessage>,
) -> Result<(StatusCode, Json<BotChannelMessage>), ApiFailure> {
    let text = body.text.trim().to_owned();
    if text.is_empty() {
        return Err(bad_request("write a message"));
    }
    let channel = found(&state, &id).await?;
    let roster = roster_bots(&state, &channel).await?;
    let bot = responder(&text, &channel, &roster)
        .ok_or_else(|| bad_request("add a bot to the channel first"))?;
    {
        let mut now_answering = answering().lock().unwrap();
        if now_answering.contains_key(&id) {
            return Err(ApiFailure::new(
                StatusCode::CONFLICT,
                "a bot is still answering in this channel",
            ));
        }
        now_answering.insert(id.clone(), bot.clone());
    }
    let now = services::projects::now_ms();
    let saved = db::bot_channels::add_message(&state.db, &id, "user", None, &text, now).await;
    let message_id = match saved {
        Ok(message_id) => message_id,
        Err(err) => {
            answering().lock().unwrap().remove(&id);
            return Err(internal(err));
        }
    };
    let task_state = state.clone();
    let channel_id = id.clone();
    tokio::spawn(async move {
        converse(&task_state, &channel_id, bot).await;
        answering().lock().unwrap().remove(&channel_id);
    });
    Ok((
        StatusCode::ACCEPTED,
        Json(BotChannelMessage {
            id: message_id,
            author: "user".into(),
            bot_id: None,
            bot_name: None,
            text,
            session_id: None,
            created_at: now,
        }),
    ))
}

/// `POST /api/bot-channels/{id}/stop`: stops the bot answering now, and
/// no bot takes the next turn.
async fn stop_channel(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    found(&state, &id).await?;
    let Some(bot) = answering_in(&id) else {
        return Ok(StatusCode::NO_CONTENT);
    };
    stopping().lock().unwrap().insert(id.clone());
    if let Ok(Some(session)) = db::bot_channels::channel_session(&state.db, &id, &bot).await {
        state.agent.interrupt(&session);
    }
    Ok(StatusCode::ACCEPTED)
}

/// A reply without its `[done]` mark, and whether it had one.
pub fn strip_done(reply: &str) -> (String, bool) {
    let lower = reply.to_lowercase();
    match lower.rfind(DONE) {
        Some(at) => {
            let mut text = reply[..at].to_owned();
            text.push_str(&reply[at + DONE.len()..]);
            (text.trim().to_owned(), true)
        }
        None => (reply.trim().to_owned(), false),
    }
}

/// The bot that takes the turn after `speaker` said `reply`: another bot it
/// @mentions, else in Auto mode the next bot of the roster. `None` when the
/// speaker is done, or nobody is handed the turn.
pub fn next_bot(
    reply: &str,
    done: bool,
    speaker: &str,
    channel: &ChannelRow,
    roster: &[BotRow],
) -> Option<String> {
    if done {
        return None;
    }
    let others: Vec<BotRow> = roster.iter().filter(|b| b.id != speaker).cloned().collect();
    if let Some(bot) = mentioned(reply, &others) {
        return Some(bot.id.clone());
    }
    if !channel.auto || roster.len() < 2 {
        return None;
    }
    let after = roster
        .iter()
        .position(|b| b.id == speaker)
        .map_or(0, |at| at + 1);
    Some(roster[after % roster.len()].id.clone())
}

async fn keep(state: &AppState, channel_id: &str, author: &str, bot_id: Option<&str>, text: &str) {
    let now = services::projects::now_ms();
    if let Err(err) =
        db::bot_channels::add_message(&state.db, channel_id, author, bot_id, text, now).await
    {
        tracing::warn!(%err, %channel_id, "cannot keep the channel's message");
    }
}

/// Runs the channel's conversation from bot `first`: each bot's reply, or
/// why it could not answer, joins the transcript, and the bot it hands to
/// or the next one in Auto mode answers next, up to the turn limit.
async fn converse(state: &AppState, channel_id: &str, first: String) {
    stopping().lock().unwrap().remove(channel_id);
    let mut bot = first;
    let mut turns = 0;
    loop {
        answering()
            .lock()
            .unwrap()
            .insert(channel_id.to_owned(), bot.clone());
        turns += 1;
        let said = answer(state, channel_id, &bot).await;
        let stopped = stopping().lock().unwrap().remove(channel_id);
        let reply = match said {
            Ok(reply) => reply,
            Err(_) if stopped => {
                keep(state, channel_id, "notice", None, "Stopped.").await;
                return;
            }
            Err(why) => {
                keep(state, channel_id, "notice", Some(&bot), &why).await;
                return;
            }
        };
        let (text, done) = strip_done(&reply);
        if !text.is_empty() {
            keep(state, channel_id, "bot", Some(&bot), &text).await;
        }
        if stopped {
            keep(state, channel_id, "notice", None, "Stopped.").await;
            return;
        }
        let Ok(Some(channel)) = db::bot_channels::channel(&state.db, channel_id).await else {
            return;
        };
        let Ok(roster) = roster_bots(state, &channel).await else {
            return;
        };
        let Some(next) = next_bot(&text, done, &bot, &channel, &roster) else {
            return;
        };
        if turns >= channel.turn_limit {
            let notice =
                format!("Stopped after {turns} turns, the channel's limit. Post again to go on.");
            keep(state, channel_id, "notice", None, &notice).await;
            return;
        }
        bot = next;
    }
}

/// What bot `bot` is told in channel `channel`: its persona, then the
/// channel's name, its other bots and its instructions.
pub fn channel_instructions(bot: &BotRow, channel: &ChannelRow, others: &[String]) -> String {
    let mut text = crate::bot_chat::instructions(bot);
    text.push_str(&format!(
        "\n\nYou are answering in the channel \"{}\"",
        channel.name
    ));
    if others.is_empty() {
        text.push('.');
    } else {
        text.push_str(&format!(
            " with the other bots {}. Mention one as @Name to hand a question to it.",
            others.join(", ")
        ));
    }
    if channel.auto {
        text.push_str(&format!(
            "\n\nAuto mode is on: the bots take turns by themselves. When nothing more \
             is needed, end your reply with {DONE}."
        ));
    }
    text.push_str("\n\n");
    text.push_str(crate::bot_chat::SKILL_HINT);
    if !channel.instructions.trim().is_empty() {
        text.push_str("\n\nThe channel's instructions:\n");
        text.push_str(channel.instructions.trim());
    }
    text
}

/// The tools of a bot's session in a channel, if `session_id` is one.
pub(crate) async fn member_tools(
    state: &AppState,
    session_id: &str,
    folder: &std::path::Path,
) -> Option<ToolBox> {
    let (channel_id, bot_id) = db::bot_channels::session_member(&state.db, session_id)
        .await
        .ok()??;
    let channel = db::bot_channels::channel(&state.db, &channel_id)
        .await
        .ok()??;
    let bot = db::bots::bot(&state.db, &bot_id).await.ok()??;
    crate::bot_chat::engine_model(state, &bot);
    let others = others_in(state, &channel, &bot.id).await;
    let told = channel_instructions(&bot, &channel, &others);
    let told = crate::bot_memory::with_profile(state, &bot.id, told).await;
    Some(ToolBox::for_chat(folder).with_chat_instructions(Some(told)))
}

async fn others_in(state: &AppState, channel: &ChannelRow, bot_id: &str) -> Vec<String> {
    roster_bots(state, channel)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|b| b.id != bot_id)
        .map(|b| b.name)
        .collect()
}

/// The session bot `bot` answers `channel` in, opened for the agent and
/// made the first time with the bot's engine or model and approval mode.
async fn session_for(
    state: &AppState,
    channel: &ChannelRow,
    bot: &BotRow,
) -> Result<String, String> {
    if let Ok(Some(session)) =
        db::bot_channels::channel_session(&state.db, &channel.id, &bot.id).await
    {
        if services::projects::get_session(&state.db, &session)
            .await
            .is_ok()
        {
            crate::routes::ensure_open(state, &session).await;
            return Ok(session);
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
    let folder = PathBuf::from(&channel.folder);
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("cannot use {}: {e}", folder.display()))?;
    let session_id = db::new_id(&state.db).await.map_err(|e| e.to_string())?;
    let title = format!("{} in {}", bot.name, channel.name);
    db::bot_channels::add_channel_session(
        &state.db,
        &channel.id,
        &bot.id,
        &session_id,
        &channel.folder,
        &title,
        Some((
            choice.provider.as_str(),
            choice.model.as_str(),
            choice.effort.as_str(),
        )),
        services::projects::now_ms(),
    )
    .await
    .map_err(|e| e.to_string())?;
    let session = services::projects::get_session(&state.db, &session_id)
        .await
        .map_err(|e| e.to_string())?;
    let others = others_in(state, channel, &bot.id).await;
    let told = channel_instructions(bot, channel, &others);
    let told = crate::bot_memory::with_profile(state, &bot.id, told).await;
    let tools = ToolBox::for_chat(&folder).with_chat_instructions(Some(told));
    crate::projects::start_session(state, session, tools, &choice, approval_mode)
        .await
        .map_err(|e| format!("{e:?}"))?;
    Ok(session_id)
}

/// The message bot `bot_id` is sent: what was said in the channel since it
/// last spoke, with the newest message last.
pub fn prompt_for(bot_id: &str, bot_name: &str, transcript: &[(MessageRow, String)]) -> String {
    let since = transcript
        .iter()
        .rposition(|(m, _)| m.author == "bot" && m.bot_id.as_deref() == Some(bot_id))
        .map_or(0, |at| at + 1);
    let recent: Vec<_> = transcript[since..]
        .iter()
        .filter(|(m, _)| m.author != "notice")
        .collect();
    let recent = &recent[recent.len().saturating_sub(CONTEXT)..];
    let mut text = String::from("New in the channel since you last spoke:\n");
    for (message, who) in recent {
        text.push_str(&format!("{who}: {}\n", message.text.trim()));
    }
    text.push_str(&format!("\nReply to the newest message as {bot_name}."));
    text
}

/// Who wrote a transcript message.
fn author_name(message: &MessageRow, bots: &[BotRow]) -> String {
    match message.author.as_str() {
        "user" => "User".to_owned(),
        _ => message
            .bot_id
            .as_ref()
            .and_then(|id| bots.iter().find(|b| &b.id == id))
            .map_or_else(|| "A bot".to_owned(), |b| b.name.clone()),
    }
}

/// Has bot `bot_id` answer the channel's newest messages and answers its
/// reply, or why it could not.
async fn answer(state: &AppState, channel_id: &str, bot_id: &str) -> Result<String, String> {
    let channel = db::bot_channels::channel(&state.db, channel_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("the channel is gone")?;
    let bots = db::bots::bots(&state.db).await.map_err(|e| e.to_string())?;
    let bot = bots
        .iter()
        .find(|b| b.id == bot_id)
        .cloned()
        .ok_or("the bot is gone")?;
    let session = session_for(state, &channel, &bot)
        .await
        .map_err(|why| format!("{} could not start: {why}", bot.name))?;
    let rows = db::bot_channels::messages(&state.db, channel_id, 60)
        .await
        .map_err(|e| e.to_string())?;
    let transcript: Vec<(MessageRow, String)> = rows
        .into_iter()
        .map(|m| {
            let who = author_name(&m, &bots);
            (m, who)
        })
        .collect();
    let prompt = prompt_for(&bot.id, &bot.name, &transcript);
    run_turn(state, &session, &prompt)
        .await
        .map_err(|why| format!("{} could not answer: {why}", bot.name))
}

/// The text blocks of an assistant message's content.
fn text_blocks(content: &[serde_json::Value]) -> String {
    content
        .iter()
        .filter(|block| block.get("type").and_then(|t| t.as_str()) == Some("text"))
        .filter_map(|block| block.get("text").and_then(|t| t.as_str()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Sends `prompt` in `session` and waits for the turn to end, answering
/// the reply's last text.
pub(crate) async fn run_turn(
    state: &AppState,
    session: &str,
    prompt: &str,
) -> Result<String, String> {
    if let Err(err) = services::projects::record_message(&state.db, session, prompt).await {
        tracing::warn!(%err, %session, "cannot record the channel's message");
    }
    // Subscribed before the message is sent, so the turn's end is seen.
    let mut events = state.events.subscribe();
    state
        .agent
        .send_message(session, prompt)
        .map_err(|e| e.to_string())?;
    let mut reply = String::new();
    loop {
        let envelope = match events.recv().await {
            Ok(envelope) => envelope,
            Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => return Err("the server stopped".into()),
        };
        if envelope.event.session_id() != session {
            continue;
        }
        match envelope.event {
            SessionEvent::AssistantMessage { content, .. } => {
                let text = text_blocks(&content);
                if !text.trim().is_empty() {
                    reply = text;
                }
            }
            SessionEvent::TurnEnded { reason, .. } => {
                return match reason {
                    TurnEndReason::Completed if reply.trim().is_empty() => {
                        Err("the reply was empty".into())
                    }
                    TurnEndReason::Completed => Ok(reply.trim().to_owned()),
                    TurnEndReason::Interrupted => Err("it was stopped".into()),
                    TurnEndReason::Error { message, .. } => Err(message),
                };
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bot(id: &str, name: &str) -> BotRow {
        BotRow {
            id: id.into(),
            name: name.into(),
            persona: String::new(),
            model_provider: None,
            model_name: None,
            model_effort: None,
            folder: "/tmp".into(),
            approval_mode: "ask".into(),
            engine: "ingenious".into(),
            connected_apps: String::new(),
            session_id: None,
            created_at: 0,
            updated_at: 0,
            computer: "container".into(),
            computer_image: None,
        }
    }

    fn channel(rules: &str, default_bot: Option<&str>) -> ChannelRow {
        ChannelRow {
            id: "c1".into(),
            name: "Work".into(),
            instructions: "Be brief.".into(),
            folder: "/tmp/work".into(),
            roster: "b1,b2,b3".into(),
            rules: rules.into(),
            default_bot: default_bot.map(str::to_owned),
            auto: false,
            turn_limit: TURN_LIMIT,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn mentions_end_at_a_word_and_ignore_case() {
        assert!(mentions("ask @ada please", "Ada"));
        assert!(mentions("@ADA, hi", "ada"));
        assert!(!mentions("@adam hi", "Ada"));
        assert!(!mentions("ada hi", "Ada"));
        assert!(mentions("hey @Ada Lovelace!", "Ada Lovelace"));
    }

    #[test]
    fn a_mention_then_a_rule_then_the_default_then_the_first_bot_answers() {
        let roster = [
            bot("b1", "Ada"),
            bot("b2", "Ada Lovelace"),
            bot("b3", "Finn"),
        ];
        let rules = "invoice\tb3";
        let with_default = channel(rules, Some("b2"));
        assert_eq!(
            responder("@Ada Lovelace about the invoice", &with_default, &roster).as_deref(),
            Some("b2")
        );
        assert_eq!(
            responder("@ada about the invoice", &with_default, &roster).as_deref(),
            Some("b1")
        );
        assert_eq!(
            responder("the INVOICE is late", &with_default, &roster).as_deref(),
            Some("b3")
        );
        assert_eq!(
            responder("good morning", &with_default, &roster).as_deref(),
            Some("b2")
        );
        let plain = channel("", None);
        assert_eq!(
            responder("good morning", &plain, &roster).as_deref(),
            Some("b1")
        );
        assert_eq!(responder("hi", &plain, &[]), None);
    }

    #[test]
    fn a_bot_is_shown_what_was_said_since_it_last_spoke() {
        let row = |id: i64, author: &str, bot: Option<&str>, text: &str| MessageRow {
            id,
            channel_id: "c1".into(),
            author: author.into(),
            bot_id: bot.map(str::to_owned),
            text: text.into(),
            created_at: 0,
        };
        let transcript = vec![
            (row(1, "user", None, "old question"), "User".to_owned()),
            (row(2, "bot", Some("b1"), "old answer"), "Ada".to_owned()),
            (row(3, "user", None, "new question"), "User".to_owned()),
            (
                row(4, "notice", Some("b3"), "Finn could not answer"),
                "Finn".to_owned(),
            ),
        ];
        let prompt = prompt_for("b1", "Ada", &transcript);
        assert!(!prompt.contains("old question"));
        assert!(prompt.contains("User: new question"));
        assert!(!prompt.contains("could not answer"));
        assert!(prompt.ends_with("Reply to the newest message as Ada."));
        let fresh = prompt_for("b2", "Bo", &transcript);
        assert!(fresh.contains("User: old question"));
    }

    #[test]
    fn a_bot_hands_off_by_mention_and_auto_mode_goes_round_the_roster() {
        let roster = [bot("b1", "Ada"), bot("b2", "Finn"), bot("b3", "Mo")];
        let mut work = channel("", None);
        assert_eq!(
            next_bot("over to @Mo", false, "b1", &work, &roster).as_deref(),
            Some("b3")
        );
        // A bot mentioning itself hands to nobody.
        assert_eq!(next_bot("I am @Ada", false, "b1", &work, &roster), None);
        assert_eq!(next_bot("all set", false, "b1", &work, &roster), None);
        work.auto = true;
        assert_eq!(
            next_bot("all set", false, "b1", &work, &roster).as_deref(),
            Some("b2")
        );
        assert_eq!(
            next_bot("all set", false, "b3", &work, &roster).as_deref(),
            Some("b1")
        );
        assert_eq!(next_bot("@Mo look", true, "b1", &work, &roster), None);
        assert_eq!(next_bot("hi", false, "b1", &work, &roster[..1]), None);
    }

    #[test]
    fn done_marks_are_taken_out_of_replies() {
        assert_eq!(
            strip_done("All booked. [DONE]"),
            ("All booked.".to_owned(), true)
        );
        assert_eq!(strip_done("[done]"), (String::new(), true));
        assert_eq!(strip_done("Still going"), ("Still going".to_owned(), false));
    }

    #[test]
    fn a_bot_is_told_its_channel() {
        let text = channel_instructions(&bot("b1", "Ada"), &channel("", None), &["Finn".into()]);
        assert!(text.contains("channel \"Work\" with the other bots Finn"));
        assert!(text.ends_with("Be brief."));
    }

    /// Records each request's system prompt and replies "ok".
    #[derive(Default)]
    struct RecordingModel(std::sync::Mutex<Vec<String>>);

    impl agent::model::ModelClient for RecordingModel {
        fn stream(
            &self,
            request: agent::model::ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<agent::model::ModelEvent, agent::model::ModelError>>
        {
            self.0
                .lock()
                .unwrap()
                .push(request.system.unwrap_or_default());
            let (tx, rx) = tokio::sync::mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx
                    .send(Ok(agent::model::ModelEvent::TextDelta("ok".into())))
                    .await;
            });
            rx
        }
    }

    #[tokio::test]
    async fn the_picked_bot_answers_in_the_channel_transcript() {
        use serde_json::{json, Value};
        use tower::ServiceExt;

        crate::test_support::chat_data_dir();
        let model = Arc::new(RecordingModel::default());
        let events = services::EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: agent::Agent::new(model.clone(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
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
        let root = std::env::temp_dir().join(format!("ig-bot-channels-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut ids = Vec::new();
        for name in ["Ada", "Finn"] {
            let (status, bot) = call(
                "POST",
                "/api/bots".into(),
                json!({ "name": name, "folder": root.join(name), "persona": format!("I am {name}.") }),
            )
            .await;
            assert_eq!(status, StatusCode::CREATED, "{bot}");
            ids.push(bot["id"].as_str().unwrap().to_owned());
        }
        // A rule must name a bot in the channel.
        let (status, _) = call(
            "POST",
            "/api/bot-channels".into(),
            json!({ "name": "Work", "instructions": "", "roster": [ids[0]],
                    "rules": [{ "keyword": "bill", "bot_id": ids[1] }] }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let folder = root.join("work");
        let (status, channel) = call(
            "POST",
            "/api/bot-channels".into(),
            json!({ "name": "Work", "instructions": "Keep it short.", "folder": folder,
                    "roster": ids, "rules": [{ "keyword": "bill", "bot_id": ids[1] }],
                    "default_bot": ids[0] }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{channel}");
        let channel_id = channel["id"].as_str().unwrap().to_owned();
        assert!(folder.is_dir());

        let (status, posted) = call(
            "POST",
            format!("/api/bot-channels/{channel_id}/messages"),
            json!({ "text": "Who pays the bill?" }),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{posted}");
        let mut transcript = Value::Null;
        for _ in 0..500 {
            let (_, messages) = call(
                "GET",
                format!("/api/bot-channels/{channel_id}/messages"),
                Value::Null,
            )
            .await;
            if messages.as_array().is_some_and(|m| m.len() >= 2) {
                transcript = messages;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let messages = transcript.as_array().expect("the bot answered");
        assert_eq!(messages[0]["author"], "user");
        assert_eq!(messages[1]["author"], "bot", "{transcript}");
        assert_eq!(messages[1]["bot_name"], "Finn");
        assert_eq!(messages[1]["text"], "ok");
        assert!(messages[1]["session_id"].is_string());
        let system = model.0.lock().unwrap().last().cloned().unwrap();
        assert!(system.contains("I am Finn."), "{system}");
        assert!(system.contains("Keep it short."), "{system}");
        assert!(system.contains("the other bots Ada"), "{system}");

        // Auto mode: the bots take turns until the turn limit (#522).
        let (status, _) = call(
            "PUT",
            format!("/api/bot-channels/{channel_id}"),
            json!({ "name": "Work", "roster": ids, "auto": true, "turn_limit": 0 }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, edited) = call(
            "PUT",
            format!("/api/bot-channels/{channel_id}"),
            json!({ "name": "Work", "instructions": "Keep it short.", "roster": ids,
                    "auto": true, "turn_limit": 3 }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{edited}");
        assert_eq!(edited["auto"], true);
        let (status, _) = call(
            "POST",
            format!("/api/bot-channels/{channel_id}/messages"),
            json!({ "text": "Plan the week together" }),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        let mut transcript = Value::Null;
        for _ in 0..1000 {
            let (_, messages) = call(
                "GET",
                format!("/api/bot-channels/{channel_id}/messages"),
                Value::Null,
            )
            .await;
            if messages
                .as_array()
                .is_some_and(|m| m.last().is_some_and(|l| l["author"] == "notice"))
            {
                transcript = messages;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let messages = transcript
            .as_array()
            .expect("Auto mode stopped at the limit");
        let names: Vec<&str> = messages[3..6]
            .iter()
            .map(|m| m["bot_name"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(names, ["Ada", "Finn", "Ada"], "{transcript}");
        assert!(messages[6]["text"].as_str().unwrap().contains("3 turns"));
        let system = model.0.lock().unwrap().last().cloned().unwrap();
        assert!(system.contains("Auto mode is on"), "{system}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
