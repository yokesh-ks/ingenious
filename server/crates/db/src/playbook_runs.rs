//! Playbook runs (PRD 2.0 §19, #611).

use sqlx::SqlitePool;

use crate::DbError;

/// A run as stored. `steps` holds each step's status, comma-separated.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct RunRow {
    pub id: String,
    pub name: String,
    pub title: String,
    pub source: String,
    pub project_id: String,
    pub session_id: Option<String>,
    pub status: String,
    pub step: i64,
    pub steps: String,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl RunRow {
    /// Each step's status.
    pub fn step_states(&self) -> Vec<String> {
        if self.steps.is_empty() {
            return Vec::new();
        }
        self.steps.split(',').map(str::to_string).collect()
    }
}

/// Where a run is: its status, current step, step statuses and error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunState<'a> {
    pub status: &'a str,
    pub step: i64,
    pub steps: &'a [String],
    pub error: Option<&'a str>,
}

const COLUMNS: &str = "id, name, title, source, project_id, session_id, status, step, steps, \
     error, created_at, updated_at";

/// Adds a run, with every step pending.
#[allow(clippy::too_many_arguments)]
pub async fn add_run(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    title: &str,
    source: &str,
    project_id: &str,
    step_count: usize,
    status: &str,
    now: i64,
) -> Result<(), DbError> {
    let steps = vec!["pending"; step_count].join(",");
    sqlx::query(
        "INSERT INTO playbook_runs (id, name, title, source, project_id, status, step, steps, \
           created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8, ?8)",
    )
    .bind(id)
    .bind(name)
    .bind(title)
    .bind(source)
    .bind(project_id)
    .bind(status)
    .bind(steps)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// Every run, newest first.
pub async fn runs(pool: &SqlitePool) -> Result<Vec<RunRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM playbook_runs ORDER BY created_at DESC, id DESC"
    ))
    .fetch_all(pool)
    .await?)
}

pub async fn run(pool: &SqlitePool, id: &str) -> Result<Option<RunRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM playbook_runs WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

pub async fn set_run_session(
    pool: &SqlitePool,
    id: &str,
    session_id: &str,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query("UPDATE playbook_runs SET session_id = ?2, updated_at = ?3 WHERE id = ?1")
        .bind(id)
        .bind(session_id)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

/// Moves a run to `state`, only while its status is one of `from`, so two
/// callers cannot both take it. True when it moved.
pub async fn move_run(
    pool: &SqlitePool,
    id: &str,
    from: &[&str],
    state: &RunState<'_>,
    now: i64,
) -> Result<bool, DbError> {
    if from.is_empty() {
        return Ok(false);
    }
    let marks = (0..from.len())
        .map(|i| format!("?{}", i + 7))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "UPDATE playbook_runs SET status = ?2, step = ?3, steps = ?4, error = ?5, \
           updated_at = ?6 WHERE id = ?1 AND status IN ({marks})"
    );
    let mut query = sqlx::query(&sql)
        .bind(id)
        .bind(state.status)
        .bind(state.step)
        .bind(state.steps.join(","))
        .bind(state.error)
        .bind(now);
    for status in from {
        query = query.bind(*status);
    }
    Ok(query.execute(pool).await?.rows_affected() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_run_is_added_read_and_moved_only_from_its_status() {
        let pool = crate::connect(":memory:").await.unwrap();
        add_run(&pool, "r1", "fix", "Fix", "src", "p1", 3, "running", 5)
            .await
            .unwrap();
        let row = run(&pool, "r1").await.unwrap().unwrap();
        assert_eq!(row.step_states(), ["pending", "pending", "pending"]);
        assert_eq!((row.status.as_str(), row.step), ("running", 0));
        set_run_session(&pool, "r1", "s1", 6).await.unwrap();

        let steps = vec!["done".to_string(), "waiting".into(), "pending".into()];
        let waiting = RunState {
            status: "waiting",
            step: 1,
            steps: &steps,
            error: None,
        };
        assert!(!move_run(&pool, "r1", &["paused"], &waiting, 7)
            .await
            .unwrap());
        assert!(move_run(&pool, "r1", &["running", "paused"], &waiting, 7)
            .await
            .unwrap());
        let row = run(&pool, "r1").await.unwrap().unwrap();
        assert_eq!(row.session_id.as_deref(), Some("s1"));
        assert_eq!(
            (row.status.as_str(), row.step, row.updated_at),
            ("waiting", 1, 7)
        );
        assert_eq!(row.step_states()[1], "waiting");

        add_run(&pool, "r2", "fix", "Fix", "src", "p1", 1, "running", 9)
            .await
            .unwrap();
        let ids: Vec<String> = runs(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(ids, ["r2", "r1"]);
        assert!(run(&pool, "nope").await.unwrap().is_none());
    }
}
