//! The Security Bot (PRD 2.0 §13, #552): each repository gets a bot from
//! the roster that works in the repository, sees its open findings and
//! helps triage them, answers questions and writes fixes. It always asks
//! before it changes a file or runs a command, so a fix it writes applies
//! only once approved. Its chat is the bot's chat, so it is kept.
//!
//! The bot comes with paid plans (#553): the plan is a setting, and on
//! Free and Starter the host refuses to open or ask the bot, while its
//! kept chats can still be read.

use std::sync::Arc;

use api_types::{
    ApprovalMode, AskSecurityBot, Bot, SecurityBotAccess, SecurityBotEntry, SetSecurityPlan,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{post, put},
    Json, Router,
};
use db::bots::{BotFields, BotRow};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/security/bot", post(ask).get(access))
        .route("/security/plan", put(set_plan))
}

/// The setting that keeps the plan.
const PLAN: &str = "plan";

/// The plans, cheapest first.
// The host's own names, not labels.
pub const PLANS: [&str; 5] = ["free", "starter", "pro", "team", "enterprise"];

/// The plan nothing has been saved for.
const DEFAULT_PLAN: &str = "free";

/// Whether `plan` unlocks the Security Bot: every paid plan above Starter.
pub fn unlocks(plan: &str) -> bool {
    matches!(plan, "pro" | "team" | "enterprise")
}

/// The saved plan, or Free.
async fn plan(state: &AppState) -> String {
    match db::get_setting(&state.db, PLAN).await {
        Ok(Some(plan)) if PLANS.contains(&plan.as_str()) => plan,
        Ok(_) => DEFAULT_PLAN.to_owned(),
        Err(err) => {
            tracing::warn!(%err, "cannot read the plan");
            DEFAULT_PLAN.to_owned()
        }
    }
}

async fn access_now(state: &AppState) -> Result<SecurityBotAccess, ApiFailure> {
    let plan = plan(state).await;
    let bots = db::security::security_bots(&state.db)
        .await
        .map_err(internal)?
        .into_iter()
        .map(|(repo, bot_id)| SecurityBotEntry { repo, bot_id })
        .collect();
    Ok(SecurityBotAccess {
        unlocked: unlocks(&plan),
        plan,
        plans: PLANS.iter().map(|p| (*p).to_owned()).collect(),
        bots,
    })
}

/// `GET /api/security/bot`: the plan, whether it unlocks the bot, and
/// each repository's bot.
async fn access(State(state): State<Arc<AppState>>) -> Result<Json<SecurityBotAccess>, ApiFailure> {
    Ok(Json(access_now(&state).await?))
}

/// `PUT /api/security/plan`: saves the plan.
async fn set_plan(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SetSecurityPlan>,
) -> Result<Json<SecurityBotAccess>, ApiFailure> {
    let chosen = body.plan.trim().to_lowercase();
    if !PLANS.contains(&chosen.as_str()) {
        return Err(bad_request(format!("unknown plan {chosen:?}")));
    }
    db::set_setting(&state.db, PLAN, &chosen)
        .await
        .map_err(internal)?;
    Ok(Json(access_now(&state).await?))
}

/// The most findings a chat is told about.
const MAX_FINDINGS: usize = 30;

/// Who the Security Bot is.
const PERSONA: &str = "You are the Security Bot for this repository. You help triage its \
security findings, answer questions about them and write fixes. Explain how serious a finding \
is here and why, and say plainly when it looks like a false positive. When you write a fix, \
keep it small and explain it; every change you make and every command you run waits for the \
user's approval, so describe what each one does before you ask. Never dismiss a finding \
yourself; suggest it and let the user decide in the Security Hub.";

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn bad_request(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text)
}

/// The bot's name: "Security Bot" and the repository's folder name, kept
/// to the roster's 60 characters.
fn name_for(repo: &str) -> String {
    let folder = std::path::Path::new(repo)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(repo);
    let name = format!("Security Bot ({folder})");
    if name.chars().count() <= 60 {
        name
    } else {
        let short: String = folder.chars().take(44).collect();
        format!("Security Bot ({short}…)")
    }
}

/// One line about an open finding, as the bot is told it.
fn finding_line(finding: &db::security::FindingRow) -> String {
    let mut line = format!(
        "- [{}] {} (id {}, found by {})",
        finding.severity, finding.title, finding.id, finding.scanner
    );
    match (&finding.path, finding.line) {
        (Some(path), Some(at)) => line.push_str(&format!(", {path}:{at}")),
        (Some(path), None) => line.push_str(&format!(", {path}")),
        _ => {}
    }
    if let Some(package) = &finding.package {
        line.push_str(&format!(", package {package}"));
        if let Some(version) = &finding.version {
            line.push_str(&format!(" {version}"));
        }
    }
    if let Some(fix) = &finding.fix {
        line.push_str(&format!(", suggested fix: {fix}"));
    }
    line
}

/// What a Security Bot's chat is told about its repository's open
/// findings, worst first; `None` for any other bot.
pub(crate) async fn findings_context(state: &AppState, bot: &BotRow) -> Option<String> {
    let repo = db::security::security_bot_repo(&state.db, &bot.id)
        .await
        .unwrap_or_else(|err| {
            tracing::warn!(%err, bot = %bot.id, "cannot look up the Security Bot's repository");
            None
        })?;
    let filter = db::security::FindingFilter {
        status: Some("open".into()),
        ..Default::default()
    };
    let rows = db::security::findings(&state.db, &filter, 1000)
        .await
        .unwrap_or_else(|err| {
            tracing::warn!(%err, "cannot read findings for the Security Bot");
            Vec::new()
        });
    let open: Vec<_> = rows.into_iter().filter(|f| f.repo == repo).collect();
    let mut text = format!("Open security findings in {repo}, worst first:\n");
    if open.is_empty() {
        text.push_str("None. Run a scan in the Security Hub to look for some.");
        return Some(text);
    }
    for finding in open.iter().take(MAX_FINDINGS) {
        text.push_str(&finding_line(finding));
        text.push('\n');
    }
    if open.len() > MAX_FINDINGS {
        text.push_str(&format!(
            "and {} more that are less severe.",
            open.len() - MAX_FINDINGS
        ));
    }
    Some(text.trim_end().to_owned())
}

/// Repository `repo`'s Security Bot, made the first time. It always asks
/// before changes, whatever it was edited to.
async fn bot_for(state: &AppState, repo: &str) -> Result<BotRow, ApiFailure> {
    if let Some(id) = db::security::security_bot(&state.db, repo)
        .await
        .map_err(internal)?
    {
        if let Some(bot) = db::bots::bot(&state.db, &id).await.map_err(internal)? {
            return Ok(bot);
        }
    }
    let id = crate::bots::uuid_like();
    let name = name_for(repo);
    let fields = BotFields {
        name: &name,
        persona: PERSONA,
        model: None,
        folder: repo,
        approval_mode: ApprovalMode::Ask.as_str(),
        engine: crate::bots::DEFAULT_ENGINE,
        connected_apps: "",
        ..Default::default()
    };
    let now = services::projects::now_ms();
    db::bots::add_bot(&state.db, &id, &fields, now)
        .await
        .map_err(internal)?;
    db::security::set_security_bot(&state.db, repo, &id, now)
        .await
        .map_err(internal)?;
    crate::bots::found(state, &id).await
}

/// The question a chat is asked about `finding`.
fn question(finding: &api_types::SecurityFinding) -> String {
    let details = crate::security::fix_message(finding);
    let details = details.split_once('\n').map_or("", |(_, rest)| rest);
    format!(
        "Help me with this security finding: how serious is it here, is it a false \
         positive, and how would you fix it? Ask before you change anything.\n{details}"
    )
}

/// `POST /api/security/bot`: the repository's Security Bot, made the
/// first time. Its chat opens again with the findings as they are now when
/// it is not working. Naming a finding asks the bot about it in its chat.
async fn ask(
    State(state): State<Arc<AppState>>,
    Json(body): Json<AskSecurityBot>,
) -> Result<Json<Bot>, ApiFailure> {
    if !unlocks(&plan(&state).await) {
        return Err(ApiFailure::new(
            StatusCode::FORBIDDEN,
            "the Security Bot comes with the Pro, Team and Enterprise plans",
        ));
    }
    let finding = match body.finding_id.as_deref() {
        Some(id) => Some(crate::security::found(&state, id).await?),
        None => None,
    };
    let repo = match (&finding, body.repo.as_deref().map(str::trim)) {
        (Some(finding), _) => finding.repo.clone(),
        (None, Some(repo)) if !repo.is_empty() => repo.to_owned(),
        _ => return Err(bad_request("name a repository or a finding")),
    };
    let opened = services::projects::all_projects(&state.db)
        .await?
        .into_iter()
        .any(|p| p.path == repo);
    if !opened {
        return Err(bad_request("open this repository to ask its Security Bot"));
    }
    let bot = bot_for(&state, &repo).await?;
    if let Some(session) = bot.session_id.as_deref() {
        // A chat that is not working opens again with today's findings.
        if state.agent.is_open(session) && !state.agent.is_running(session) {
            state.agent.close_session(session);
        }
    }
    if let Some(finding) = finding {
        let Json(session) =
            crate::bot_chat::open_chat(State(state.clone()), Path(bot.id.clone())).await?;
        if !state.agent.is_running(&session.id) {
            let message = question(&finding);
            if let Err(err) =
                services::projects::record_message(&state.db, &session.id, &message).await
            {
                tracing::warn!(%err, session = %session.id, "cannot record the question");
            }
            if let Err(err) = state.agent.send_message(&session.id, &message) {
                tracing::warn!(%err, session = %session.id, "cannot ask the Security Bot");
            }
        }
    }
    let bot = crate::bots::found(&state, &bot.id).await?;
    Ok(Json(crate::bots::bot_of(&state, bot)))
}

/// Refuses to let a Security Bot stop asking before changes.
pub(crate) async fn check_edit(
    state: &AppState,
    bot_id: &str,
    approval_mode: ApprovalMode,
) -> Result<(), ApiFailure> {
    if approval_mode == ApprovalMode::Ask {
        return Ok(());
    }
    let repo = db::security::security_bot_repo(&state.db, bot_id)
        .await
        .map_err(internal)?;
    if repo.is_some() {
        return Err(bad_request(
            "the Security Bot asks before every change, so its fixes apply only once approved",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use agent::Agent;
    use axum::{body::Body, http::Request};
    use services::EventService;
    use tower::ServiceExt;

    use super::*;

    async fn state() -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        })
    }

    #[test]
    fn only_paid_plans_above_starter_unlock_the_bot() {
        let unlocked: Vec<_> = PLANS.iter().filter(|p| unlocks(p)).collect();
        assert_eq!(unlocked, [&"pro", &"team", &"enterprise"]);
    }

    #[test]
    fn names_stay_within_the_roster_limit() {
        assert_eq!(name_for("/src/shop"), "Security Bot (shop)");
        let long = format!("/src/{}", "a".repeat(80));
        assert!(name_for(&long).chars().count() <= 60);
    }

    #[tokio::test]
    async fn a_repository_gets_one_security_bot_that_sees_its_open_findings() {
        let state = state().await;
        let repo: PathBuf =
            std::env::temp_dir().join(format!("secbot-{}", crate::bots::uuid_like()));
        std::fs::create_dir_all(&repo).unwrap();
        git::init(&repo).unwrap();
        let repo_text = repo.display().to_string();
        services::projects::open_project(&state.db, &repo_text)
            .await
            .unwrap();
        for (title, severity, repo) in [
            ("Old lodash", "high", repo_text.as_str()),
            ("Elsewhere", "critical", "/elsewhere"),
        ] {
            db::security::record_finding(
                &state.db,
                &db::security::NewFinding {
                    kind: "finding",
                    repo,
                    scanner: "osv",
                    severity,
                    title,
                    ..Default::default()
                },
                1,
            )
            .await
            .unwrap();
        }
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());
        let ask = |body: serde_json::Value| {
            Request::post("/api/security/bot")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let locked = app
            .clone()
            .oneshot(ask(serde_json::json!({ "repo": repo_text })))
            .await
            .unwrap();
        assert_eq!(
            locked.status(),
            StatusCode::FORBIDDEN,
            "Free has no Security Bot"
        );
        for (plan, status) in [("gold", StatusCode::BAD_REQUEST), ("pro", StatusCode::OK)] {
            let saved = app
                .clone()
                .oneshot(
                    Request::put("/api/security/plan")
                        .header("content-type", "application/json")
                        .body(Body::from(serde_json::json!({ "plan": plan }).to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(saved.status(), status);
        }
        let first = app
            .clone()
            .oneshot(ask(serde_json::json!({ "repo": repo_text })))
            .await
            .unwrap();
        assert_eq!(first.status(), StatusCode::OK);
        let again = app
            .clone()
            .oneshot(ask(serde_json::json!({ "repo": repo_text })))
            .await
            .unwrap();
        assert_eq!(again.status(), StatusCode::OK);
        let bots = db::bots::bots(&state.db).await.unwrap();
        assert_eq!(bots.len(), 1, "one bot per repository");
        let bot = &bots[0];
        assert_eq!(bot.approval_mode, "ask");
        assert_eq!(bot.folder, repo_text);
        let context = findings_context(&state, bot).await.unwrap();
        assert!(context.contains("Old lodash"));
        assert!(!context.contains("Elsewhere"));
        let seen = access_now(&state).await.unwrap();
        assert!(seen.unlocked);
        assert_eq!(seen.plan, "pro");
        assert_eq!(seen.bots.len(), 1);
        assert_eq!(seen.bots[0].bot_id, bot.id);
        assert!(check_edit(&state, &bot.id, ApprovalMode::FullAuto)
            .await
            .is_err());

        let unknown = app
            .oneshot(ask(serde_json::json!({ "repo": "/not/opened" })))
            .await
            .unwrap();
        assert_eq!(unknown.status(), StatusCode::BAD_REQUEST);
        std::fs::remove_dir_all(&repo).ok();
    }
}
