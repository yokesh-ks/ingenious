//! Usage readings that providers reported (PRD 2.0 §14, #554).

use sqlx::SqlitePool;

use crate::DbError;

/// One stored reading: the report is JSON the services layer reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageRow {
    pub provider: String,
    pub account: String,
    pub fetched_at: i64,
    pub report: String,
}

type Tuple = (String, String, i64, String);

fn row((provider, account, fetched_at, report): Tuple) -> UsageRow {
    UsageRow {
        provider,
        account,
        fetched_at,
        report,
    }
}

/// Stores a reading.
pub async fn insert(pool: &SqlitePool, reading: &UsageRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO usage_reports (provider, account, fetched_at, report) \
         VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(&reading.provider)
    .bind(&reading.account)
    .bind(reading.fetched_at)
    .bind(&reading.report)
    .execute(pool)
    .await?;
    Ok(())
}

/// The newest reading of each account, by provider and account.
pub async fn latest(pool: &SqlitePool) -> Result<Vec<UsageRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(
        "SELECT provider, account, fetched_at, report FROM usage_reports r \
         WHERE id = (SELECT id FROM usage_reports n \
                     WHERE n.provider = r.provider AND n.account = r.account \
                     ORDER BY fetched_at DESC, id DESC LIMIT 1) \
         ORDER BY provider, account",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

/// The last reading of each account taken before `before`.
pub async fn last_before(pool: &SqlitePool, before: i64) -> Result<Vec<UsageRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(
        "SELECT provider, account, fetched_at, report FROM usage_reports r \
         WHERE id = (SELECT id FROM usage_reports n \
                     WHERE n.provider = r.provider AND n.account = r.account \
                       AND n.fetched_at < ?1 \
                     ORDER BY fetched_at DESC, id DESC LIMIT 1) \
         ORDER BY provider, account",
    )
    .bind(before)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

/// Every reading taken at or after `since`, oldest first.
pub async fn since(pool: &SqlitePool, since: i64) -> Result<Vec<UsageRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(
        "SELECT provider, account, fetched_at, report FROM usage_reports \
         WHERE fetched_at >= ?1 ORDER BY fetched_at, id",
    )
    .bind(since)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

/// Removes readings older than `before`; how many went.
pub async fn prune(pool: &SqlitePool, before: i64) -> Result<u64, DbError> {
    let done = sqlx::query("DELETE FROM usage_reports WHERE fetched_at < ?1")
        .bind(before)
        .execute(pool)
        .await?;
    Ok(done.rows_affected())
}
