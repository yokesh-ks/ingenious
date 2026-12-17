//! Saved Views of work items (PRD 2.0 §8.1, #487).

use sqlx::SqlitePool;

use crate::DbError;

/// One View as stored. `filters` and `display` are JSON objects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkViewRow {
    pub id: String,
    pub name: String,
    pub filters: String,
    pub display: String,
    pub created_at: i64,
    pub updated_at: i64,
}

type Tuple = (String, String, String, String, i64, i64);

fn row((id, name, filters, display, created_at, updated_at): Tuple) -> WorkViewRow {
    WorkViewRow {
        id,
        name,
        filters,
        display,
        created_at,
        updated_at,
    }
}

const COLUMNS: &str = "id, name, filters, display, created_at, updated_at";

/// Every View, in the order they were made.
pub async fn list(pool: &SqlitePool) -> Result<Vec<WorkViewRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM work_views ORDER BY created_at, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

/// The View `id`, if there is one.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<WorkViewRow>, DbError> {
    let found: Option<Tuple> =
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM work_views WHERE id = ?1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(found.map(row))
}

/// Adds a View.
pub async fn insert(pool: &SqlitePool, view: &WorkViewRow) -> Result<(), DbError> {
    sqlx::query(&format!(
        "INSERT INTO work_views ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
    ))
    .bind(&view.id)
    .bind(&view.name)
    .bind(&view.filters)
    .bind(&view.display)
    .bind(view.created_at)
    .bind(view.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Saves the View's name, filters and display.
pub async fn update(pool: &SqlitePool, view: &WorkViewRow) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE work_views SET name = ?2, filters = ?3, display = ?4, updated_at = ?5 WHERE id = ?1",
    )
    .bind(&view.id)
    .bind(&view.name)
    .bind(&view.filters)
    .bind(&view.display)
    .bind(view.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Removes the View `id`; whether there was one.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM work_views WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}
