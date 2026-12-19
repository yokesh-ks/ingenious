//! The searches made on this machine (PRD 2.0 §7, issue #471).

use sqlx::SqlitePool;

use crate::DbError;

/// One saved search: its id, chat, words, kind (`web`, `images` or
/// `videos`) and when it ran, in milliseconds since 1970.
pub type Row = (i64, Option<String>, String, String, i64);

/// Keeps a search.
pub async fn add(
    pool: &SqlitePool,
    session_id: Option<&str>,
    query: &str,
    kind: &str,
    at: i64,
) -> Result<(), DbError> {
    sqlx::query("INSERT INTO search_history (session_id, query, kind, at) VALUES (?1, ?2, ?3, ?4)")
        .bind(session_id)
        .bind(query)
        .bind(kind)
        .bind(at)
        .execute(pool)
        .await?;
    Ok(())
}

/// The newest `limit` searches, newest first.
pub async fn list(pool: &SqlitePool, limit: i64) -> Result<Vec<Row>, DbError> {
    Ok(sqlx::query_as(
        "SELECT id, session_id, query, kind, at FROM search_history
         ORDER BY at DESC, id DESC LIMIT ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

/// Forgets one search; false when there was none with that id.
pub async fn remove(pool: &SqlitePool, id: i64) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM search_history WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Forgets every search.
pub async fn clear(pool: &SqlitePool) -> Result<(), DbError> {
    sqlx::query("DELETE FROM search_history")
        .execute(pool)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn history_lists_newest_first_and_clears() {
        let pool = crate::connect(":memory:").await.unwrap();
        let chat =
            crate::create_chat_session(&pool, std::path::Path::new("/tmp/h"), "Chat", 1, None)
                .await
                .unwrap();
        add(&pool, Some(&chat.id), "rust async", "web", 1)
            .await
            .unwrap();
        add(&pool, None, "red fox", "images", 2).await.unwrap();
        let rows = list(&pool, 10).await.unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].2, "red fox");
        assert_eq!(rows[1].1.as_deref(), Some(chat.id.as_str()));
        assert!(remove(&pool, rows[0].0).await.unwrap());
        assert!(!remove(&pool, rows[0].0).await.unwrap());
        assert_eq!(list(&pool, 10).await.unwrap().len(), 1);
        clear(&pool).await.unwrap();
        assert!(list(&pool, 10).await.unwrap().is_empty());
    }
}
