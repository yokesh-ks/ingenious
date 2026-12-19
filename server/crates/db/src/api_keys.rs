//! Keys for the host's OpenAI-compatible API (Issue #479). A revoked key is
//! deleted, so every row is a key that still works.

use sqlx::SqlitePool;

use crate::DbError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiKeyRow {
    pub id: String,
    pub name: String,
    pub prefix: String,
    /// What the key may do, comma-separated, such as `models,chat`.
    pub scopes: String,
    /// Requests allowed per minute.
    pub rate_limit: i64,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    pub last_used_at: Option<i64>,
}

type Row = (String, String, String, String, i64, i64, Option<i64>);

const COLUMNS: &str = "id, name, prefix, scopes, rate_limit, created_at, last_used_at";

fn key((id, name, prefix, scopes, rate_limit, created_at, last_used_at): Row) -> ApiKeyRow {
    ApiKeyRow {
        id,
        name,
        prefix,
        scopes,
        rate_limit,
        created_at,
        last_used_at,
    }
}

/// Adds a key, kept only as `hash`.
pub async fn create(pool: &SqlitePool, row: &ApiKeyRow, hash: &str) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO api_keys (id, name, prefix, hash, scopes, rate_limit, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )
    .bind(&row.id)
    .bind(&row.name)
    .bind(&row.prefix)
    .bind(hash)
    .bind(&row.scopes)
    .bind(row.rate_limit)
    .bind(row.created_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Every key, newest first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<ApiKeyRow>, DbError> {
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM api_keys ORDER BY created_at DESC, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(key).collect())
}

/// The key whose hash is `hash`, if it has not been revoked.
pub async fn by_hash(pool: &SqlitePool, hash: &str) -> Result<Option<ApiKeyRow>, DbError> {
    let row: Option<Row> =
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM api_keys WHERE hash = ?1"))
            .bind(hash)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(key))
}

/// Records that a key was just used.
pub async fn touch(pool: &SqlitePool, id: &str, now: i64) -> Result<(), DbError> {
    sqlx::query("UPDATE api_keys SET last_used_at = ?2 WHERE id = ?1")
        .bind(id)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

/// Revokes a key; false when there was none.
pub async fn revoke(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM api_keys WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_key_is_found_by_its_hash_until_revoked() {
        let pool = crate::connect(":memory:").await.unwrap();
        let row = ApiKeyRow {
            id: "k1".into(),
            name: "Editor".into(),
            prefix: "ing_ab12".into(),
            scopes: "models,chat".into(),
            rate_limit: 60,
            created_at: 1,
            last_used_at: None,
        };
        create(&pool, &row, "h1").await.unwrap();
        assert_eq!(by_hash(&pool, "h1").await.unwrap(), Some(row.clone()));
        touch(&pool, "k1", 5).await.unwrap();
        assert_eq!(list(&pool).await.unwrap()[0].last_used_at, Some(5));
        assert!(revoke(&pool, "k1").await.unwrap());
        assert_eq!(by_hash(&pool, "h1").await.unwrap(), None);
        assert!(!revoke(&pool, "k1").await.unwrap());
    }
}
