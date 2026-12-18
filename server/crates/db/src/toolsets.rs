//! Toolsets (PRD 2.0 §9, #526): which toolsets a session or a bot has
//! turned on. `None` means every toolset; the ids are kept one per line.

use sqlx::SqlitePool;

use crate::DbError;

fn joined(ids: Option<&[String]>) -> Option<String> {
    ids.map(|ids| ids.join("\n"))
}

fn split(text: Option<String>) -> Option<Vec<String>> {
    text.map(|text| {
        text.lines()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect()
    })
}

/// The toolsets a session has turned on; `None` for every toolset or no
/// such session.
pub async fn session_toolsets(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Option<Vec<String>>, DbError> {
    let text: Option<Option<String>> =
        sqlx::query_scalar("SELECT toolsets FROM sessions WHERE id = ?1")
            .bind(session_id)
            .fetch_optional(pool)
            .await?;
    Ok(split(text.flatten()))
}

/// Keeps the toolsets a session has turned on; false when there is no such
/// session.
pub async fn set_session_toolsets(
    pool: &SqlitePool,
    session_id: &str,
    ids: Option<&[String]>,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE sessions SET toolsets = ?2 WHERE id = ?1")
        .bind(session_id)
        .bind(joined(ids))
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// The toolsets a bot has turned on; `None` for every toolset or no such
/// bot.
pub async fn bot_toolsets(pool: &SqlitePool, bot_id: &str) -> Result<Option<Vec<String>>, DbError> {
    let text: Option<Option<String>> =
        sqlx::query_scalar("SELECT toolsets FROM bots WHERE id = ?1")
            .bind(bot_id)
            .fetch_optional(pool)
            .await?;
    Ok(split(text.flatten()))
}

/// Keeps the toolsets a bot has turned on; false when there is no such bot.
pub async fn set_bot_toolsets(
    pool: &SqlitePool,
    bot_id: &str,
    ids: Option<&[String]>,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE bots SET toolsets = ?2 WHERE id = ?1")
        .bind(bot_id)
        .bind(joined(ids))
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn toolsets_round_trip_with_none_meaning_every_toolset() {
        let pool = crate::connect(":memory:").await.unwrap();
        let fields = crate::bots::BotFields {
            name: "Ada",
            folder: "/tmp/ada",
            approval_mode: "ask",
            engine: "ingenious",
            ..Default::default()
        };
        crate::bots::add_bot(&pool, "b1", &fields, 1).await.unwrap();
        assert_eq!(bot_toolsets(&pool, "b1").await.unwrap(), None);
        let on = vec!["files".to_string(), "mcp:github".to_string()];
        assert!(set_bot_toolsets(&pool, "b1", Some(&on)).await.unwrap());
        assert_eq!(bot_toolsets(&pool, "b1").await.unwrap(), Some(on));
        assert!(set_bot_toolsets(&pool, "b1", Some(&[])).await.unwrap());
        assert_eq!(bot_toolsets(&pool, "b1").await.unwrap(), Some(vec![]));
        assert!(set_bot_toolsets(&pool, "b1", None).await.unwrap());
        assert_eq!(bot_toolsets(&pool, "b1").await.unwrap(), None);
        assert!(!set_bot_toolsets(&pool, "nobody", None).await.unwrap());
        assert!(!set_session_toolsets(&pool, "nobody", None).await.unwrap());
        assert_eq!(session_toolsets(&pool, "nobody").await.unwrap(), None);
    }
}
