//! Every bot action, audited (PRD 2.0 §9, #533): each tool call a bot's
//! session makes, each approval it asks for and how the user answered, and
//! each message it sends outside the app through a gateway. The bot's page
//! shows the log and downloads it as CSV.

use std::sync::Arc;

use api_types::{ApprovalDecision, BotAuditEntry, SessionEvent};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::header,
    response::Response,
    routing::get,
    Json, Router,
};
use db::bot_audit::AuditRow;
use serde::Deserialize;
use tokio::sync::broadcast;

use crate::{projects::ApiFailure, state::AppState};

/// The most characters of a call's arguments or a message an entry keeps.
const DETAIL: usize = 500;

/// Entries one page shows, unless the request asks for fewer.
const PAGE: i64 = 50;

/// The most entries one page or one export holds.
const MOST: i64 = 10_000;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/bots/{id}/audit", get(list))
        .route("/bots/{id}/audit/export", get(export))
}

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

/// `text` cut to [`DETAIL`] characters.
fn short(text: &str) -> String {
    let mut out: String = text.chars().take(DETAIL).collect();
    if text.chars().count() > DETAIL {
        out.push('…');
    }
    out
}

/// What an approval was asked for: the command, the file, or its kind.
fn asked_for(kind: &api_types::ApprovalKind, command: Option<&str>, path: Option<&str>) -> String {
    command
        .or(path)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{kind:?}").to_lowercase())
}

fn decision(decision: &ApprovalDecision) -> &'static str {
    match decision {
        ApprovalDecision::Approve => "approval_approve",
        ApprovalDecision::Deny => "approval_deny",
        ApprovalDecision::AlwaysAllow => "approval_always_allow",
    }
}

/// The entry `event` makes for a bot, without its bot or time; `None` for
/// an event that is not audited.
fn entry_of(event: &SessionEvent) -> Option<AuditRow> {
    let (session_id, call_id, actor, action, target, detail) = match event {
        SessionEvent::ToolCall {
            session_id,
            call_id,
            name,
            args,
            ..
        } => (
            session_id,
            call_id,
            "bot",
            "tool_call".to_owned(),
            name.clone(),
            short(&args.to_string()),
        ),
        SessionEvent::ApprovalRequested {
            session_id,
            call_id,
            kind,
            command,
            path,
            ..
        } => (
            session_id,
            call_id,
            "bot",
            "approval_requested".to_owned(),
            short(&asked_for(kind, command.as_deref(), path.as_deref())),
            String::new(),
        ),
        SessionEvent::ApprovalResolved {
            session_id,
            call_id,
            decision: answer,
        } => (
            session_id,
            call_id,
            "user",
            decision(answer).to_owned(),
            String::new(),
            String::new(),
        ),
        _ => return None,
    };
    Some(AuditRow {
        session_id: Some(session_id.clone()),
        call_id: Some(call_id.clone()),
        actor: actor.to_owned(),
        action,
        target,
        detail,
        ..Default::default()
    })
}

/// Records `event` when a bot's session made it.
pub(crate) async fn record(state: &AppState, event: &SessionEvent, now: i64) {
    let Some(mut entry) = entry_of(event) else {
        return;
    };
    let session_id = entry.session_id.clone().unwrap_or_default();
    let bot = match db::bots::owner_of_session(&state.db, &session_id).await {
        Ok(Some(bot)) => bot,
        Ok(None) => return,
        Err(err) => {
            tracing::warn!(%err, %session_id, "cannot look up the session's bot");
            return;
        }
    };
    // An answer names what it answered.
    if entry.actor == "user" {
        if let Some(call_id) = entry.call_id.as_deref() {
            if let Ok(Some(asked)) = db::bot_audit::asked(&state.db, call_id).await {
                entry.target = asked.target;
            }
        }
    }
    entry.bot_id = bot.id;
    entry.at = now;
    if let Err(err) = db::bot_audit::add(&state.db, &entry).await {
        tracing::warn!(%err, %session_id, "cannot audit a bot action");
    }
}

/// Records that bot `bot_id` sent `text` to `target` outside the app.
pub(crate) async fn record_sent(state: &AppState, bot_id: &str, target: String, text: &str) {
    let entry = AuditRow {
        bot_id: bot_id.to_owned(),
        actor: "bot".into(),
        action: "message_sent".into(),
        target,
        detail: short(text),
        at: services::projects::now_ms(),
        ..Default::default()
    };
    if let Err(err) = db::bot_audit::add(&state.db, &entry).await {
        tracing::warn!(%err, %bot_id, "cannot audit a sent message");
    }
}

/// Audits bot actions as their sessions publish them.
pub fn spawn(state: Arc<AppState>) {
    let mut rx = state.events.subscribe();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(envelope) => {
                    record(&state, &envelope.event, services::projects::now_ms()).await;
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "the bot audit fell behind; session events dropped");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

fn shown(row: AuditRow) -> BotAuditEntry {
    BotAuditEntry {
        id: row.id,
        session_id: row.session_id,
        actor: row.actor,
        action: row.action,
        target: row.target,
        detail: row.detail,
        at: row.at,
    }
}

#[derive(Deserialize)]
struct PageQuery {
    before: Option<i64>,
    limit: Option<i64>,
}

/// `GET /api/bots/{id}/audit?before=&limit=`: the bot's entries, newest
/// first. A bot that was deleted keeps its log, so the bot need not exist.
async fn list(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Vec<BotAuditEntry>>, ApiFailure> {
    let limit = query.limit.unwrap_or(PAGE).clamp(1, MOST);
    let rows = db::bot_audit::list(&state.db, &id, query.before, limit)
        .await
        .map_err(internal)?;
    Ok(Json(rows.into_iter().map(shown).collect()))
}

fn csv_field(text: &str) -> String {
    // A leading = + - @ would run as a formula in a spreadsheet.
    let safe = if text.starts_with(['=', '+', '-', '@']) {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// The log as CSV, newest first.
pub fn csv(rows: &[AuditRow]) -> String {
    let mut out = String::from("time,actor,action,target,detail,session\n");
    for row in rows {
        let at = jiff::Timestamp::from_millisecond(row.at)
            .map(|t| t.to_string())
            .unwrap_or_default();
        let fields = [
            at.as_str(),
            row.actor.as_str(),
            row.action.as_str(),
            row.target.as_str(),
            row.detail.as_str(),
            row.session_id.as_deref().unwrap_or(""),
        ];
        let line: Vec<String> = fields.iter().map(|f| csv_field(f)).collect();
        out.push_str(&line.join(","));
        out.push('\n');
    }
    out
}

/// `GET /api/bots/{id}/audit/export`: the bot's whole log as a CSV
/// download.
async fn export(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, ApiFailure> {
    let rows = db::bot_audit::list(&state.db, &id, None, MOST)
        .await
        .map_err(internal)?;
    let file: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    Response::builder()
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"bot-{file}-audit.csv\""),
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(csv(&rows)))
        .map_err(internal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_call_and_an_answer_make_entries_and_other_events_none() {
        let call = SessionEvent::ToolCall {
            session_id: "s1".into(),
            call_id: "c1".into(),
            name: "shell".into(),
            args: serde_json::json!({ "command": "ls" }),
            turn: 1,
            step: 1,
        };
        let entry = entry_of(&call).unwrap();
        assert_eq!(
            (
                entry.actor.as_str(),
                entry.action.as_str(),
                entry.target.as_str()
            ),
            ("bot", "tool_call", "shell")
        );
        assert!(entry.detail.contains("\"ls\""), "{}", entry.detail);
        let answer = SessionEvent::ApprovalResolved {
            session_id: "s1".into(),
            call_id: "c1".into(),
            decision: ApprovalDecision::Deny,
        };
        let entry = entry_of(&answer).unwrap();
        assert_eq!(
            (entry.actor.as_str(), entry.action.as_str()),
            ("user", "approval_deny")
        );
        let other = SessionEvent::SessionTitle {
            session_id: "s1".into(),
            title: "x".into(),
            source: api_types::TitleSource::User,
        };
        assert!(entry_of(&other).is_none());
        assert_eq!(short(&"a".repeat(DETAIL + 5)).chars().count(), DETAIL + 1);
    }

    async fn state_with_bot() -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let events = services::EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: agent::Agent::new(Arc::new(Silent), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let fields = db::bots::BotFields {
            name: "Ada",
            folder: "/tmp/ada",
            approval_mode: "ask",
            engine: "ingenious",
            ..Default::default()
        };
        db::bots::add_bot(&state.db, "b1", &fields, 1)
            .await
            .unwrap();
        db::bots::set_bot_session(&state.db, "b1", Some("s1"))
            .await
            .unwrap();
        state
    }

    struct Silent;

    impl agent::model::ModelClient for Silent {
        fn stream(
            &self,
            _: agent::model::ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<agent::model::ModelEvent, agent::model::ModelError>>
        {
            tokio::sync::mpsc::channel(1).1
        }
    }

    #[tokio::test]
    async fn a_bot_s_calls_and_approvals_are_audited_and_exported() {
        let state = state_with_bot().await;
        let call = |session: &str, id: &str| SessionEvent::ToolCall {
            session_id: session.into(),
            call_id: id.into(),
            name: "shell".into(),
            args: serde_json::json!({ "command": "cargo test" }),
            turn: 1,
            step: 1,
        };
        record(&state, &call("s1", "c1"), 10).await;
        record(&state, &call("not-a-bot", "c9"), 11).await;
        let asked = SessionEvent::ApprovalRequested {
            session_id: "s1".into(),
            call_id: "c1".into(),
            kind: api_types::ApprovalKind::Command,
            command: Some("cargo test".into()),
            path: None,
            diff: None,
            skill_folders: Vec::new(),
            skill_update: false,
            package_warnings: Vec::new(),
        };
        record(&state, &asked, 12).await;
        let answer = SessionEvent::ApprovalResolved {
            session_id: "s1".into(),
            call_id: "c1".into(),
            decision: ApprovalDecision::Approve,
        };
        record(&state, &answer, 13).await;
        record_sent(&state, "b1", "telegram:42".into(), "Done.").await;

        let Json(entries) = list(
            State(state.clone()),
            Path("b1".into()),
            Query(PageQuery {
                before: None,
                limit: None,
            }),
        )
        .await
        .unwrap();
        let seen: Vec<(&str, &str, &str)> = entries
            .iter()
            .map(|e| (e.actor.as_str(), e.action.as_str(), e.target.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                ("bot", "message_sent", "telegram:42"),
                ("user", "approval_approve", "cargo test"),
                ("bot", "approval_requested", "cargo test"),
                ("bot", "tool_call", "shell"),
            ]
        );
        assert_eq!(entries[3].at, 10);
        assert_eq!(entries[3].session_id.as_deref(), Some("s1"));

        // The whole log downloads as CSV.
        let response = export(State(state.clone()), Path("b1".into()))
            .await
            .unwrap();
        assert_eq!(
            response.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"bot-b1-audit.csv\""
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert_eq!(text.lines().count(), 5, "{text}");
        assert!(
            text.contains(",user,approval_approve,cargo test,"),
            "{text}"
        );

        // The log outlives its bot.
        db::bots::remove_bot(&state.db, "b1").await.unwrap();
        assert_eq!(
            db::bot_audit::list(&state.db, "b1", None, 10)
                .await
                .unwrap()
                .len(),
            4
        );
    }

    #[test]
    fn the_csv_quotes_what_it_must_and_defuses_formulas() {
        let rows = [AuditRow {
            actor: "bot".into(),
            action: "message_sent".into(),
            target: "telegram:42".into(),
            detail: "=SUM(1), \"hi\"".into(),
            at: 0,
            ..Default::default()
        }];
        let text = csv(&rows);
        assert_eq!(
            text,
            "time,actor,action,target,detail,session\n\
             1970-01-01T00:00:00Z,bot,message_sent,telegram:42,\"'=SUM(1), \"\"hi\"\"\",\n"
        );
    }
}
