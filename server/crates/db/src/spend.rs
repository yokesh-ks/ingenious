//! What agent steps cost, as estimated when they ran (PRD 2.0 §14, #559).

use sqlx::SqlitePool;

use crate::DbError;

/// One step's estimated cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpendRow {
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    pub session_id: String,
    pub provider: String,
    pub model: String,
    /// Millionths of a US dollar.
    pub micros: i64,
}

/// Stores a step's cost.
pub async fn insert(pool: &SqlitePool, row: &SpendRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO agent_spend (at, session_id, provider, model, micros) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(row.at)
    .bind(&row.session_id)
    .bind(&row.provider)
    .bind(&row.model)
    .bind(row.micros)
    .execute(pool)
    .await?;
    Ok(())
}

/// Everything spent at or after `from`, in millionths of a US dollar.
pub async fn total_since(pool: &SqlitePool, from: i64) -> Result<i64, DbError> {
    let (total,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(micros), 0) FROM agent_spend WHERE at >= ?1")
            .bind(from)
            .fetch_one(pool)
            .await?;
    Ok(total)
}
