//! Schedules and their runs (PRD §6.2 Scheduled chats).

use sqlx::SqlitePool;

use crate::{DbError, SessionModelRow};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleRow {
    pub id: String,
    pub name: String,
    pub prompt: String,
    /// The repeat rule as JSON.
    pub rule: String,
    pub model: SessionModelRow,
    pub folder_id: Option<String>,
    pub paused: bool,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    /// When the rule was last set, in milliseconds since the Unix epoch.
    pub rule_set_at: i64,
    /// `None` while paused.
    pub next_run_at: Option<i64>,
    /// Where it delivers: `session`, `new_once` or `new`.
    pub target: String,
    /// The session a `session` target delivers into, or the id a
    /// `new_once` target reserved.
    pub target_session_id: Option<String>,
    /// When it ended, in milliseconds since the Unix epoch; `None` while it
    /// is active or paused.
    pub ended_at: Option<i64>,
    /// The template it was made from, such as `daily_digest`.
    pub template: Option<String>,
}

/// A schedule's fields as stored, for creating or replacing one.
#[derive(Debug, Clone, Copy)]
pub struct ScheduleFields<'a> {
    pub name: &'a str,
    pub prompt: &'a str,
    pub rule: &'a str,
    pub model: &'a SessionModelRow,
    pub folder_id: Option<&'a str>,
    pub target: &'a str,
    pub target_session_id: Option<&'a str>,
}

type ScheduleTuple = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    bool,
    i64,
    i64,
    Option<i64>,
    String,
    Option<String>,
    Option<i64>,
    Option<String>,
);

const SCHEDULE_COLUMNS: &str = "id, name, prompt, rule, provider, model, effort, folder_id, \
     paused, created_at, rule_set_at, next_run_at, target, target_session_id, ended_at, template";

fn schedule(row: ScheduleTuple) -> ScheduleRow {
    let (
        id,
        name,
        prompt,
        rule,
        provider,
        model,
        effort,
        folder_id,
        paused,
        created_at,
        rule_set_at,
        next_run_at,
        target,
        target_session_id,
        ended_at,
        template,
    ) = row;
    ScheduleRow {
        id,
        name,
        prompt,
        rule,
        model: SessionModelRow {
            provider,
            model,
            effort,
        },
        folder_id,
        paused,
        created_at,
        rule_set_at,
        next_run_at,
        target,
        target_session_id,
        ended_at,
        template,
    }
}

pub async fn create_schedule(
    pool: &SqlitePool,
    fields: ScheduleFields<'_>,
    now: i64,
    next_run_at: i64,
) -> Result<ScheduleRow, DbError> {
    let row: ScheduleTuple = sqlx::query_as(&format!(
        "INSERT INTO schedules (id, name, prompt, rule, provider, model, effort, folder_id,
                                paused, created_at, rule_set_at, next_run_at, target,
                                target_session_id)
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?8, ?9, ?10, ?11)
         RETURNING {SCHEDULE_COLUMNS}"
    ))
    .bind(fields.name)
    .bind(fields.prompt)
    .bind(fields.rule)
    .bind(&fields.model.provider)
    .bind(&fields.model.model)
    .bind(&fields.model.effort)
    .bind(fields.folder_id)
    .bind(now)
    .bind(next_run_at)
    .bind(fields.target)
    .bind(fields.target_session_id)
    .fetch_one(pool)
    .await?;
    Ok(schedule(row))
}

/// Every schedule, oldest first.
pub async fn list_schedules(pool: &SqlitePool) -> Result<Vec<ScheduleRow>, DbError> {
    let rows: Vec<ScheduleTuple> = sqlx::query_as(&format!(
        "SELECT {SCHEDULE_COLUMNS} FROM schedules ORDER BY created_at, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(schedule).collect())
}

pub async fn get_schedule(pool: &SqlitePool, id: &str) -> Result<Option<ScheduleRow>, DbError> {
    let row: Option<ScheduleTuple> = sqlx::query_as(&format!(
        "SELECT {SCHEDULE_COLUMNS} FROM schedules WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(schedule))
}

/// Replaces a schedule's fields, when its rule was set and its next run
/// time; false when it does not exist.
pub async fn update_schedule(
    pool: &SqlitePool,
    id: &str,
    fields: ScheduleFields<'_>,
    rule_set_at: i64,
    next_run_at: Option<i64>,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE schedules SET name = ?2, prompt = ?3, rule = ?4, provider = ?5, model = ?6,
                              effort = ?7, folder_id = ?8, next_run_at = ?9, rule_set_at = ?10,
                              target = ?11, target_session_id = ?12
         WHERE id = ?1",
    )
    .bind(id)
    .bind(fields.name)
    .bind(fields.prompt)
    .bind(fields.rule)
    .bind(&fields.model.provider)
    .bind(&fields.model.model)
    .bind(&fields.model.effort)
    .bind(fields.folder_id)
    .bind(next_run_at)
    .bind(rule_set_at)
    .bind(fields.target)
    .bind(fields.target_session_id)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Pauses a schedule, or resumes it with its next run time; false when it
/// does not exist.
pub async fn set_schedule_paused(
    pool: &SqlitePool,
    id: &str,
    paused: bool,
    next_run_at: Option<i64>,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE schedules SET paused = ?2, next_run_at = ?3 WHERE id = ?1")
        .bind(id)
        .bind(paused)
        .bind(next_run_at)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Deletes a schedule and its run history; the chats its runs created stay.
/// False when it does not exist.
/// Records the template a schedule was made from; false when it does not
/// exist.
pub async fn set_template(pool: &SqlitePool, id: &str, template: &str) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE schedules SET template = ?2 WHERE id = ?1")
        .bind(id)
        .bind(template)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Ends a schedule at `now`: it is no longer paused and never runs again.
/// False when it does not exist.
pub async fn end_schedule(pool: &SqlitePool, id: &str, now: i64) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE schedules SET ended_at = ?2, paused = 0, next_run_at = NULL WHERE id = ?1",
    )
    .bind(id)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

pub async fn delete_schedule(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM schedules WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Every unpaused schedule whose next run is at or before `now`.
pub async fn due_schedules(pool: &SqlitePool, now: i64) -> Result<Vec<ScheduleRow>, DbError> {
    let rows: Vec<ScheduleTuple> = sqlx::query_as(&format!(
        "SELECT {SCHEDULE_COLUMNS} FROM schedules
         WHERE paused = 0 AND next_run_at IS NOT NULL AND next_run_at <= ?1
         ORDER BY next_run_at, id"
    ))
    .bind(now)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(schedule).collect())
}

/// The soonest next run of any unpaused schedule.
pub async fn earliest_next_run(pool: &SqlitePool) -> Result<Option<i64>, DbError> {
    let (at,): (Option<i64>,) = sqlx::query_as(
        "SELECT min(next_run_at) FROM schedules WHERE paused = 0 AND next_run_at IS NOT NULL",
    )
    .fetch_one(pool)
    .await?;
    Ok(at)
}

/// Sets when a schedule next runs.
pub async fn set_next_run(
    pool: &SqlitePool,
    id: &str,
    next_run_at: Option<i64>,
) -> Result<(), DbError> {
    sqlx::query("UPDATE schedules SET next_run_at = ?2 WHERE id = ?1")
        .bind(id)
        .bind(next_run_at)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRow {
    pub id: String,
    pub schedule_id: String,
    pub session_id: Option<String>,
    pub due_at: i64,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub status: String,
    pub late: bool,
    pub error: Option<String>,
    /// The presented files as JSON.
    pub files: String,
}

/// A run to record.
#[derive(Debug, Clone, Copy)]
pub struct NewRun<'a> {
    pub schedule_id: &'a str,
    pub session_id: Option<&'a str>,
    pub due_at: i64,
    pub started_at: i64,
    /// Set for a run that ends as it is recorded, such as a skipped one.
    pub finished_at: Option<i64>,
    pub status: &'a str,
    pub late: bool,
    pub error: Option<&'a str>,
}

type RunTuple = (
    String,
    String,
    Option<String>,
    i64,
    i64,
    Option<i64>,
    String,
    bool,
    Option<String>,
    String,
);

const RUN_COLUMNS: &str =
    "id, schedule_id, session_id, due_at, started_at, finished_at, status, late, error, files";

fn run(row: RunTuple) -> RunRow {
    let (id, schedule_id, session_id, due_at, started_at, finished_at, status, late, error, files) =
        row;
    RunRow {
        id,
        schedule_id,
        session_id,
        due_at,
        started_at,
        finished_at,
        status,
        late,
        error,
        files,
    }
}

pub async fn insert_run(pool: &SqlitePool, new: NewRun<'_>) -> Result<RunRow, DbError> {
    let row: RunTuple = sqlx::query_as(&format!(
        "INSERT INTO schedule_runs (id, schedule_id, session_id, due_at, started_at, finished_at,
                                    status, late, error)
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         RETURNING {RUN_COLUMNS}"
    ))
    .bind(new.schedule_id)
    .bind(new.session_id)
    .bind(new.due_at)
    .bind(new.started_at)
    .bind(new.finished_at)
    .bind(new.status)
    .bind(new.late)
    .bind(new.error)
    .fetch_one(pool)
    .await?;
    Ok(run(row))
}

/// Records how a running run ended. Does nothing to a run already finished
/// or deleted with its schedule.
pub async fn finish_run(
    pool: &SqlitePool,
    id: &str,
    finished_at: i64,
    status: &str,
    error: Option<&str>,
    files: &str,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE schedule_runs SET finished_at = ?2, status = ?3, error = ?4, files = ?5
         WHERE id = ?1 AND status = 'running'",
    )
    .bind(id)
    .bind(finished_at)
    .bind(status)
    .bind(error)
    .bind(files)
    .execute(pool)
    .await?;
    Ok(())
}

/// A schedule's runs, newest first, at most `limit`.
pub async fn list_runs(
    pool: &SqlitePool,
    schedule_id: &str,
    limit: i64,
) -> Result<Vec<RunRow>, DbError> {
    let rows: Vec<RunTuple> = sqlx::query_as(&format!(
        "SELECT {RUN_COLUMNS} FROM schedule_runs WHERE schedule_id = ?1
         ORDER BY started_at DESC, rowid DESC LIMIT ?2"
    ))
    .bind(schedule_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(run).collect())
}

/// Run `id` of schedule `schedule_id`.
pub async fn get_run(
    pool: &SqlitePool,
    schedule_id: &str,
    id: &str,
) -> Result<Option<RunRow>, DbError> {
    let row: Option<RunTuple> = sqlx::query_as(&format!(
        "SELECT {RUN_COLUMNS} FROM schedule_runs WHERE schedule_id = ?1 AND id = ?2"
    ))
    .bind(schedule_id)
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(run))
}

/// The schedule's run that is still going, if any.
pub async fn running_run(pool: &SqlitePool, schedule_id: &str) -> Result<Option<RunRow>, DbError> {
    let row: Option<RunTuple> = sqlx::query_as(&format!(
        "SELECT {RUN_COLUMNS} FROM schedule_runs
         WHERE schedule_id = ?1 AND status = 'running' LIMIT 1"
    ))
    .bind(schedule_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(run))
}

/// When the schedule's latest delivery started: its newest run that was
/// not skipped. `None` when it has never delivered.
pub async fn latest_delivery(pool: &SqlitePool, schedule_id: &str) -> Result<Option<i64>, DbError> {
    let at: Option<i64> = sqlx::query_scalar(
        "SELECT MAX(started_at) FROM schedule_runs
         WHERE schedule_id = ?1 AND status != 'skipped'",
    )
    .bind(schedule_id)
    .fetch_one(pool)
    .await?;
    Ok(at)
}

/// Marks every run still recorded as running as failed with `error`: no
/// run outlives the process that started it.
pub async fn fail_unfinished_runs(
    pool: &SqlitePool,
    now: i64,
    error: &str,
) -> Result<u64, DbError> {
    let done = sqlx::query(
        "UPDATE schedule_runs SET status = 'failed', finished_at = ?1, error = ?2
         WHERE status = 'running'",
    )
    .bind(now)
    .bind(error)
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}
