//! Every bot action, audited (PRD 2.0 §9, #533).

use sqlx::SqlitePool;

use crate::DbError;

/// One audited action.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct AuditRow {
    pub id: i64,
    pub bot_id: String,
    pub session_id: Option<String>,
    pub call_id: Option<String>,
    /// `bot` or `user`.
    pub actor: String,
    pub action: String,
    pub target: String,
    pub detail: String,
    pub at: i64,
}

const COLUMNS: &str = "id, bot_id, session_id, call_id, actor, action, target, detail, at";

/// Records `entry`; its id is the store's.
pub async fn add(pool: &SqlitePool, entry: &AuditRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO bot_audit (bot_id, session_id, call_id, actor, action, target, detail, at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )
    .bind(&entry.bot_id)
    .bind(&entry.session_id)
    .bind(&entry.call_id)
    .bind(&entry.actor)
    .bind(&entry.action)
    .bind(&entry.target)
    .bind(&entry.detail)
    .bind(entry.at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Bot `bot_id`'s entries older than entry `before` (all when `None`),
/// newest first, at most `limit`.
pub async fn list(
    pool: &SqlitePool,
    bot_id: &str,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<AuditRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM bot_audit WHERE bot_id = ?1 AND (?2 IS NULL OR id < ?2) \
         ORDER BY id DESC LIMIT ?3"
    ))
    .bind(bot_id)
    .bind(before)
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

/// What the bot asked to be approved for tool call `call_id`, if it asked.
pub async fn asked(pool: &SqlitePool, call_id: &str) -> Result<Option<AuditRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM bot_audit WHERE call_id = ?1 AND action = 'approval_requested' \
         ORDER BY id DESC LIMIT 1"
    ))
    .bind(call_id)
    .fetch_optional(pool)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(bot: &str, action: &str, at: i64) -> AuditRow {
        AuditRow {
            bot_id: bot.into(),
            call_id: Some(format!("c{at}")),
            actor: "bot".into(),
            action: action.into(),
            target: "shell".into(),
            at,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn entries_are_listed_per_bot_newest_first_in_pages() {
        let pool = crate::connect(":memory:").await.unwrap();
        for at in 1..=3 {
            add(&pool, &entry("b1", "tool_call", at)).await.unwrap();
        }
        add(&pool, &entry("b1", "approval_requested", 4))
            .await
            .unwrap();
        add(&pool, &entry("b2", "tool_call", 5)).await.unwrap();
        let all = list(&pool, "b1", None, 10).await.unwrap();
        assert_eq!(all.iter().map(|e| e.at).collect::<Vec<_>>(), [4, 3, 2, 1]);
        let page = list(&pool, "b1", Some(all[1].id), 2).await.unwrap();
        assert_eq!(page.iter().map(|e| e.at).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(asked(&pool, "c4").await.unwrap().unwrap().at, 4);
        assert!(asked(&pool, "c3").await.unwrap().is_none());
    }
}
