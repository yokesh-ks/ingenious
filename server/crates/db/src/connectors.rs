//! Apps connected for bots (PRD 2.0 §9, §15, #534). Their tokens are kept
//! in the secret store; this keeps how and when each was connected.

use sqlx::SqlitePool;

use crate::DbError;

/// A connected app as stored.
#[derive(Debug, Clone, PartialEq, Eq, Default, sqlx::FromRow)]
pub struct ConnectorRow {
    pub id: String,
    pub auth: String,
    pub account: Option<String>,
    pub scopes: String,
    pub ask_every_time: bool,
    pub connected_at: i64,
}

/// Every connected app, by id.
pub async fn list(pool: &SqlitePool) -> Result<Vec<ConnectorRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT id, auth, account, scopes, ask_every_time, connected_at \
         FROM connectors ORDER BY id",
    )
    .fetch_all(pool)
    .await?)
}

/// The connected app `id`, if it is connected.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<ConnectorRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT id, auth, account, scopes, ask_every_time, connected_at \
         FROM connectors WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

/// Records app `row.id` as connected, keeping whether it asks before each
/// action when it was connected before.
pub async fn connect(pool: &SqlitePool, row: &ConnectorRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO connectors (id, auth, account, scopes, ask_every_time, connected_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT (id) DO UPDATE SET auth = ?2, account = ?3, scopes = ?4, connected_at = ?6",
    )
    .bind(&row.id)
    .bind(&row.auth)
    .bind(&row.account)
    .bind(&row.scopes)
    .bind(row.ask_every_time)
    .bind(row.connected_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Sets whether app `id` asks before each action; false when it is not
/// connected.
pub async fn set_ask_every_time(pool: &SqlitePool, id: &str, ask: bool) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE connectors SET ask_every_time = ?2 WHERE id = ?1")
        .bind(id)
        .bind(ask)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Forgets app `id`; false when it was not connected.
pub async fn disconnect(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM connectors WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_app_is_connected_set_and_disconnected() {
        let pool = crate::connect(":memory:").await.unwrap();
        let row = ConnectorRow {
            id: "github".into(),
            auth: "oauth".into(),
            account: Some("octo".into()),
            scopes: "repo".into(),
            ask_every_time: true,
            connected_at: 5,
        };
        connect(&pool, &row).await.unwrap();
        assert_eq!(get(&pool, "github").await.unwrap(), Some(row.clone()));
        assert!(set_ask_every_time(&pool, "github", false).await.unwrap());
        // Connecting again keeps the choice to ask.
        connect(
            &pool,
            &ConnectorRow {
                connected_at: 9,
                ..row.clone()
            },
        )
        .await
        .unwrap();
        let again = get(&pool, "github").await.unwrap().unwrap();
        assert!(!again.ask_every_time);
        assert_eq!(again.connected_at, 9);
        assert_eq!(list(&pool).await.unwrap().len(), 1);
        assert!(disconnect(&pool, "github").await.unwrap());
        assert!(!disconnect(&pool, "github").await.unwrap());
        assert!(!set_ask_every_time(&pool, "github", true).await.unwrap());
        assert!(list(&pool).await.unwrap().is_empty());
    }
}
