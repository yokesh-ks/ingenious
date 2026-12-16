//! Read-only links to sessions (PRD §6.2 Session sharing).

use sqlx::SqlitePool;

use crate::DbError;

/// A session's read-only link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareRow {
    /// The link's secret part: 48 random hex digits.
    pub token: String,
    pub session_id: String,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
}

/// The session's link, made now unless it has one; `None` when there is
/// no such session.
pub async fn share_session(
    pool: &SqlitePool,
    session_id: &str,
    now: i64,
) -> Result<Option<ShareRow>, DbError> {
    let known: Option<(String,)> = sqlx::query_as("SELECT id FROM sessions WHERE id = ?1")
        .bind(session_id)
        .fetch_optional(pool)
        .await?;
    if known.is_none() {
        return Ok(None);
    }
    sqlx::query(
        "INSERT INTO session_shares (token, session_id, created_at) \
         VALUES (lower(hex(randomblob(24))), ?1, ?2) \
         ON CONFLICT(session_id) DO NOTHING",
    )
    .bind(session_id)
    .bind(now)
    .execute(pool)
    .await?;
    session_share(pool, session_id).await
}

/// The session's link, if it has one.
pub async fn session_share(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Option<ShareRow>, DbError> {
    let row: Option<(String, String, i64)> = sqlx::query_as(
        "SELECT token, session_id, created_at FROM session_shares WHERE session_id = ?1",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(token, session_id, created_at)| ShareRow {
        token,
        session_id,
        created_at,
    }))
}

/// The session a link shows, while the link works.
pub async fn shared_session(pool: &SqlitePool, token: &str) -> Result<Option<String>, DbError> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT session_id FROM session_shares WHERE token = ?1")
            .bind(token)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(id,)| id))
}

/// Revokes the session's link; false when it had none.
pub async fn revoke_share(pool: &SqlitePool, session_id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM session_shares WHERE session_id = ?1")
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_session_has_one_link_until_it_is_revoked() {
        let pool = crate::connect(":memory:").await.unwrap();
        let project = crate::upsert_project(&pool, "/tmp/p", "p", 1)
            .await
            .unwrap();
        let sid = crate::create_session(&pool, &project.id, "t", 1)
            .await
            .unwrap()
            .id;

        let first = share_session(&pool, &sid, 5).await.unwrap().unwrap();
        assert_eq!(first.token.len(), 48);
        assert_eq!(
            share_session(&pool, &sid, 6).await.unwrap(),
            Some(first.clone())
        );
        assert_eq!(
            shared_session(&pool, &first.token).await.unwrap(),
            Some(sid.clone())
        );

        assert!(revoke_share(&pool, &sid).await.unwrap());
        assert_eq!(shared_session(&pool, &first.token).await.unwrap(), None);
        assert!(!revoke_share(&pool, &sid).await.unwrap());
        let second = share_session(&pool, &sid, 7).await.unwrap().unwrap();
        assert_ne!(second.token, first.token);

        crate::delete_session(&pool, &sid).await.unwrap();
        assert_eq!(shared_session(&pool, &second.token).await.unwrap(), None);
        assert_eq!(share_session(&pool, "nope", 8).await.unwrap(), None);
    }
}
