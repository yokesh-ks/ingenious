//! A chat's search settings (PRD 2.0 §7, issue #465).

use sqlx::SqlitePool;

use crate::DbError;

/// The search mode saved for `session_id`; `None` when none was saved.
pub async fn mode(pool: &SqlitePool, session_id: &str) -> Result<Option<String>, DbError> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT mode FROM chat_search_settings WHERE session_id = ?1")
            .bind(session_id)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(mode,)| mode))
}

/// Saves the search mode for `session_id`.
pub async fn set_mode(pool: &SqlitePool, session_id: &str, mode: &str) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO chat_search_settings (session_id, mode) VALUES (?1, ?2)
         ON CONFLICT(session_id) DO UPDATE SET mode = excluded.mode",
    )
    .bind(session_id)
    .bind(mode)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_chat_keeps_the_last_mode_saved() {
        let pool = crate::connect(":memory:").await.unwrap();
        let chat =
            crate::create_chat_session(&pool, std::path::Path::new("/tmp/c"), "Chat", 1, None)
                .await
                .unwrap();
        assert_eq!(mode(&pool, &chat.id).await.unwrap(), None);
        set_mode(&pool, &chat.id, "speed").await.unwrap();
        set_mode(&pool, &chat.id, "quality").await.unwrap();
        assert_eq!(
            mode(&pool, &chat.id).await.unwrap().as_deref(),
            Some("quality")
        );
    }
}
