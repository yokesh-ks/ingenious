//! The connector tools each artifact page may call, and the record of the
//! calls it made (PRD 2.0 §11, #460).

use sqlx::SqlitePool;

use crate::DbError;

/// A tool the user let an artifact call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantRow {
    pub tool: String,
    pub granted_at: i64,
}

/// One call an artifact page made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRow {
    pub tool: String,
    /// `false` when the call was refused because the tool was not allowed.
    pub allowed: bool,
    pub is_error: bool,
    pub created_at: i64,
}

/// The tools artifact `artifact_id` may call, by name.
pub async fn grants(pool: &SqlitePool, artifact_id: &str) -> Result<Vec<GrantRow>, DbError> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT tool, granted_at FROM artifact_tool_grants WHERE artifact_id = ?1 ORDER BY tool",
    )
    .bind(artifact_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(tool, granted_at)| GrantRow { tool, granted_at })
        .collect())
}

/// Whether artifact `artifact_id` may call `tool`.
pub async fn granted(pool: &SqlitePool, artifact_id: &str, tool: &str) -> Result<bool, DbError> {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT 1 FROM artifact_tool_grants WHERE artifact_id = ?1 AND tool = ?2")
            .bind(artifact_id)
            .bind(tool)
            .fetch_optional(pool)
            .await?;
    Ok(row.is_some())
}

/// Lets artifact `artifact_id` call `tool`; granting it again keeps the
/// first time.
pub async fn grant(
    pool: &SqlitePool,
    artifact_id: &str,
    tool: &str,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO artifact_tool_grants (artifact_id, tool, granted_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(artifact_id, tool) DO NOTHING",
    )
    .bind(artifact_id)
    .bind(tool)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// Stops artifact `artifact_id` calling `tool`; `false` when it could not.
pub async fn revoke(pool: &SqlitePool, artifact_id: &str, tool: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM artifact_tool_grants WHERE artifact_id = ?1 AND tool = ?2")
        .bind(artifact_id)
        .bind(tool)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Records one call an artifact page made.
pub async fn record(pool: &SqlitePool, artifact_id: &str, call: &CallRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO artifact_tool_calls (artifact_id, tool, allowed, is_error, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(artifact_id)
    .bind(&call.tool)
    .bind(call.allowed)
    .bind(call.is_error)
    .bind(call.created_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Artifact `artifact_id`'s most recent calls, newest first; at most
/// `limit`.
pub async fn calls(
    pool: &SqlitePool,
    artifact_id: &str,
    limit: i64,
) -> Result<Vec<CallRow>, DbError> {
    let rows: Vec<(String, bool, bool, i64)> = sqlx::query_as(
        "SELECT tool, allowed, is_error, created_at FROM artifact_tool_calls
         WHERE artifact_id = ?1 ORDER BY created_at DESC, id DESC LIMIT ?2",
    )
    .bind(artifact_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(tool, allowed, is_error, created_at)| CallRow {
            tool,
            allowed,
            is_error,
            created_at,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn grants_are_kept_revoked_and_calls_recorded() {
        let pool = crate::connect(":memory:").await.unwrap();
        assert!(!granted(&pool, "a1", "mcp__w__now").await.unwrap());
        grant(&pool, "a1", "mcp__w__now", 5).await.unwrap();
        grant(&pool, "a1", "mcp__w__now", 9).await.unwrap();
        assert!(granted(&pool, "a1", "mcp__w__now").await.unwrap());
        assert!(!granted(&pool, "a2", "mcp__w__now").await.unwrap());
        assert_eq!(
            grants(&pool, "a1").await.unwrap(),
            vec![GrantRow {
                tool: "mcp__w__now".into(),
                granted_at: 5
            }]
        );
        for (n, allowed) in [(1, false), (2, true)] {
            let call = CallRow {
                tool: "mcp__w__now".into(),
                allowed,
                is_error: false,
                created_at: n,
            };
            record(&pool, "a1", &call).await.unwrap();
        }
        let listed = calls(&pool, "a1", 10).await.unwrap();
        assert_eq!(listed.len(), 2);
        assert!(listed[0].allowed && !listed[1].allowed);
        assert!(revoke(&pool, "a1", "mcp__w__now").await.unwrap());
        assert!(!revoke(&pool, "a1", "mcp__w__now").await.unwrap());
    }
}
