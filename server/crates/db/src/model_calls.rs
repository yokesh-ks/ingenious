//! Each model call's tokens and time (PRD 2.0 §7, #477), summed per model
//! for Model Statistics.

use sqlx::SqlitePool;

use crate::DbError;

/// One call to record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Call {
    pub at: i64,
    pub provider: String,
    pub model: String,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub first_token_ms: Option<u64>,
    /// Step start to the settled reply; `None` when not measured.
    pub latency_ms: Option<u64>,
}

/// The calls to one model since a moment, summed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelTotal {
    pub provider: String,
    pub model: String,
    pub calls: u64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    /// The mean over the calls that measured it.
    pub avg_latency_ms: Option<u64>,
    pub avg_first_token_ms: Option<u64>,
}

fn int(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

pub async fn record(pool: &SqlitePool, call: &Call) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO model_calls (at, provider, model, input, output, cache_read, cache_write,
         first_token_ms, latency_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )
    .bind(call.at)
    .bind(&call.provider)
    .bind(&call.model)
    .bind(int(call.input))
    .bind(int(call.output))
    .bind(int(call.cache_read))
    .bind(int(call.cache_write))
    .bind(call.first_token_ms.map(int))
    .bind(call.latency_ms.map(int))
    .execute(pool)
    .await?;
    Ok(())
}

type TotalRow = (
    String,
    String,
    i64,
    i64,
    i64,
    i64,
    i64,
    Option<f64>,
    Option<f64>,
);

/// Each model's calls at or after `since`, the most used first.
pub async fn totals(pool: &SqlitePool, since: i64) -> Result<Vec<ModelTotal>, DbError> {
    let rows: Vec<TotalRow> = sqlx::query_as(
        "SELECT provider, model, COUNT(*), SUM(input), SUM(output), SUM(cache_read),
         SUM(cache_write), AVG(latency_ms), AVG(first_token_ms)
         FROM model_calls WHERE at >= ?1 GROUP BY provider, model
         ORDER BY SUM(input) + SUM(output) DESC, provider, model",
    )
    .bind(since)
    .fetch_all(pool)
    .await?;
    let n = |v: i64| u64::try_from(v).unwrap_or(0);
    let ms = |v: Option<f64>| v.map(|v| v.round().max(0.0) as u64);
    Ok(rows
        .into_iter()
        .map(
            |(provider, model, calls, input, output, cache_read, cache_write, latency, ttft)| {
                ModelTotal {
                    provider,
                    model,
                    calls: n(calls),
                    input: n(input),
                    output: n(output),
                    cache_read: n(cache_read),
                    cache_write: n(cache_write),
                    avg_latency_ms: ms(latency),
                    avg_first_token_ms: ms(ttft),
                }
            },
        )
        .collect())
}

/// Drops calls older than `before`.
pub async fn prune(pool: &SqlitePool, before: i64) -> Result<u64, DbError> {
    Ok(sqlx::query("DELETE FROM model_calls WHERE at < ?1")
        .bind(before)
        .execute(pool)
        .await?
        .rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn calls_are_summed_per_model_since_a_moment() {
        let pool = crate::connect(":memory:").await.unwrap();
        let call = |at, model: &str, input, latency| Call {
            at,
            provider: "p".into(),
            model: model.into(),
            input,
            output: 10,
            latency_ms: latency,
            ..Default::default()
        };
        record(&pool, &call(5, "old", 999, Some(1))).await.unwrap();
        record(&pool, &call(100, "a", 100, Some(300)))
            .await
            .unwrap();
        record(&pool, &call(200, "a", 50, Some(500))).await.unwrap();
        record(&pool, &call(300, "a", 50, None)).await.unwrap();
        record(&pool, &call(150, "b", 1, None)).await.unwrap();
        let got = totals(&pool, 100).await.unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].model, "a");
        assert_eq!((got[0].calls, got[0].input, got[0].output), (3, 200, 30));
        assert_eq!(got[0].avg_latency_ms, Some(400));
        assert_eq!(got[1].avg_latency_ms, None);
        assert_eq!(prune(&pool, 100).await.unwrap(), 1);
    }
}
