//! What a bot knows about the user (PRD 2.0 §9, #531).

use sqlx::SqlitePool;

use crate::DbError;

/// Bot `bot_id`'s profile of the user; empty when it has none.
pub async fn profile(pool: &SqlitePool, bot_id: &str) -> Result<String, DbError> {
    let text: Option<String> =
        sqlx::query_scalar("SELECT profile FROM bot_profiles WHERE bot_id = ?1")
            .bind(bot_id)
            .fetch_optional(pool)
            .await?;
    Ok(text.unwrap_or_default())
}

/// Saves bot `bot_id`'s profile; an empty one is removed.
pub async fn set_profile(
    pool: &SqlitePool,
    bot_id: &str,
    profile: &str,
    now: i64,
) -> Result<(), DbError> {
    if profile.is_empty() {
        sqlx::query("DELETE FROM bot_profiles WHERE bot_id = ?1")
            .bind(bot_id)
            .execute(pool)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO bot_profiles (bot_id, profile, updated_at) VALUES (?1, ?2, ?3) \
             ON CONFLICT (bot_id) DO UPDATE SET profile = ?2, updated_at = ?3",
        )
        .bind(bot_id)
        .bind(profile)
        .bind(now)
        .execute(pool)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::{add_bot, remove_bot, BotFields};

    #[tokio::test]
    async fn a_profile_is_saved_replaced_cleared_and_goes_with_its_bot() {
        let pool = crate::connect(":memory:").await.unwrap();
        let fields = BotFields {
            name: "Ada",
            folder: "/tmp/ada",
            approval_mode: "ask",
            engine: "ingenious",
            ..Default::default()
        };
        add_bot(&pool, "b1", &fields, 1).await.unwrap();
        assert_eq!(profile(&pool, "b1").await.unwrap(), "");
        set_profile(&pool, "b1", "Prefers short answers.", 2)
            .await
            .unwrap();
        set_profile(&pool, "b1", "Works in Rust.", 3).await.unwrap();
        assert_eq!(profile(&pool, "b1").await.unwrap(), "Works in Rust.");
        set_profile(&pool, "b1", "", 4).await.unwrap();
        assert_eq!(profile(&pool, "b1").await.unwrap(), "");
        set_profile(&pool, "b1", "Works in Rust.", 5).await.unwrap();
        assert!(remove_bot(&pool, "b1").await.unwrap());
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM bot_profiles")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(left, 0);
    }
}
