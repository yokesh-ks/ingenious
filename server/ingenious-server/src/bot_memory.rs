//! What a bot has learned (PRD 2.0 §9, #531): its profile of the user,
//! the memory entries its sessions saved, and a search of what was said
//! in its sessions. The user reads and edits all of it on the bot's page.

use std::{collections::HashSet, sync::Arc};

use api_types::{BotMemory, BotSessionMatch, MemoryEntry, SaveBotProfile, SaveMemoryEntry};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, put},
    Json, Router,
};
use serde::Deserialize;
use services::agent_memory;

use crate::{projects::ApiFailure, state::AppState};

/// The most text a profile may hold.
pub const MAX_PROFILE: usize = 4000;

/// The most sessions one search returns.
const FOUND: usize = 20;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/bots/{id}/memory", get(read))
        .route("/bots/{id}/profile", put(save_profile))
        .route(
            "/bots/{id}/memory/{entry}",
            put(edit_entry).delete(delete_entry),
        )
        .route("/bots/{id}/sessions/search", get(search))
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

/// The sessions bot `id` works in: its chat, its gateway chats and its
/// channel sessions.
async fn sessions(state: &AppState, id: &str) -> Result<HashSet<String>, ApiFailure> {
    Ok(db::bots::sessions_of_bot(&state.db, id)
        .await
        .map_err(internal)?
        .into_iter()
        .collect())
}

/// The entries saved in bot `id`'s sessions, newest first.
async fn entries(state: &AppState, id: &str) -> Result<Vec<MemoryEntry>, ApiFailure> {
    let mine = sessions(state, id).await?;
    let days = crate::rules::rules(state).config().memory_retention_days;
    let now = services::projects::now_ms();
    Ok(agent_memory::list(&state.db, days, now)
        .await?
        .into_iter()
        .filter(|e| e.session_id.as_ref().is_some_and(|s| mine.contains(s)))
        .collect())
}

/// What the bot's sessions are told about the user; `None` without a
/// profile.
pub(crate) async fn profile_context(state: &AppState, bot_id: &str) -> Option<String> {
    let profile = db::bot_profiles::profile(&state.db, bot_id)
        .await
        .unwrap_or_else(|err| {
            tracing::warn!(%err, %bot_id, "cannot read the bot's profile");
            String::new()
        });
    (!profile.trim().is_empty()).then(|| format!("What you know about the user:\n{profile}"))
}

/// `text` with the bot's profile after it, when it has one.
pub(crate) async fn with_profile(state: &AppState, bot_id: &str, text: String) -> String {
    match profile_context(state, bot_id).await {
        Some(profile) => format!("{text}\n\n{profile}"),
        None => text,
    }
}

/// Closes bot `id`'s sessions that are open and idle, so each opens again
/// with the new profile; a running one takes it once it opens again.
async fn reopen_idle(state: &AppState, id: &str) {
    let Ok(sessions) = db::bots::sessions_of_bot(&state.db, id).await else {
        return;
    };
    for session_id in sessions {
        if state.agent.is_open(&session_id) && !state.agent.is_running(&session_id) {
            state.agent.close_session(&session_id);
        }
    }
}

async fn memory(state: &AppState, id: &str) -> ApiResult<BotMemory> {
    Ok(Json(BotMemory {
        profile: db::bot_profiles::profile(&state.db, id)
            .await
            .map_err(internal)?,
        entries: entries(state, id).await?,
    }))
}

/// `GET /api/bots/{id}/memory`.
async fn read(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> ApiResult<BotMemory> {
    crate::bots::found(&state, &id).await?;
    memory(&state, &id).await
}

/// `PUT /api/bots/{id}/profile`: the user's edit of the bot's profile,
/// which the bot's sessions are told from their next turn.
async fn save_profile(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveBotProfile>,
) -> ApiResult<BotMemory> {
    crate::bots::found(&state, &id).await?;
    let profile = body.profile.trim();
    if profile.chars().count() > MAX_PROFILE {
        return Err(ApiFailure::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("a bot's profile holds at most {MAX_PROFILE} characters"),
        )
        .code("bot_profile_too_long")
        .param("limit", MAX_PROFILE.to_string()));
    }
    db::bot_profiles::set_profile(&state.db, &id, profile, services::projects::now_ms())
        .await
        .map_err(internal)?;
    reopen_idle(&state, &id).await;
    memory(&state, &id).await
}

/// Entry `entry` when one of bot `id`'s sessions saved it.
async fn owned(state: &AppState, id: &str, entry: &str) -> Result<(), ApiFailure> {
    crate::bots::found(state, id).await?;
    if entries(state, id).await?.iter().any(|e| e.id == entry) {
        Ok(())
    } else {
        Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            "this bot did not save that memory entry",
        )
        .code("bot_memory_not_found"))
    }
}

async fn edit_entry(
    State(state): State<Arc<AppState>>,
    Path((id, entry)): Path<(String, String)>,
    Json(body): Json<SaveMemoryEntry>,
) -> ApiResult<MemoryEntry> {
    owned(&state, &id, &entry).await?;
    let now = services::projects::now_ms();
    Ok(Json(
        agent_memory::update(&state.db, &entry, &body.text, now).await?,
    ))
}

async fn delete_entry(
    State(state): State<Arc<AppState>>,
    Path((id, entry)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    owned(&state, &id, &entry).await?;
    agent_memory::delete(&state.db, &entry).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: String,
}

/// `GET /api/bots/{id}/sessions/search?q=`: the bot's sessions whose
/// messages match `q`, best first.
async fn search(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Vec<BotSessionMatch>> {
    crate::bots::found(&state, &id).await?;
    let Some(log) = state.events.log() else {
        return Ok(Json(Vec::new()));
    };
    let mine = sessions(&state, &id).await?;
    if mine.is_empty() {
        return Ok(Json(Vec::new()));
    }
    let now = services::projects::now_ms();
    // Search widely, since other sessions may match better than the bot's.
    let found = services::session_search::search(&state.db, log, &query.q, FOUND * 10, now)
        .await
        .map_err(internal)?;
    Ok(Json(
        found
            .into_iter()
            .filter(|f| mine.contains(&f.session.id))
            .take(FOUND)
            .map(|f| BotSessionMatch {
                path: services::session_search::path(&f.session),
                session_id: f.session.id,
                title: f.session.title,
                updated_at: f.session.updated_at,
                excerpt: f
                    .excerpts
                    .into_iter()
                    .next()
                    .map(|e| e.parts)
                    .unwrap_or_default(),
            })
            .collect(),
    ))
}
