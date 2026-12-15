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
    /// `None` while paused.
    pub next_run_at: Option<i64>,
}

/// A schedule's fields as stored, for creating or replacing one.
#[derive(Debug, Clone, Copy)]
pub struct ScheduleFields<'a> {
    pub name: &'a str,
    pub prompt: &'a str,
    pub rule: &'a str,
    pub model: &'a SessionModelRow,
    pub folder_id: Option<&'a str>,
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
    Option<i64>,
);

const SCHEDULE_COLUMNS: &str = "id, name, prompt, rule, provider, model, effort, folder_id, \
     paused, created_at, next_run_at";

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
        next_run_at,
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
        next_run_at,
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
                                paused, created_at, next_run_at)
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9)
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

/// Replaces a schedule's fields and next run time; false when it does not
/// exist.
pub async fn update_schedule(
    pool: &SqlitePool,
    id: &str,
    fields: ScheduleFields<'_>,
    next_run_at: Option<i64>,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE schedules SET name = ?2, prompt = ?3, rule = ?4, provider = ?5, model = ?6,
                              effort = ?7, folder_id = ?8, next_run_at = ?9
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
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Deletes a schedule and its run history; the chats its runs created stay.
/// False when it does not exist.
pub async fn delete_schedule(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM schedules WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}
