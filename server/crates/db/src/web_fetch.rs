//! The WebFetch audit (PRD 2.0 §8.5, #515).

use sqlx::SqlitePool;

use crate::DbError;

/// The most audit lines kept; older ones go as new ones come.
pub const KEPT: i64 = 10_000;

/// One audit line. `outcome` is the snake_case name the API uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRow {
    pub at: i64,
    pub session_id: String,
    pub url: String,
    pub outcome: String,
}

/// Adds a line and drops any beyond the newest [`KEPT`].
pub async fn add(pool: &SqlitePool, row: &AuditRow) -> Result<(), DbError> {
    let mut tx = pool.begin().await?;
    let id = sqlx::query(
        "INSERT INTO web_fetch_audit (at, session_id, url, outcome) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(row.at)
    .bind(&row.session_id)
    .bind(&row.url)
    .bind(&row.outcome)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    sqlx::query("DELETE FROM web_fetch_audit WHERE id <= ?1")
        .bind(id - KEPT)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// The newest `limit` lines, newest first.
pub async fn recent(pool: &SqlitePool, limit: i64) -> Result<Vec<AuditRow>, DbError> {
    let rows: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT at, session_id, url, outcome FROM web_fetch_audit ORDER BY id DESC LIMIT ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(at, session_id, url, outcome)| AuditRow {
            at,
            session_id,
            url,
            outcome,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lines_come_back_newest_first() {
        let pool = crate::connect(":memory:").await.unwrap();
        for (at, url) in [(1, "https://a.test/"), (2, "https://b.test/")] {
            let row = AuditRow {
                at,
                session_id: "s1".into(),
                url: url.into(),
                outcome: "fetched".into(),
            };
            add(&pool, &row).await.unwrap();
        }
        let rows = recent(&pool, 10).await.unwrap();
        assert_eq!(
            rows.iter().map(|r| r.url.as_str()).collect::<Vec<_>>(),
            vec!["https://b.test/", "https://a.test/"]
        );
        assert_eq!(recent(&pool, 1).await.unwrap().len(), 1);
    }
}
