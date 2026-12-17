//! Each repository's workflow of states (PRD 2.0 §8.1, #484).

use sqlx::SqlitePool;

use crate::DbError;

/// One state as stored. `state_group` is `backlog`, `unstarted`,
/// `started`, `completed` or `cancelled`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkStateRow {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub state_group: String,
    pub position: i64,
    pub created_at: i64,
}

type Tuple = (String, String, String, String, i64, i64);

fn row((id, project_id, name, state_group, position, created_at): Tuple) -> WorkStateRow {
    WorkStateRow {
        id,
        project_id,
        name,
        state_group,
        position,
        created_at,
    }
}

const COLUMNS: &str = "id, project_id, name, state_group, position, created_at";

/// The repository's states in workflow order.
pub async fn list(pool: &SqlitePool, project: &str) -> Result<Vec<WorkStateRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM work_states WHERE project_id = ?1 ORDER BY position, created_at"
    ))
    .bind(project)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

/// The state `id`, if there is one.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<WorkStateRow>, DbError> {
    let found: Option<Tuple> =
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM work_states WHERE id = ?1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(found.map(row))
}

/// Adds `defaults`, in order, when the repository has no states yet;
/// whether it added them.
pub async fn seed(pool: &SqlitePool, defaults: &[WorkStateRow]) -> Result<bool, DbError> {
    let Some(first) = defaults.first() else {
        return Ok(false);
    };
    let mut tx = pool.begin().await?;
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM work_states WHERE project_id = ?1")
        .bind(&first.project_id)
        .fetch_one(&mut *tx)
        .await?;
    if count > 0 {
        return Ok(false);
    }
    for (position, state) in defaults.iter().enumerate() {
        sqlx::query(&format!(
            "INSERT INTO work_states ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
        ))
        .bind(&state.id)
        .bind(&state.project_id)
        .bind(&state.name)
        .bind(&state.state_group)
        .bind(position as i64)
        .bind(state.created_at)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// Adds `state` after the repository's last one. The `position` given is
/// ignored; the stored row is returned.
pub async fn insert(pool: &SqlitePool, state: WorkStateRow) -> Result<WorkStateRow, DbError> {
    let mut tx = pool.begin().await?;
    let (position,): (i64,) = sqlx::query_as(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM work_states WHERE project_id = ?1",
    )
    .bind(&state.project_id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(&format!(
        "INSERT INTO work_states ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
    ))
    .bind(&state.id)
    .bind(&state.project_id)
    .bind(&state.name)
    .bind(&state.state_group)
    .bind(position)
    .bind(state.created_at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(WorkStateRow { position, ..state })
}

/// Saves the state's name and group.
pub async fn update(pool: &SqlitePool, state: &WorkStateRow) -> Result<(), DbError> {
    sqlx::query("UPDATE work_states SET name = ?2, state_group = ?3 WHERE id = ?1")
        .bind(&state.id)
        .bind(&state.name)
        .bind(&state.state_group)
        .execute(pool)
        .await?;
    Ok(())
}

/// Puts the repository's states in the order of `ids`.
pub async fn reorder(pool: &SqlitePool, project: &str, ids: &[String]) -> Result<(), DbError> {
    let mut tx = pool.begin().await?;
    for (position, id) in ids.iter().enumerate() {
        sqlx::query("UPDATE work_states SET position = ?3 WHERE id = ?1 AND project_id = ?2")
            .bind(id)
            .bind(project)
            .bind(position as i64)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}
