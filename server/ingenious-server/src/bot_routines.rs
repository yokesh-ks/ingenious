//! Bot routines (PRD 2.0 §9, §10, #523): scheduled tasks that deliver into
//! a bot's chat, run by the host's scheduler with the bot's model. A new
//! routine starts paused, so nothing runs until the user resumes it on the
//! bot's page or in Scheduled.

use std::sync::Arc;

use api_types::{CreateBotRoutine, CreateScheduleRequest, Schedule, ScheduleTarget};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use services::{projects::now_ms, schedules};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route(
        "/bots/{id}/routines",
        get(list_routines).post(create_routine),
    )
}

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

/// `GET /api/bots/{id}/routines`: the bot's routines, oldest first. A
/// routine deleted in Scheduled is left out.
async fn list_routines(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<Schedule>>, ApiFailure> {
    crate::bots::found(&state, &id).await?;
    let ids = db::bot_routines::routines(&state.db, &id)
        .await
        .map_err(internal)?;
    let mut all = schedules::list_schedules(&state.db).await?;
    all.retain(|s| ids.contains(&s.id));
    all.sort_by_key(|s| ids.iter().position(|id| id == &s.id));
    Ok(Json(all))
}

/// `POST /api/bots/{id}/routines`: a scheduled task that delivers into the
/// bot's chat, made the first time if need be, with the model that chat
/// talks to. It is paused from the start.
async fn create_routine(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<CreateBotRoutine>,
) -> Result<(StatusCode, Json<Schedule>), ApiFailure> {
    let bot = crate::bots::found(&state, &id).await?;
    let Json(chat) = crate::bot_chat::open_chat(State(state.clone()), Path(id.clone())).await?;
    let model = crate::bot_chat::engine_model(&state, &bot)
        .or(chat.model)
        .or_else(|| crate::bots::bot_of(&state, bot.clone()).model)
        .or_else(|| state.agent.providers().catalog().default)
        .ok_or_else(|| {
            ApiFailure::new(
                StatusCode::CONFLICT,
                "set up a model in Settings before giving the bot a routine",
            )
        })?;
    crate::schedules::check_model(&state, &model)?;
    let request = CreateScheduleRequest {
        name: body.name,
        prompt: body.prompt,
        rule: body.rule,
        model,
        folder_id: None,
        target: Some(ScheduleTarget::Session {
            session_id: chat.id,
        }),
    };
    let now = now_ms();
    let made =
        schedules::create_schedule(&state.db, &request, now, &schedules::local_zone()).await?;
    let paused = schedules::pause_schedule(&state.db, &made.id).await?;
    db::bot_routines::add_routine(&state.db, &paused.id, &bot.id, now)
        .await
        .map_err(internal)?;
    Ok((StatusCode::CREATED, Json(paused)))
}

/// After bot `bot_id` is removed: its routines are paused, so they stop
/// delivering into its chat, and forgotten. They stay in Scheduled.
pub(crate) async fn forget_bot(state: &AppState, bot_id: &str) {
    let ids = db::bot_routines::routines(&state.db, bot_id)
        .await
        .unwrap_or_default();
    for id in ids {
        if let Err(err) = schedules::pause_schedule(&state.db, &id).await {
            tracing::debug!(?err, schedule = %id, "cannot pause a removed bot's routine");
        }
    }
    if let Err(err) = db::bot_routines::forget_bot(&state.db, bot_id).await {
        tracing::warn!(%err, %bot_id, "cannot forget the bot's routines");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use tower::ServiceExt;

    #[tokio::test]
    async fn a_bot_routine_delivers_into_its_chat_and_starts_paused() {
        crate::test_support::chat_data_dir();
        let state =
            crate::schedules::tests::state_with(Arc::new(crate::schedules::tests::Done)).await;
        let app = Router::new()
            .nest(
                "/api",
                crate::bots::router()
                    .merge(crate::bot_chat::router())
                    .merge(router()),
            )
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
        let folder = std::env::temp_dir().join(format!("ig-bot-routines-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (status, bot) = call(
            "POST",
            "/api/bots".into(),
            json!({ "name": "Ada", "folder": folder }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{bot}");
        let bot_id = bot["id"].as_str().unwrap().to_owned();
        let (status, routine) = call(
            "POST",
            format!("/api/bots/{bot_id}/routines"),
            json!({ "name": "Morning notes", "prompt": "Sum up yesterday",
                    "rule": { "kind": "daily", "hour": 9, "minute": 0 } }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{routine}");
        assert_eq!(routine["paused"], true);
        assert_eq!(routine["state"], "paused");
        let chat = db::bots::bot(&state.db, &bot_id)
            .await
            .unwrap()
            .unwrap()
            .session_id
            .expect("the bot's chat was made");
        assert_eq!(routine["target"]["kind"], "session");
        assert_eq!(routine["target"]["session_id"], chat.as_str());

        let (status, listed) =
            call("GET", format!("/api/bots/{bot_id}/routines"), Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(listed.as_array().unwrap().len(), 1);
        assert_eq!(listed[0]["name"], "Morning notes");

        let (status, _) = call("DELETE", format!("/api/bots/{bot_id}"), Value::Null).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(db::bot_routines::routines(&state.db, &bot_id)
            .await
            .unwrap()
            .is_empty());
        let kept = schedules::get_schedule(&state.db, routine["id"].as_str().unwrap())
            .await
            .unwrap();
        assert!(kept.paused);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
