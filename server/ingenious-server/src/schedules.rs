//! Scheduled chats (PRD §6.2 Scheduled chats): their HTTP API and the
//! scheduler that starts each run as a new Full-auto chat at its due time.

use std::{collections::HashMap, sync::Arc, time::Duration};

use agent::model::ModelError;
use api_types::{
    ApprovalMode, CreateFromTemplateRequest, CreateScheduleRequest, PresentedFile, PresentedFiles,
    Schedule, ScheduleRun, ScheduleRunStatus, ScheduleTarget, ScheduleTemplate, SessionEvent,
    SessionModel, TurnEndReason, UpdateScheduleRequest,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use db::schedules::NewRun;
use services::{
    projects::now_ms,
    schedules::{self, ScheduleError, TimeZone},
};
use tokio::sync::{broadcast::error::RecvError, Notify};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/schedules", get(list_schedules).post(create_schedule))
        .route("/schedules/templates", get(list_templates))
        .route("/schedules/templates/{id}", post(create_from_template))
        .route(
            "/schedules/{id}",
            axum::routing::patch(update_schedule).delete(delete_schedule),
        )
        .route("/schedules/{id}/runs", get(list_runs))
        .route("/schedules/{id}/pause", post(pause_schedule))
        .route("/schedules/{id}/resume", post(resume_schedule))
        .route("/schedules/{id}/end", post(end_schedule))
        .route("/schedules/{id}/run", post(run_now))
        .route("/schedules/{id}/runs/{run_id}/retry", post(retry_run))
}

impl From<ScheduleError> for ApiFailure {
    fn from(err: ScheduleError) -> Self {
        let status = match &err {
            ScheduleError::NotFound => StatusCode::NOT_FOUND,
            ScheduleError::Invalid(_) => StatusCode::BAD_REQUEST,
            ScheduleError::Conflict(_) => StatusCode::CONFLICT,
            ScheduleError::Db(e) => {
                tracing::error!(error = %e, "database error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiFailure::new(status, err.to_string())
    }
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

/// Refuses a model no configured provider can serve: a provider without a
/// key is a conflict the user fixes in Settings.
pub(crate) fn check_model(state: &AppState, model: &SessionModel) -> Result<(), ApiFailure> {
    state
        .agent
        .providers()
        .check_usable(&model.into())
        .map_err(|err| {
            let status = match err {
                ModelError::MissingApiKey { .. } | ModelError::NoProvider => StatusCode::CONFLICT,
                _ => StatusCode::BAD_REQUEST,
            };
            ApiFailure::new(status, err.to_string())
        })
}

async fn list_schedules(State(state): State<Arc<AppState>>) -> ApiResult<Vec<Schedule>> {
    Ok(Json(schedules::list_schedules(&state.db).await?))
}

async fn create_schedule(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateScheduleRequest>,
) -> ApiResult<Schedule> {
    check_model(&state, &body.model)?;
    let schedule =
        schedules::create_schedule(&state.db, &body, now_ms(), &schedules::local_zone()).await?;
    wake_scheduler();
    Ok(Json(schedule))
}

/// The ready-made tasks a schedule can be made from.
async fn list_templates() -> Json<Vec<ScheduleTemplate>> {
    Json(services::digest::templates())
}

/// Makes a task from a template, with the model the body names.
async fn create_from_template(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<CreateFromTemplateRequest>,
) -> ApiResult<Schedule> {
    check_model(&state, &body.model)?;
    let schedule =
        schedules::create_from_template(&state.db, &id, &body, now_ms(), &schedules::local_zone())
            .await?;
    wake_scheduler();
    Ok(Json(schedule))
}

/// What a delivery of `schedule` sends: its prompt, after the Daily
/// Digest's note when it was made from that template. The digest counts
/// from the task's last delivery, or one day back for its first.
async fn message_for(state: &AppState, schedule: &Schedule, now: i64) -> String {
    if schedule.template.as_deref() != Some(services::digest::DAILY_DIGEST) {
        return schedule.prompt.clone();
    }
    let since = schedules::latest_delivery(&state.db, &schedule.id)
        .await
        .ok()
        .flatten()
        .unwrap_or(now - services::digest::FIRST_DIGEST_SPAN_MS);
    let digest = services::digest::gather(&state.db, since).await;
    let when = services::digest::local_time(since, &schedules::local_zone());
    format!(
        "{}\n\n{}",
        services::digest::note(&digest, &when),
        schedule.prompt
    )
}

/// Edits a schedule; its next run is worked out again from now.
async fn update_schedule(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateScheduleRequest>,
) -> ApiResult<Schedule> {
    if let Some(model) = &body.model {
        check_model(&state, model)?;
    }
    let schedule =
        schedules::update_schedule(&state.db, &id, &body, now_ms(), &schedules::local_zone())
            .await?;
    wake_scheduler();
    Ok(Json(schedule))
}

/// Deletes a schedule and its history; the chats its runs created stay.
async fn delete_schedule(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    schedules::delete_schedule(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Pauses a schedule: no run starts until it is resumed.
async fn pause_schedule(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Schedule> {
    Ok(Json(schedules::pause_schedule(&state.db, &id).await?))
}

/// Resumes a schedule; its next run is worked out from now, so what it
/// missed while paused does not catch up.
async fn resume_schedule(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Schedule> {
    let schedule =
        schedules::resume_schedule(&state.db, &id, now_ms(), &schedules::local_zone()).await?;
    wake_scheduler();
    Ok(Json(schedule))
}

/// Refuses a delivery asked for by hand that [`schedules::held_back`] would
/// hold back.
async fn refuse_held_back(state: &AppState, schedule: &Schedule) -> Result<(), ApiFailure> {
    match schedules::held_back(&state.db, schedule, now_ms()).await? {
        Some(why) => Err(ApiFailure::new(
            StatusCode::CONFLICT,
            format!("{why}; try again shortly"),
        )),
        None => Ok(()),
    }
}

/// Ends a schedule: it never runs again, and its history stays.
async fn end_schedule(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Schedule> {
    let schedule = schedules::end_schedule(&state.db, &id, now_ms()).await?;
    wake_scheduler();
    Ok(Json(schedule))
}

/// Starts a run straight away, outside the schedule's times, also while it
/// is paused; refused once it has ended and when a scheduled delivery
/// would be held back. The next scheduled run stays as it was.
async fn run_now(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<ScheduleRun> {
    let schedule = schedules::get_schedule(&state.db, &id).await?;
    schedules::refuse_ended(&schedule)?;
    let _starting = STARTING.lock().await;
    refuse_held_back(&state, &schedule).await?;
    let clock: Clock = Arc::new(now_ms);
    let now = clock();
    Ok(Json(
        start_run(&state, &clock, &schedule, now, false).await?,
    ))
}

/// Delivers a run that failed or was cut short again, into the same
/// session that run delivered into, made now if the run never made it.
/// Refused while one of the schedule's runs is going, and for a run that
/// did not fail.
async fn retry_run(
    State(state): State<Arc<AppState>>,
    Path((id, run_id)): Path<(String, String)>,
) -> ApiResult<ScheduleRun> {
    let schedule = schedules::get_schedule(&state.db, &id).await?;
    let run = schedules::get_run(&state.db, &id, &run_id).await?;
    if !matches!(
        run.status,
        ScheduleRunStatus::Failed | ScheduleRunStatus::Interrupted
    ) {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "only a run that failed or was cut short can be tried again",
        ));
    }
    let Some(session_id) = run.session_id.clone() else {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "this run has no session to deliver into again",
        ));
    };
    let _starting = STARTING.lock().await;
    refuse_held_back(&state, &schedule).await?;
    let clock: Clock = Arc::new(now_ms);
    Ok(Json(
        deliver(&state, &clock, &schedule, session_id, run.due_at, run.late).await?,
    ))
}

/// A schedule's run history, newest first.
async fn list_runs(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<ScheduleRun>> {
    Ok(Json(schedules::list_runs(&state.db, &id).await?))
}

/// Where the scheduler reads the time, in milliseconds since the Unix epoch;
/// tests set it by hand.
pub(crate) type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The longest the scheduler sleeps between looks, so a changed system
/// clock or a sleeping machine delays a run by at most this.
const MAX_SLEEP: Duration = Duration::from_secs(60);

/// Wakes the scheduler to look again, after a schedule's times changed.
static WAKE: Notify = Notify::const_new();

/// Held while a run is checked and started, so the scheduler and Run now
/// cannot both start one of the same schedule.
static STARTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn wake_scheduler() {
    WAKE.notify_one();
}

/// Starts the scheduler: it sleeps until the earliest next run (or a
/// schedule changes) and then starts every run that is due.
pub(crate) fn spawn(state: Arc<AppState>, clock: Clock) {
    tokio::spawn(async move {
        let tz = schedules::local_zone();
        match schedules::fail_unfinished_runs(&state.db, clock()).await {
            Ok(0) => {}
            Ok(n) => tracing::warn!(n, "marked scheduled runs cut short by a stop as failed"),
            Err(err) => tracing::error!(%err, "cannot tidy up unfinished scheduled runs"),
        }
        // Runs that fell due while Ingenious was not running start once
        // now, marked late; paused schedules do not catch up.
        let mut catching_up = true;
        loop {
            tick(&state, &clock, &tz, catching_up).await;
            catching_up = false;
            let wait = match schedules::earliest_next_run(&state.db).await {
                Ok(Some(at)) => Duration::from_millis((at - clock()).max(0) as u64).min(MAX_SLEEP),
                Ok(None) => MAX_SLEEP,
                Err(err) => {
                    tracing::error!(%err, "cannot read when schedules next run");
                    MAX_SLEEP
                }
            };
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = WAKE.notified() => {}
            }
        }
    });
}

/// Starts a run of every schedule due now and moves each one's next run to
/// the rule's first time after now, so runs missed in the meantime collapse
/// into this one, the latest. A delivery held back (less than a minute
/// after the last, or while the last into the same session is still going)
/// is recorded as skipped instead. With `catching_up`, the first look after Ingenious
/// starts, the runs are marked late: they fell due while it was not
/// running. Returns the runs recorded.
pub(crate) async fn tick(
    state: &Arc<AppState>,
    clock: &Clock,
    tz: &TimeZone,
    catching_up: bool,
) -> Vec<ScheduleRun> {
    let now = clock();
    let due = match schedules::due_schedules(&state.db, now).await {
        Ok(due) => due,
        Err(err) => {
            tracing::error!(%err, "cannot read due schedules");
            return Vec::new();
        }
    };
    let mut runs = Vec::new();
    for schedule in due {
        let due_at = schedule.next_run_at.unwrap_or(now);
        // Moved first, so a run that fails to start is not tried again at
        // once.
        if let Err(err) = schedules::advance(&state.db, &schedule, now, tz).await {
            tracing::error!(%err, id = %schedule.id, "cannot move a schedule's next run");
            continue;
        }
        let _starting = STARTING.lock().await;
        let run = match schedules::held_back(&state.db, &schedule, now).await {
            Ok(Some(why)) => {
                schedules::record_run(
                    &state.db,
                    NewRun {
                        schedule_id: &schedule.id,
                        session_id: None,
                        due_at,
                        started_at: now,
                        finished_at: Some(now),
                        status: ScheduleRunStatus::Skipped.as_str(),
                        late: catching_up,
                        error: Some(why),
                    },
                )
                .await
            }
            Ok(None) => start_run(state, clock, &schedule, due_at, catching_up).await,
            Err(err) => Err(err),
        };
        match run {
            Ok(run) => runs.push(run),
            Err(err) => tracing::error!(%err, id = %schedule.id, "cannot record a scheduled run"),
        }
    }
    runs
}

/// Starts one run of `schedule`, delivered where its target says: into
/// its session, into the one session a `new_once` target makes on its
/// first delivery, or into a new session reserved for this delivery.
pub(crate) async fn start_run(
    state: &Arc<AppState>,
    clock: &Clock,
    schedule: &Schedule,
    due_at: i64,
    late: bool,
) -> Result<ScheduleRun, ScheduleError> {
    let session_id = match (&schedule.target, &schedule.reserved_session_id) {
        (ScheduleTarget::Session { session_id }, _) => session_id.clone(),
        (ScheduleTarget::NewOnce, Some(reserved)) => reserved.clone(),
        _ => schedules::reserve_session_id(&state.db).await?,
    };
    deliver(state, clock, schedule, session_id, due_at, late).await
}

/// Delivers `schedule`'s prompt into session `session_id`, making the
/// session first when it does not exist yet and the target makes its own
/// sessions. A delivery that cannot start is recorded as failed, with why,
/// and keeps its session id so a retry delivers into the same session.
pub(crate) async fn deliver(
    state: &Arc<AppState>,
    clock: &Clock,
    schedule: &Schedule,
    session_id: String,
    due_at: i64,
    late: bool,
) -> Result<ScheduleRun, ScheduleError> {
    let started_at = clock();
    // Read before this delivery is recorded, so a digest counts from the
    // one before.
    let message = message_for(state, schedule, started_at).await;
    let record = |error: Option<String>| {
        let schedule_id = schedule.id.clone();
        let session_id = session_id.clone();
        async move {
            let failed = error.is_some();
            schedules::record_run(
                &state.db,
                NewRun {
                    schedule_id: &schedule_id,
                    session_id: Some(&session_id),
                    due_at,
                    started_at,
                    finished_at: failed.then_some(started_at),
                    status: if failed {
                        ScheduleRunStatus::Failed
                    } else {
                        ScheduleRunStatus::Running
                    }
                    .as_str(),
                    late,
                    error: error.as_deref(),
                },
            )
            .await
        }
    };
    if let Err(why) = open_target(state, schedule, &session_id).await {
        return record(Some(why)).await;
    }
    // Subscribed before the prompt is sent, so no event is missed.
    let events = state.events.subscribe();
    if let Err(err) = services::projects::record_message(&state.db, &session_id, &message).await {
        tracing::warn!(%err, %session_id, "cannot record a scheduled chat's activity");
    }
    if let Err(err) = state.agent.send_message(&session_id, &message) {
        return record(Some(err.to_string())).await;
    }
    let run = record(None).await?;
    tokio::spawn(watch_run(
        state.clone(),
        clock.clone(),
        run.id.clone(),
        session_id,
        events,
    ));
    Ok(run)
}

/// Gets session `session_id` ready for a delivery: opens it when it
/// exists, and makes it when it does not and the schedule's target makes
/// its own sessions. A `session` target whose session is gone fails.
async fn open_target(
    state: &AppState,
    schedule: &Schedule,
    session_id: &str,
) -> Result<(), String> {
    let exists = db::get_session(&state.db, session_id)
        .await
        .map_err(|err| err.to_string())?
        .is_some();
    if exists {
        crate::routes::ensure_open(state, session_id).await;
        return Ok(());
    }
    match schedule.target {
        ScheduleTarget::Session { .. } => {
            Err("the session this task delivers into no longer exists".into())
        }
        ScheduleTarget::NewOnce | ScheduleTarget::New => {
            open_chat(state, schedule, session_id).await
        }
    }
}

/// Creates a delivery's chat with the id `id`, named after the schedule
/// and filed in its chat folder, and opens it in Full-auto mode: nobody is
/// there to approve, so the sandbox is the guard. A chat folder deleted
/// since leaves the chat in no folder.
async fn open_chat(state: &AppState, schedule: &Schedule, id: &str) -> Result<(), String> {
    check_model(state, &schedule.model).map_err(|err| err.message().to_string())?;
    let created = services::chats::create_chat_as(
        &state.db,
        Some(id),
        Some(&schedule.model),
        schedule.folder_id.as_deref(),
    )
    .await;
    let created = match created {
        Err(services::projects::ProjectError::ChatFolderNotFound) => {
            services::chats::create_chat_as(&state.db, Some(id), Some(&schedule.model), None).await
        }
        other => other,
    };
    let (session, folder) = created.map_err(|err| err.to_string())?;
    let session = services::projects::update_session(
        &state.db,
        &session.id,
        Some(&schedule.name),
        None,
        None,
    )
    .await
    .unwrap_or(session);
    let tools = crate::chat_folders::chat_tools(state, &session.id, &folder).await;
    crate::projects::start_session(
        state,
        session,
        tools,
        &schedule.model,
        ApprovalMode::FullAuto,
    )
    .await
    .map_err(|err| err.message().to_string())?;
    Ok(())
}

/// Follows a run's chat until its turn ends and records how it went and the
/// files it presented. A question or an approval ends the run, since nobody
/// is there to answer it.
async fn watch_run(
    state: Arc<AppState>,
    clock: Clock,
    run_id: String,
    session_id: String,
    mut events: tokio::sync::broadcast::Receiver<api_types::SessionEnvelope>,
) {
    let mut calls: HashMap<String, String> = HashMap::new();
    let mut files: Vec<PresentedFile> = Vec::new();
    let mut needs_input: Option<&str> = None;
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    let ending = loop {
        let envelope = tokio::select! {
            received = events.recv() => received,
            _ = tick.tick() => {
                // A lagging receiver can lose the turn's end; a turn that is
                // no longer running has ended.
                if state.agent.is_running(&session_id) {
                    continue;
                }
                match events.try_recv() {
                    Ok(envelope) => Ok(envelope),
                    Err(_) => break None,
                }
            }
        };
        let event = match envelope {
            Ok(envelope) => envelope.event,
            Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => break None,
        };
        if event.session_id() != session_id {
            continue;
        }
        match event {
            SessionEvent::ToolCall { call_id, name, .. } => {
                calls.insert(call_id, name);
            }
            SessionEvent::ToolResult {
                call_id,
                meta: Some(meta),
                is_error: false,
                ..
            } if calls.get(&call_id).map(String::as_str) == Some(agent::tools::PRESENT_FILES) => {
                if let Ok(presented) = serde_json::from_value::<PresentedFiles>(meta) {
                    for file in presented.files {
                        if !files.iter().any(|f| f.path == file.path) {
                            files.push(file);
                        }
                    }
                }
            }
            SessionEvent::ApprovalRequested { .. } if needs_input.is_none() => {
                needs_input =
                    Some("the agent asked for an approval, and nobody was there to give it");
                state.agent.interrupt(&session_id);
            }
            SessionEvent::QuestionAsked { .. } if needs_input.is_none() => {
                needs_input = Some("the agent asked a question, and nobody was there to answer it");
                state.agent.interrupt(&session_id);
            }
            SessionEvent::TurnEnded { reason, .. } => break Some(reason),
            _ => {}
        }
    };
    let (status, error) = match (ending, needs_input) {
        (_, Some(why)) => (ScheduleRunStatus::Failed, Some(why.to_string())),
        (Some(TurnEndReason::Completed), None) => (ScheduleRunStatus::Completed, None),
        (Some(TurnEndReason::Interrupted), None) => (
            ScheduleRunStatus::Interrupted,
            Some("the run was stopped before it finished".to_string()),
        ),
        (Some(TurnEndReason::Error { message, .. }), None) => {
            (ScheduleRunStatus::Failed, Some(message))
        }
        (None, None) => (
            ScheduleRunStatus::Failed,
            Some("the run ended, but how it ended was lost".to_string()),
        ),
    };
    if let Err(err) = schedules::finish_run(
        &state.db,
        &run_id,
        clock(),
        status,
        error.as_deref(),
        &files,
    )
    .await
    {
        tracing::error!(%err, %run_id, "cannot record how a scheduled run ended");
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use agent::{
        model::{ModelClient, ModelEvent, ModelRequest},
        Agent,
    };
    use reqwest::StatusCode;
    use serde_json::{json, Value};
    use services::EventService;
    use tokio::sync::mpsc;

    use super::*;
    use api_types::ScheduleState;

    /// A model that answers every request with "done".
    pub(crate) struct Done;

    impl ModelClient for Done {
        fn stream(
            &self,
            _: ModelRequest,
        ) -> mpsc::Receiver<Result<ModelEvent, agent::model::ModelError>> {
            let (tx, rx) = mpsc::channel(4);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("done".into()))).await;
            });
            rx
        }
    }

    pub(crate) async fn state_with(model: Arc<dyn ModelClient>) -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(model, events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        })
    }

    pub(crate) async fn serve(state: Arc<AppState>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new().nest("/api", router()).with_state(state);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}/api")
    }

    pub(crate) fn model() -> Value {
        json!({ "provider": "default", "model": "default", "effort": "high" })
    }

    pub(crate) async fn send(
        method: reqwest::Method,
        url: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let res = reqwest::Client::new()
            .request(method, url)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = res.status();
        let text = res.text().await.unwrap();
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn schedules_are_created_listed_edited_and_deleted() {
        let api = serve(state_with(Arc::new(Done)).await).await;
        let before = now_ms();
        let (status, daily) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules"),
            json!({
                "name": " Morning digest ",
                "prompt": "Summarise the news",
                "rule": { "kind": "daily", "hour": 9, "minute": 0 },
                "model": model(),
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{daily}");
        assert_eq!(daily["name"], "Morning digest");
        assert_eq!(daily["paused"], false);
        let tz = schedules::local_zone();
        let rule = api_types::ScheduleRule::Daily { hour: 9, minute: 0 };
        let next = daily["next_run_at"].as_i64().unwrap();
        assert!(next > before);
        assert_eq!(
            Some(next),
            schedules::next_run(&rule, before, before, &tz).unwrap()
        );

        let (status, cron) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules"),
            json!({
                "name": "Half-hourly",
                "prompt": "Check the build",
                "rule": { "kind": "cron", "expression": "*/30 * * * *" },
                "model": model(),
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let next = cron["next_run_at"].as_i64().unwrap();
        assert!(next > before && next <= before + 30 * 60_000);
        assert_eq!(next % 60_000, 0, "runs on a whole minute");

        let (status, listed) = send(
            reqwest::Method::GET,
            &format!("{api}/schedules"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let names: Vec<&str> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Morning digest", "Half-hourly"]);

        let id = cron["id"].as_str().unwrap();
        let (status, edited) = send(
            reqwest::Method::PATCH,
            &format!("{api}/schedules/{id}"),
            json!({ "rule": { "kind": "every", "seconds": 5400 } }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(edited["rule"], json!({ "kind": "every", "seconds": 5400 }));
        assert_eq!(edited["prompt"], "Check the build");
        // A new rule counts from when it was set.
        let set_at = edited["rule_set_at"].as_i64().unwrap();
        assert!(set_at >= before);
        assert_eq!(edited["next_run_at"].as_i64().unwrap(), set_at + 5_400_000);

        // A kind the schedule does not know is refused, not converted.
        let (status, _) = send(
            reqwest::Method::PATCH,
            &format!("{api}/schedules/{id}"),
            json!({ "rule": { "kind": "hourly", "minute": 5 } }),
        )
        .await;
        assert!(status.is_client_error(), "{status}");
        let (status, refused) = send(
            reqwest::Method::PATCH,
            &format!("{api}/schedules/{id}"),
            json!({ "rule": { "kind": "daily", "hour": 25, "minute": 0 } }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");

        // An active task is not deleted; a paused one is.
        let (status, refused) = send(
            reqwest::Method::DELETE,
            &format!("{api}/schedules/{id}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "{refused}");
        let (_, paused) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules/{id}/pause"),
            json!(null),
        )
        .await;
        assert_eq!(paused["state"], "paused");
        let (status, _) = send(
            reqwest::Method::DELETE,
            &format!("{api}/schedules/{id}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(
            reqwest::Method::DELETE,
            &format!("{api}/schedules/{id}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_schedule_that_cannot_run_is_refused() {
        let api = serve(state_with(Arc::new(Done)).await).await;
        let url = format!("{api}/schedules");
        let body = |name: &str, rule: Value, model: Value| json!({ "name": name, "prompt": "go", "rule": rule, "model": model });
        let daily = json!({ "kind": "daily", "hour": 9, "minute": 0 });
        let cases = [
            (
                body(" ", daily.clone(), model()),
                StatusCode::BAD_REQUEST,
                "name",
            ),
            (
                body(
                    "x",
                    json!({ "kind": "cron", "expression": "* * *" }),
                    model(),
                ),
                StatusCode::BAD_REQUEST,
                "five fields",
            ),
            (
                body(
                    "x",
                    json!({ "kind": "daily", "hour": 24, "minute": 0 }),
                    model(),
                ),
                StatusCode::BAD_REQUEST,
                "out of range",
            ),
            (
                body(
                    "x",
                    daily,
                    json!({ "provider": "nope", "model": "x", "effort": "high" }),
                ),
                StatusCode::BAD_REQUEST,
                "nope",
            ),
        ];
        for (request, status, message) in cases {
            let (got, body) = send(reqwest::Method::POST, &url, request).await;
            assert_eq!(got, status, "{body}");
            assert!(body["error"].as_str().unwrap().contains(message), "{body}");
        }
        let (_, listed) = send(reqwest::Method::GET, &url, json!(null)).await;
        assert_eq!(listed, json!([]));
    }

    /// Writes `date.txt`, presents it, then replies "done".
    struct WritesAndPresents(std::sync::Mutex<usize>);

    impl ModelClient for WritesAndPresents {
        fn stream(
            &self,
            _: ModelRequest,
        ) -> mpsc::Receiver<Result<ModelEvent, agent::model::ModelError>> {
            use agent::model::ContentBlock;
            let mut calls = self.0.lock().unwrap();
            *calls += 1;
            let event = match *calls {
                1 => ModelEvent::Message(vec![ContentBlock::ToolUse {
                    id: "w1".into(),
                    name: "write".into(),
                    input: json!({ "file_path": "date.txt", "content": "2026-06-01\n" }),
                }]),
                2 => ModelEvent::Message(vec![ContentBlock::ToolUse {
                    id: "p1".into(),
                    name: "present_files".into(),
                    input: json!({ "paths": ["date.txt"] }),
                }]),
                _ => ModelEvent::TextDelta("done".into()),
            };
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(event)).await;
            });
            rx
        }
    }

    /// Replies only once `release` is notified.
    struct Waits(Arc<tokio::sync::Notify>);

    impl ModelClient for Waits {
        fn stream(
            &self,
            _: ModelRequest,
        ) -> mpsc::Receiver<Result<ModelEvent, agent::model::ModelError>> {
            let release = self.0.clone();
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                release.notified().await;
                let _ = tx.send(Ok(ModelEvent::TextDelta("done".into()))).await;
            });
            rx
        }
    }

    pub(crate) fn new_york() -> TimeZone {
        TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap()
    }

    /// 2026-06-01 at `hh:mm` in New York.
    pub(crate) fn june_first(tz: &TimeZone, hh: i8, mm: i8) -> i64 {
        let dt = jiff::civil::DateTime::new(2026, 6, 1, hh, mm, 0, 0).unwrap();
        tz.to_ambiguous_timestamp(dt)
            .compatible()
            .unwrap()
            .as_millisecond()
    }

    /// A clock the test sets, and the scheduler reads.
    pub(crate) fn fake_clock(at: i64) -> (Arc<std::sync::atomic::AtomicI64>, Clock) {
        let now = Arc::new(std::sync::atomic::AtomicI64::new(at));
        let read = now.clone();
        (
            now,
            Arc::new(move || read.load(std::sync::atomic::Ordering::SeqCst)),
        )
    }

    pub(crate) async fn daily_at_nine(state: &AppState, now: i64, tz: &TimeZone) -> Schedule {
        let request: CreateScheduleRequest = serde_json::from_value(json!({
            "name": "Date file",
            "prompt": "Write today's date to a file",
            "rule": { "kind": "daily", "hour": 9, "minute": 0 },
            "model": model(),
        }))
        .unwrap();
        schedules::create_schedule(&state.db, &request, now, tz)
            .await
            .unwrap()
    }

    /// Waits for run `id` of `schedule` to finish.
    pub(crate) async fn finished(state: &AppState, schedule: &str, id: &str) -> ScheduleRun {
        for _ in 0..200 {
            let runs = schedules::list_runs(&state.db, schedule).await.unwrap();
            let run = runs.into_iter().find(|r| r.id == id).unwrap();
            if run.status != ScheduleRunStatus::Running {
                return run;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the run did not finish");
    }

    #[tokio::test]
    async fn at_its_due_time_a_schedule_runs_as_a_new_full_auto_chat() {
        let state = state_with(Arc::new(WritesAndPresents(Default::default()))).await;
        let tz = new_york();
        let (now, clock) = fake_clock(june_first(&tz, 8, 0));
        let schedule = daily_at_nine(&state, june_first(&tz, 8, 0), &tz).await;
        let nine = june_first(&tz, 9, 0);
        assert_eq!(schedule.next_run_at, Some(nine));

        // Not due yet: nothing runs.
        now.store(june_first(&tz, 8, 59), std::sync::atomic::Ordering::SeqCst);
        assert!(tick(&state, &clock, &tz, false).await.is_empty());

        let mut events = state.events.subscribe();
        now.store(nine, std::sync::atomic::Ordering::SeqCst);
        let runs = tick(&state, &clock, &tz, false).await;
        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        assert_eq!(run.status, ScheduleRunStatus::Running);
        assert_eq!((run.due_at, run.started_at, run.late), (nine, nine, false));
        let session_id = run.session_id.clone().unwrap();
        let after = schedules::get_schedule(&state.db, &schedule.id)
            .await
            .unwrap();
        assert_eq!(after.next_run_at, Some(nine + 24 * 3_600_000));

        // The chat is named after the schedule, runs in Full-auto mode and
        // may write only in its own scratch folder.
        let chat = services::projects::get_session(&state.db, &session_id)
            .await
            .unwrap();
        assert_eq!(chat.kind, api_types::SessionKind::Chat);
        assert_eq!(chat.title, "Date file");
        assert_eq!(chat.approval_mode, ApprovalMode::FullAuto);
        let folder = std::path::PathBuf::from(chat.folder.clone().unwrap());
        let sandbox = state.agent.sandbox_info(&session_id).unwrap();
        assert_eq!(
            sandbox.writable,
            [folder.canonicalize().unwrap().to_string_lossy().to_string()]
        );

        let done = finished(&state, &schedule.id, &run.id).await;
        assert_eq!(
            done.status,
            ScheduleRunStatus::Completed,
            "{:?}",
            done.error
        );
        // Finished by the scheduler's clock, which the test holds at nine.
        assert_eq!(done.finished_at, Some(nine));
        assert_eq!(
            done.files,
            [PresentedFile {
                path: "date.txt".into(),
                name: "date.txt".into()
            }]
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("date.txt")).unwrap(),
            "2026-06-01\n"
        );
        let mut prompt = None;
        while let Ok(envelope) = events.try_recv() {
            if let SessionEvent::UserMessage {
                session_id: s,
                text,
                ..
            } = envelope.event
            {
                if s == session_id {
                    prompt = Some(text);
                }
            }
        }
        assert_eq!(prompt.as_deref(), Some("Write today's date to a file"));

        // The history lists it over HTTP.
        let api = serve(state.clone()).await;
        let (status, history) = send(
            reqwest::Method::GET,
            &format!("{api}/schedules/{}/runs", schedule.id),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(history[0]["session_id"], session_id.as_str());
        assert_eq!(history[0]["status"], "completed");
        assert_eq!(history[0]["files"][0]["name"], "date.txt");
        let (status, _) = send(
            reqwest::Method::GET,
            &format!("{api}/schedules/nope/runs"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_run_files_its_chat_in_the_schedules_chat_folder() {
        let state = state_with(Arc::new(WritesAndPresents(Default::default()))).await;
        let tz = new_york();
        let nine = june_first(&tz, 9, 0);
        let (_, clock) = fake_clock(nine);
        let folder = services::chat_folders::create(&state.db, "Reports", "Answer in French.")
            .await
            .unwrap();
        let api = serve(state.clone()).await;
        let url = format!("{api}/schedules");
        let (status, created) = send(
            reqwest::Method::POST,
            &url,
            json!({
                "name": "Report",
                "prompt": "Write the report",
                "rule": { "kind": "daily", "hour": 9, "minute": 0 },
                "model": model(),
                "folder_id": folder.id,
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{created}");
        assert_eq!(created["folder_id"], folder.id.as_str());
        let id = created["id"].as_str().unwrap().to_string();

        // Due at nine: the chat starts in the folder, with its instruction.
        let schedule = schedules::get_schedule(&state.db, &id).await.unwrap();
        let run = start_run(&state, &clock, &schedule, nine, false)
            .await
            .unwrap();
        let session_id = run.session_id.clone().unwrap();
        let chat = services::projects::get_session(&state.db, &session_id)
            .await
            .unwrap();
        assert_eq!(chat.chat_folder_id.as_deref(), Some(folder.id.as_str()));
        assert_eq!(
            services::chats::instruction_snapshot(&state.db, &session_id)
                .await
                .unwrap()
                .as_deref(),
            Some("Answer in French.")
        );
        finished(&state, &id, &run.id).await;

        // A null folder in an edit takes the schedule out of the folder; a
        // missing one leaves it as it is.
        let (_, edited) = send(
            reqwest::Method::PATCH,
            &format!("{url}/{id}"),
            json!({ "name": "Report 2" }),
        )
        .await;
        assert_eq!(edited["folder_id"], folder.id.as_str());
        let (_, edited) = send(
            reqwest::Method::PATCH,
            &format!("{url}/{id}"),
            json!({ "folder_id": null }),
        )
        .await;
        assert_eq!(edited["folder_id"], json!(null));

        // A folder deleted since leaves the run's chat in no folder.
        let (_, edited) = send(
            reqwest::Method::PATCH,
            &format!("{url}/{id}"),
            json!({ "folder_id": folder.id }),
        )
        .await;
        assert_eq!(edited["folder_id"], folder.id.as_str());
        services::chat_folders::delete(&state.db, &folder.id)
            .await
            .unwrap();
        let schedule = schedules::get_schedule(&state.db, &id).await.unwrap();
        let run = start_run(&state, &clock, &schedule, nine, false)
            .await
            .unwrap();
        let chat = services::projects::get_session(&state.db, run.session_id.as_deref().unwrap())
            .await
            .unwrap();
        assert_eq!(chat.chat_folder_id, None);
        assert_eq!(
            finished(&state, &id, &run.id).await.status,
            ScheduleRunStatus::Completed
        );
    }

    #[tokio::test]
    async fn a_waypoints_task_delivers_into_a_chat_started_from_it() {
        let state = state_with(Arc::new(WritesAndPresents(Default::default()))).await;
        let tz = new_york();
        let nine = june_first(&tz, 9, 0);
        let (_, clock) = fake_clock(nine);
        let waypoint = services::chat_folders::create_of_kind(
            &state.db,
            "Garden",
            "Be brief.",
            api_types::ChatFolderKind::Waypoint,
            "I grow tomatoes.",
        )
        .await
        .unwrap();
        let api = serve(state.clone()).await;
        let (status, created) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules"),
            json!({
                "name": "Watering",
                "prompt": "Remind me to water",
                "rule": { "kind": "daily", "hour": 9, "minute": 0 },
                "model": model(),
                "folder_id": waypoint.id,
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{created}");
        let id = created["id"].as_str().unwrap().to_string();
        let schedule = schedules::get_schedule(&state.db, &id).await.unwrap();
        let run = start_run(&state, &clock, &schedule, nine, false)
            .await
            .unwrap();
        let session_id = run.session_id.clone().unwrap();
        let chat = services::projects::get_session(&state.db, &session_id)
            .await
            .unwrap();
        assert_eq!(chat.chat_folder_id.as_deref(), Some(waypoint.id.as_str()));
        assert_eq!(
            services::chats::instruction_snapshot(&state.db, &session_id)
                .await
                .unwrap()
                .as_deref(),
            Some("Be brief.\n\nContext:\nI grow tomatoes.")
        );
        finished(&state, &id, &run.id).await;
    }

    #[tokio::test]
    async fn a_delivery_into_one_session_coalesces_while_the_last_is_going() {
        let release = Arc::new(tokio::sync::Notify::new());
        let state = state_with(Arc::new(Waits(release.clone()))).await;
        let tz = new_york();
        let start = june_first(&tz, 8, 0);
        let (now, clock) = fake_clock(start);
        let request: CreateScheduleRequest = serde_json::from_value(json!({
            "name": "Every half hour",
            "prompt": "Check",
            "rule": { "kind": "cron", "expression": "*/30 * * * *" },
            "model": model(),
            "target": { "kind": "new_once" },
        }))
        .unwrap();
        let schedule = schedules::create_schedule(&state.db, &request, start, &tz)
            .await
            .unwrap();

        now.store(june_first(&tz, 8, 30), std::sync::atomic::Ordering::SeqCst);
        let first = tick(&state, &clock, &tz, false).await.remove(0);
        assert_eq!(first.status, ScheduleRunStatus::Running);

        now.store(june_first(&tz, 9, 0), std::sync::atomic::Ordering::SeqCst);
        let second = tick(&state, &clock, &tz, false).await.remove(0);
        assert_eq!(second.status, ScheduleRunStatus::Skipped);
        assert_eq!(second.session_id, None);
        assert_eq!(second.due_at, june_first(&tz, 9, 0));
        let history = schedules::list_runs(&state.db, &schedule.id).await.unwrap();
        let statuses: Vec<_> = history.iter().map(|r| r.status).collect();
        assert_eq!(
            statuses,
            [ScheduleRunStatus::Skipped, ScheduleRunStatus::Running]
        );

        now.store(june_first(&tz, 9, 5), std::sync::atomic::Ordering::SeqCst);
        release.notify_one();
        let done = finished(&state, &schedule.id, &first.id).await;
        assert_eq!(done.status, ScheduleRunStatus::Completed);
        // It took 35 minutes by the scheduler's clock.
        assert_eq!(done.finished_at, Some(june_first(&tz, 9, 5)));
        assert_eq!(done.started_at, june_first(&tz, 8, 30));
    }

    #[tokio::test]
    async fn a_run_that_cannot_start_is_recorded_as_failed() {
        let state = state_with(Arc::new(Done)).await;
        let tz = new_york();
        let (_, clock) = fake_clock(june_first(&tz, 9, 0));
        let request: CreateScheduleRequest = serde_json::from_value(json!({
            "name": "Gone",
            "prompt": "go",
            "rule": { "kind": "daily", "hour": 9, "minute": 0 },
            "model": { "provider": "removed", "model": "x", "effort": "high" },
        }))
        .unwrap();
        let schedule = schedules::create_schedule(&state.db, &request, june_first(&tz, 8, 0), &tz)
            .await
            .unwrap();
        let run = tick(&state, &clock, &tz, false).await.remove(0);
        assert_eq!(run.status, ScheduleRunStatus::Failed);
        // Its session was reserved, for a retry, but never made.
        let reserved = run.session_id.clone().unwrap();
        assert!(db::get_session(&state.db, &reserved)
            .await
            .unwrap()
            .is_none());
        assert!(run.error.unwrap().contains("removed"));
        assert_eq!(run.finished_at, Some(june_first(&tz, 9, 0)));
        // It is not tried again until its next time.
        assert!(tick(&state, &clock, &tz, false).await.is_empty());
        let after = schedules::get_schedule(&state.db, &schedule.id)
            .await
            .unwrap();
        assert_eq!(
            after.next_run_at,
            Some(june_first(&tz, 9, 0) + 24 * 3_600_000)
        );
    }

    #[tokio::test]
    async fn runs_left_going_by_a_stop_are_marked_failed() {
        let state = state_with(Arc::new(Done)).await;
        let tz = new_york();
        let schedule = daily_at_nine(&state, june_first(&tz, 8, 0), &tz).await;
        let run = schedules::record_run(
            &state.db,
            NewRun {
                schedule_id: &schedule.id,
                session_id: None,
                due_at: 1,
                started_at: 1,
                finished_at: None,
                status: "running",
                late: false,
                error: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(
            schedules::fail_unfinished_runs(&state.db, 5).await.unwrap(),
            1
        );
        let after = schedules::list_runs(&state.db, &schedule.id).await.unwrap();
        assert_eq!(after[0].id, run.id);
        assert_eq!(after[0].status, ScheduleRunStatus::Failed);
        assert_eq!(after[0].finished_at, Some(5));
    }

    #[tokio::test]
    async fn a_new_target_overlaps_but_delivers_a_minute_apart_at_most() {
        let release = Arc::new(tokio::sync::Notify::new());
        let state = state_with(Arc::new(Waits(release.clone()))).await;
        let tz = new_york();
        let start = june_first(&tz, 8, 0);
        let (now, clock) = fake_clock(start);
        let request: CreateScheduleRequest = serde_json::from_value(json!({
            "name": "Every half hour",
            "prompt": "Check",
            "rule": { "kind": "cron", "expression": "*/30 * * * *" },
            "model": model(),
        }))
        .unwrap();
        let schedule = schedules::create_schedule(&state.db, &request, start, &tz)
            .await
            .unwrap();

        now.store(june_first(&tz, 8, 30), std::sync::atomic::Ordering::SeqCst);
        let first = tick(&state, &clock, &tz, false).await.remove(0);
        assert_eq!(first.status, ScheduleRunStatus::Running);
        // Less than a minute after a delivery, another is held back.
        let soon = june_first(&tz, 8, 30) + 59_000;
        assert!(schedules::held_back(&state.db, &schedule, soon)
            .await
            .unwrap()
            .unwrap()
            .contains("less than a minute"));

        // Each delivery has its own session, so the next one does not wait
        // for the first to finish.
        now.store(june_first(&tz, 9, 0), std::sync::atomic::Ordering::SeqCst);
        let second = tick(&state, &clock, &tz, false).await.remove(0);
        assert_eq!(second.status, ScheduleRunStatus::Running);
        assert_ne!(second.session_id, first.session_id);
        release.notify_waiters();
    }

    #[tokio::test]
    async fn the_daily_digest_template_delivers_each_projects_new_commits() {
        let state = state_with(Arc::new(Done)).await;
        let api = serve(state.clone()).await;
        let repo = std::env::temp_dir().join(format!("digest-repo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        git::init(&repo).unwrap();
        let committed = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(["commit", "--allow-empty", "-m", "Ship the digest"])
            .current_dir(&repo)
            .status()
            .unwrap();
        assert!(committed.success());
        let project = services::projects::open_project(&state.db, &repo.to_string_lossy())
            .await
            .unwrap();

        let (status, templates) = send(
            reqwest::Method::GET,
            &format!("{api}/schedules/templates"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(templates[0]["id"], "daily_digest");
        let (status, made) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules/templates/daily_digest"),
            json!({ "model": model() }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{made}");
        assert_eq!(made["rule"]["kind"], "daily");
        assert_eq!(made["target"], json!({ "kind": "new_once" }));
        assert_eq!(made["template"], "daily_digest");
        let (status, _) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules/templates/nope"),
            json!({ "model": model() }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let schedule: Schedule = serde_json::from_value(made).unwrap();
        let mut events = state.events.subscribe();
        let clock: Clock = Arc::new(now_ms);
        let run = start_run(&state, &clock, &schedule, now_ms(), false)
            .await
            .unwrap();
        finished(&state, &schedule.id, &run.id).await;
        let mut sent = None;
        while let Ok(envelope) = events.try_recv() {
            if let SessionEvent::UserMessage { text, .. } = envelope.event {
                sent = Some(text);
            }
        }
        let sent = sent.unwrap();
        assert!(sent.starts_with("# Daily digest"), "{sent}");
        assert!(sent.contains(&format!("### {}", project.name)), "{sent}");
        assert!(sent.contains(" Ship the digest"), "{sent}");
        assert!(!sent.contains("## Usage"), "{sent}");
        assert!(sent.ends_with(&schedule.prompt), "{sent}");
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[tokio::test]
    async fn runs_missed_while_stopped_start_once_and_late() {
        let state = state_with(Arc::new(Done)).await;
        let tz = new_york();
        let schedule = daily_at_nine(&state, june_first(&tz, 8, 0), &tz).await;
        let paused = daily_at_nine(&state, june_first(&tz, 8, 0), &tz).await;
        sqlx::query("UPDATE schedules SET paused = 1 WHERE id = ?1")
            .bind(&paused.id)
            .execute(&state.db)
            .await
            .unwrap();
        // Stopped from before 09:00 on June 1st until 10:00 on June 4th:
        // four 09:00 runs were missed.
        let day = 24 * 3_600_000;
        let restart = june_first(&tz, 10, 0) + 3 * day;
        let (_, clock) = fake_clock(restart);

        let runs = tick(&state, &clock, &tz, true).await;

        assert_eq!(runs.len(), 1, "one run however many were missed");
        let run = &runs[0];
        assert_eq!(run.schedule_id, schedule.id);
        assert!(run.late);
        assert_eq!(run.due_at, june_first(&tz, 9, 0));
        assert_eq!(run.started_at, restart);
        let after = schedules::get_schedule(&state.db, &schedule.id)
            .await
            .unwrap();
        assert_eq!(after.next_run_at, Some(june_first(&tz, 9, 0) + 4 * day));
        // Nothing more runs until then, and the paused one never caught up.
        assert!(tick(&state, &clock, &tz, false).await.is_empty());
        assert!(schedules::list_runs(&state.db, &paused.id)
            .await
            .unwrap()
            .is_empty());
        let done = finished(&state, &schedule.id, &run.id).await;
        assert!(done.late);
    }

    #[tokio::test]
    async fn a_rule_that_runs_once_has_no_next_run_after_it_has() {
        let state = state_with(Arc::new(Done)).await;
        let tz = new_york();
        let request: CreateScheduleRequest = serde_json::from_value(json!({
            "name": "Reminder",
            "prompt": "Remind me",
            "rule": { "kind": "after", "seconds": 1800 },
            "model": model(),
        }))
        .unwrap();
        let set = june_first(&tz, 8, 0);
        let schedule = schedules::create_schedule(&state.db, &request, set, &tz)
            .await
            .unwrap();
        assert_eq!(schedule.next_run_at, Some(set + 1_800_000));
        let (_, clock) = fake_clock(june_first(&tz, 8, 30));
        let runs = tick(&state, &clock, &tz, false).await;
        assert_eq!(runs.len(), 1);
        let after = schedules::get_schedule(&state.db, &schedule.id)
            .await
            .unwrap();
        assert_eq!(after.next_run_at, None);
        // With no time left it has ended, so it can be deleted.
        assert_eq!(after.state, ScheduleState::Ended);
        assert_eq!(after.ended_at, Some(june_first(&tz, 8, 30)));
    }

    #[tokio::test]
    async fn a_run_on_time_is_not_late() {
        let state = state_with(Arc::new(Done)).await;
        let tz = new_york();
        daily_at_nine(&state, june_first(&tz, 8, 0), &tz).await;
        let (_, clock) = fake_clock(june_first(&tz, 9, 0));
        let runs = tick(&state, &clock, &tz, false).await;
        assert!(!runs[0].late);
    }

    #[tokio::test]
    async fn the_scheduler_catches_up_when_it_starts() {
        let state = state_with(Arc::new(Done)).await;
        let tz = schedules::local_zone();
        let past = now_ms() - 3 * 3_600_000;
        let request: CreateScheduleRequest = serde_json::from_value(json!({
            "name": "Hourly",
            "prompt": "go",
            "rule": { "kind": "cron", "expression": "0 * * * *" },
            "model": model(),
        }))
        .unwrap();
        let schedule = schedules::create_schedule(&state.db, &request, past, &tz)
            .await
            .unwrap();

        spawn(state.clone(), Arc::new(now_ms));

        let mut runs = Vec::new();
        for _ in 0..200 {
            runs = schedules::list_runs(&state.db, &schedule.id).await.unwrap();
            if !runs.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert!(runs[0].late);
        assert_eq!(Some(runs[0].due_at), schedule.next_run_at);
    }

    #[tokio::test]
    async fn a_paused_schedule_does_not_run_and_resumes_from_now() {
        let state = state_with(Arc::new(Done)).await;
        let tz = new_york();
        let schedule = daily_at_nine(&state, june_first(&tz, 8, 0), &tz).await;
        let paused = schedules::pause_schedule(&state.db, &schedule.id)
            .await
            .unwrap();
        assert!(paused.paused);
        assert_eq!(paused.next_run_at, None);

        // Its time passes, three days over, and nothing runs.
        let day = 24 * 3_600_000;
        let later = june_first(&tz, 10, 0) + 3 * day;
        let (_, clock) = fake_clock(later);
        assert!(tick(&state, &clock, &tz, false).await.is_empty());
        assert!(tick(&state, &clock, &tz, true).await.is_empty());

        // Resumed, it next runs at its first time after now; nothing it
        // missed catches up.
        let resumed = schedules::resume_schedule(&state.db, &schedule.id, later, &tz)
            .await
            .unwrap();
        assert!(!resumed.paused);
        assert_eq!(resumed.next_run_at, Some(june_first(&tz, 9, 0) + 4 * day));
        assert!(tick(&state, &clock, &tz, true).await.is_empty());
        assert!(schedules::list_runs(&state.db, &schedule.id)
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn pause_resume_and_run_now_over_http() {
        let release = Arc::new(tokio::sync::Notify::new());
        let state = state_with(Arc::new(Waits(release.clone()))).await;
        let api = serve(state.clone()).await;
        let (_, schedule) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules"),
            json!({
                "name": "Digest",
                "prompt": "Summarise",
                "rule": { "kind": "daily", "hour": 9, "minute": 0 },
                "model": model(),
            }),
        )
        .await;
        let id = schedule["id"].as_str().unwrap();
        let next = schedule["next_run_at"].as_i64().unwrap();

        let (status, paused) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules/{id}/pause"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            (paused["paused"].clone(), paused["next_run_at"].clone()),
            (json!(true), Value::Null)
        );
        let (status, resumed) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules/{id}/resume"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(resumed["paused"], false);
        assert_eq!(resumed["next_run_at"], next);

        let before = now_ms();
        let (status, run) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules/{id}/run"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{run}");
        assert_eq!(run["status"], "running");
        assert!(run["due_at"].as_i64().unwrap() >= before);
        assert_eq!(run["late"], false);
        let (status, refused) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules/{id}/run"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert!(refused["error"]
            .as_str()
            .unwrap()
            .contains("less than a minute"));
        // Running now leaves the scheduled time as it was.
        let (_, listed) = send(
            reqwest::Method::GET,
            &format!("{api}/schedules"),
            json!(null),
        )
        .await;
        assert_eq!(listed[0]["next_run_at"], next);

        release.notify_one();
        let run_id = run["id"].as_str().unwrap();
        let done = finished(&state, id, run_id).await;
        assert_eq!(done.status, ScheduleRunStatus::Completed);
        let (_, history) = send(
            reqwest::Method::GET,
            &format!("{api}/schedules/{id}/runs"),
            json!(null),
        )
        .await;
        // Each delivery leaves a receipt: when, into which session, and how
        // it ended.
        let receipts = history.as_array().unwrap();
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0]["status"], "completed");
        assert!(receipts[0]["started_at"].as_i64().unwrap() >= before);
        assert!(receipts[0]["finished_at"].is_i64());
        assert_eq!(receipts[0]["session_id"], json!(done.session_id));

        // Ending it stops every later run, and an ended task can be deleted.
        let (status, ended) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules/{id}/end"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{ended}");
        assert_eq!(ended["state"], "ended");
        assert_eq!(ended["next_run_at"], Value::Null);
        assert!(ended["ended_at"].as_i64().unwrap() >= before);
        for action in ["pause", "resume", "run"] {
            let (status, refused) = send(
                reqwest::Method::POST,
                &format!("{api}/schedules/{id}/{action}"),
                json!(null),
            )
            .await;
            assert_eq!(status, StatusCode::CONFLICT, "{action}: {refused}");
        }
        let (status, _) = send(
            reqwest::Method::PATCH,
            &format!("{api}/schedules/{id}"),
            json!({ "name": "Digest again" }),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        let (status, again) = send(
            reqwest::Method::POST,
            &format!("{api}/schedules/{id}/end"),
            json!(null),
        )
        .await;
        assert_eq!(
            (status, again["ended_at"].clone()),
            (StatusCode::OK, ended["ended_at"].clone())
        );

        // Deleting the schedule keeps the chat its run created.
        let chat = done.session_id.unwrap();
        let (status, _) = send(
            reqwest::Method::DELETE,
            &format!("{api}/schedules/{id}"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(services::projects::get_session(&state.db, &chat)
            .await
            .is_ok());
        let (status, _) = send(
            reqwest::Method::GET,
            &format!("{api}/schedules/{id}/runs"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        for action in ["pause", "resume", "run", "end"] {
            let (status, _) = send(
                reqwest::Method::POST,
                &format!("{api}/schedules/{id}/{action}"),
                json!(null),
            )
            .await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{action}");
        }
    }

    async fn sessions(state: &AppState) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
            .fetch_one(&state.db)
            .await
            .unwrap()
    }

    fn with_target(target: Value) -> CreateScheduleRequest {
        serde_json::from_value(json!({
            "name": "Digest",
            "prompt": "Summarise the day",
            "rule": { "kind": "daily", "hour": 9, "minute": 0 },
            "model": model(),
            "target": target,
        }))
        .unwrap()
    }

    /// Delivers `schedule` at nine on 1 June plus `days`, and waits for the
    /// run to finish.
    async fn deliver_on(state: &Arc<AppState>, schedule: &Schedule, days: i64) -> ScheduleRun {
        let tz = new_york();
        let (_, clock) = fake_clock(june_first(&tz, 9, 0) + days * 86_400_000);
        let runs = tick(state, &clock, &tz, false).await;
        assert_eq!(runs.len(), 1, "one delivery of {}", schedule.id);
        finished(state, &schedule.id, &runs[0].id).await
    }

    #[tokio::test]
    async fn managing_a_task_never_creates_or_opens_a_session() {
        let state = state_with(Arc::new(Done)).await;
        let tz = new_york();
        let (existing, _) = services::chats::create_chat(&state.db, None).await.unwrap();
        let before = sessions(&state).await;
        let now = june_first(&tz, 8, 0);
        let mut made = Vec::new();
        for target in [
            json!({ "kind": "session", "session_id": existing.id }),
            json!({ "kind": "new_once" }),
            json!({ "kind": "new" }),
        ] {
            let schedule = schedules::create_schedule(&state.db, &with_target(target), now, &tz)
                .await
                .unwrap();
            made.push(schedule);
        }
        assert_eq!(made[0].target.kind(), "session");
        let reserved = made[1].reserved_session_id.clone().unwrap();
        assert_eq!(made[2].reserved_session_id, None);
        for schedule in &made {
            let edit: UpdateScheduleRequest =
                serde_json::from_value(json!({ "name": "Renamed" })).unwrap();
            let edited = schedules::update_schedule(&state.db, &schedule.id, &edit, now, &tz)
                .await
                .unwrap();
            assert_eq!(edited.reserved_session_id, schedule.reserved_session_id);
            schedules::pause_schedule(&state.db, &schedule.id)
                .await
                .unwrap();
            schedules::resume_schedule(&state.db, &schedule.id, now, &tz)
                .await
                .unwrap();
        }
        assert_eq!(sessions(&state).await, before);
        assert!(!state.agent.is_open(&existing.id));
        assert!(db::get_session(&state.db, &reserved)
            .await
            .unwrap()
            .is_none());

        // A session target must name a session that exists.
        let missing = schedules::create_schedule(
            &state.db,
            &with_target(json!({ "kind": "session", "session_id": "nope" })),
            now,
            &tz,
        )
        .await;
        assert!(matches!(missing, Err(ScheduleError::Invalid(_))));
    }

    #[tokio::test]
    async fn a_session_target_delivers_into_that_session() {
        let state = state_with(Arc::new(Done)).await;
        let tz = new_york();
        let (existing, _) = services::chats::create_chat(&state.db, None).await.unwrap();
        let schedule = schedules::create_schedule(
            &state.db,
            &with_target(json!({ "kind": "session", "session_id": existing.id })),
            june_first(&tz, 8, 0),
            &tz,
        )
        .await
        .unwrap();
        let before = sessions(&state).await;
        let run = deliver_on(&state, &schedule, 0).await;
        assert_eq!(run.session_id.as_deref(), Some(existing.id.as_str()));
        assert_eq!(run.status, ScheduleRunStatus::Completed, "{:?}", run.error);
        assert_eq!(sessions(&state).await, before);
    }

    #[tokio::test]
    async fn a_new_once_target_makes_its_session_once_and_reuses_it() {
        let state = state_with(Arc::new(Done)).await;
        let tz = new_york();
        let schedule = schedules::create_schedule(
            &state.db,
            &with_target(json!({ "kind": "new_once" })),
            june_first(&tz, 8, 0),
            &tz,
        )
        .await
        .unwrap();
        let reserved = schedule.reserved_session_id.clone().unwrap();
        let before = sessions(&state).await;
        let first = deliver_on(&state, &schedule, 0).await;
        assert_eq!(first.session_id.as_deref(), Some(reserved.as_str()));
        assert_eq!(
            first.status,
            ScheduleRunStatus::Completed,
            "{:?}",
            first.error
        );
        assert_eq!(sessions(&state).await, before + 1);
        let second = deliver_on(&state, &schedule, 1).await;
        assert_eq!(second.session_id.as_deref(), Some(reserved.as_str()));
        assert_eq!(
            second.status,
            ScheduleRunStatus::Completed,
            "{:?}",
            second.error
        );
        assert_eq!(sessions(&state).await, before + 1);
    }

    #[tokio::test]
    async fn a_new_target_makes_a_session_per_delivery_and_a_retry_reuses_it() {
        let state = state_with(Arc::new(Done)).await;
        let api = serve(state.clone()).await;
        let tz = new_york();
        let schedule = schedules::create_schedule(
            &state.db,
            &with_target(json!({ "kind": "new" })),
            june_first(&tz, 8, 0),
            &tz,
        )
        .await
        .unwrap();
        let before = sessions(&state).await;
        let first = deliver_on(&state, &schedule, 0).await;
        let second = deliver_on(&state, &schedule, 1).await;
        assert_ne!(first.session_id, second.session_id);
        assert_eq!(sessions(&state).await, before + 2);

        // A completed run is not tried again.
        let url =
            |run: &ScheduleRun| format!("{api}/schedules/{}/runs/{}/retry", schedule.id, run.id);
        let (status, _) = send(reqwest::Method::POST, &url(&second), json!(null)).await;
        assert_eq!(status, StatusCode::CONFLICT);

        // A delivery that failed is, into the session it reserved: here the
        // model was removed, so its session was never made.
        let edit: UpdateScheduleRequest = serde_json::from_value(json!({
            "model": { "provider": "removed", "model": "x", "effort": "high" },
        }))
        .unwrap();
        let broken = schedules::update_schedule(&state.db, &schedule.id, &edit, 0, &tz)
            .await
            .unwrap();
        let (_, clock) = fake_clock(june_first(&tz, 9, 0) + 2 * 86_400_000);
        let failed = tick(&state, &clock, &tz, false).await.remove(0);
        assert_eq!(failed.status, ScheduleRunStatus::Failed);
        let reserved = failed.session_id.clone().unwrap();
        assert!(db::get_session(&state.db, &reserved)
            .await
            .unwrap()
            .is_none());
        let edit: UpdateScheduleRequest =
            serde_json::from_value(json!({ "model": model() })).unwrap();
        schedules::update_schedule(&state.db, &broken.id, &edit, 0, &tz)
            .await
            .unwrap();
        let (status, retried) = send(reqwest::Method::POST, &url(&failed), json!(null)).await;
        assert_eq!(status, StatusCode::OK, "{retried}");
        assert_eq!(retried["session_id"].as_str(), Some(reserved.as_str()));
        assert_ne!(retried["id"].as_str(), Some(failed.id.as_str()));
        let retried = finished(&state, &schedule.id, retried["id"].as_str().unwrap()).await;
        assert_eq!(
            retried.status,
            ScheduleRunStatus::Completed,
            "{:?}",
            retried.error
        );
        assert!(db::get_session(&state.db, &reserved)
            .await
            .unwrap()
            .is_some());
        assert_eq!(sessions(&state).await, before + 3);
    }
}
