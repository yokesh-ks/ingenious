//! What the agent keeps between sessions (issue #508).

use sqlx::SqlitePool;

use crate::DbError;

/// A memory entry as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryRow {
    pub id: String,
    pub text: String,
    pub session_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

type MemoryTuple = (String, String, Option<String>, i64, i64);

const COLUMNS: &str = "id, text, session_id, created_at, updated_at";

fn row(t: MemoryTuple) -> MemoryRow {
    MemoryRow {
        id: t.0,
        text: t.1,
        session_id: t.2,
        created_at: t.3,
        updated_at: t.4,
    }
}

/// Every entry, the most recently changed first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<MemoryRow>, DbError> {
    let rows: Vec<MemoryTuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM agent_memories ORDER BY updated_at DESC, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<MemoryRow>, DbError> {
    let found: Option<MemoryTuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM agent_memories WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(found.map(row))
}

pub async fn insert(pool: &SqlitePool, entry: &MemoryRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO agent_memories (id, text, session_id, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&entry.id)
    .bind(&entry.text)
    .bind(&entry.session_id)
    .bind(entry.created_at)
    .bind(entry.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Sets an entry's text; whether it exists.
pub async fn update(pool: &SqlitePool, id: &str, text: &str, now: i64) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE agent_memories SET text = ?, updated_at = ? WHERE id = ?")
        .bind(text)
        .bind(now)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Marks an entry as kept again, so retention counts from now.
pub async fn touch(pool: &SqlitePool, id: &str, now: i64) -> Result<(), DbError> {
    sqlx::query("UPDATE agent_memories SET updated_at = ? WHERE id = ?")
        .bind(now)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Removes an entry; whether it existed.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM agent_memories WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Removes every entry last changed before `before`; how many went.
pub async fn prune(pool: &SqlitePool, before: i64) -> Result<u64, DbError> {
    let done = sqlx::query("DELETE FROM agent_memories WHERE updated_at < ?")
        .bind(before)
        .execute(pool)
        .await?;
    Ok(done.rows_affected())
}
