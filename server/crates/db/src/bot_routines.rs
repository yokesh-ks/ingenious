//! Bot routines (PRD 2.0 §9, §10, #523): which scheduled tasks belong to
//! which bot.

use sqlx::SqlitePool;

use crate::DbError;

/// Records that schedule `schedule_id` is bot `bot_id`'s routine.
pub async fn add_routine(
    pool: &SqlitePool,
    schedule_id: &str,
    bot_id: &str,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query("INSERT INTO bot_routines (schedule_id, bot_id, created_at) VALUES (?1, ?2, ?3)")
        .bind(schedule_id)
        .bind(bot_id)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

/// The schedule ids of bot `bot_id`'s routines, oldest first.
pub async fn routines(pool: &SqlitePool, bot_id: &str) -> Result<Vec<String>, DbError> {
    Ok(sqlx::query_scalar(
        "SELECT schedule_id FROM bot_routines WHERE bot_id = ?1 ORDER BY created_at, schedule_id",
    )
    .bind(bot_id)
    .fetch_all(pool)
    .await?)
}

/// The bot whose routine schedule `schedule_id` is, if any.
pub async fn routine_bot(pool: &SqlitePool, schedule_id: &str) -> Result<Option<String>, DbError> {
    Ok(
        sqlx::query_scalar("SELECT bot_id FROM bot_routines WHERE schedule_id = ?1")
            .bind(schedule_id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Forgets the routines of bot `bot_id`; their schedules stay.
pub async fn forget_bot(pool: &SqlitePool, bot_id: &str) -> Result<(), DbError> {
    sqlx::query("DELETE FROM bot_routines WHERE bot_id = ?1")
        .bind(bot_id)
        .execute(pool)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn routines_belong_to_their_bot() {
        let pool = crate::connect(":memory:").await.unwrap();
        add_routine(&pool, "s2", "b1", 2).await.unwrap();
        add_routine(&pool, "s1", "b1", 1).await.unwrap();
        add_routine(&pool, "s3", "b2", 3).await.unwrap();
        assert_eq!(routines(&pool, "b1").await.unwrap(), ["s1", "s2"]);
        assert_eq!(
            routine_bot(&pool, "s3").await.unwrap().as_deref(),
            Some("b2")
        );
        forget_bot(&pool, "b1").await.unwrap();
        assert!(routines(&pool, "b1").await.unwrap().is_empty());
        assert_eq!(routine_bot(&pool, "s1").await.unwrap(), None);
    }
}
