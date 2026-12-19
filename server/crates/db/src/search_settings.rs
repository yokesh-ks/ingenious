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

/// A chat's saved search settings: its mode, then its sources and sites as
/// JSON arrays (issue #466).
pub type Row = (String, String, String);

/// The search settings saved for `session_id`; `None` when none were saved.
pub async fn get(pool: &SqlitePool, session_id: &str) -> Result<Option<Row>, DbError> {
    Ok(sqlx::query_as(
        "SELECT mode, sources, domains FROM chat_search_settings WHERE session_id = ?1",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await?)
}

/// Saves `session_id`'s search mode, sources and sites, the last two as
/// JSON arrays.
pub async fn save(
    pool: &SqlitePool,
    session_id: &str,
    mode: &str,
    sources: &str,
    domains: &str,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO chat_search_settings (session_id, mode, sources, domains)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(session_id) DO UPDATE SET mode = excluded.mode,
             sources = excluded.sources, domains = excluded.domains",
    )
    .bind(session_id)
    .bind(mode)
    .bind(sources)
    .bind(domains)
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

    #[tokio::test]
    async fn a_chat_keeps_its_sources_and_sites() {
        let pool = crate::connect(":memory:").await.unwrap();
        let chat =
            crate::create_chat_session(&pool, std::path::Path::new("/tmp/c"), "Chat", 1, None)
                .await
                .unwrap();
        set_mode(&pool, &chat.id, "speed").await.unwrap();
        assert_eq!(
            get(&pool, &chat.id).await.unwrap(),
            Some(("speed".into(), "[]".into(), "[]".into()))
        );
        save(
            &pool,
            &chat.id,
            "quality",
            "[\"academic\"]",
            "[\"arxiv.org\"]",
        )
        .await
        .unwrap();
        assert_eq!(
            get(&pool, &chat.id).await.unwrap(),
            Some((
                "quality".into(),
                "[\"academic\"]".into(),
                "[\"arxiv.org\"]".into()
            ))
        );
    }
}
