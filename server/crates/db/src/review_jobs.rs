//! Reviewer's jobs (PRD 2.0 §12, #538): one review of one pull request at
//! one head commit.

use sqlx::SqlitePool;

use crate::DbError;

/// One stored job.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewJobRow {
    pub id: String,
    /// `owner/name`.
    pub repo: String,
    pub number: i64,
    pub title: String,
    /// The pull request author's login.
    pub author: String,
    pub url: String,
    pub head_sha: String,
    /// `opened`, `pushed`, `retry` or `rerun`.
    pub trigger: String,
    /// `queued`, `running`, `done` or `failed`.
    pub state: String,
    /// `commented` or `changes_requested`, once the review is posted.
    pub verdict: Option<String>,
    pub findings: i64,
    pub summary: Option<String>,
    pub review_url: Option<String>,
    pub error: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    /// The findings as JSON.
    pub findings_json: Option<String>,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    /// Millionths of a US dollar.
    pub cost_micros: Option<i64>,
    /// What the job did, step by step.
    pub log: Option<String>,
    /// The job a retry or re-run repeats.
    pub retry_of: Option<String>,
    /// `github` or `gitlab` (#544).
    pub forge: String,
}

const COLUMNS: &str = "id, repo, number, title, author, url, head_sha, state, verdict, \
     findings, summary, review_url, error, provider, model, created_at, started_at, finished_at, \
     trigger, findings_json, input_tokens, output_tokens, cost_micros, log, retry_of, forge";

struct Read(ReviewJobRow);

impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for Read {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;
        Ok(Self(ReviewJobRow {
            id: row.try_get(0)?,
            repo: row.try_get(1)?,
            number: row.try_get(2)?,
            title: row.try_get(3)?,
            author: row.try_get(4)?,
            url: row.try_get(5)?,
            head_sha: row.try_get(6)?,
            state: row.try_get(7)?,
            verdict: row.try_get(8)?,
            findings: row.try_get(9)?,
            summary: row.try_get(10)?,
            review_url: row.try_get(11)?,
            error: row.try_get(12)?,
            provider: row.try_get(13)?,
            model: row.try_get(14)?,
            created_at: row.try_get(15)?,
            started_at: row.try_get(16)?,
            finished_at: row.try_get(17)?,
            trigger: row.try_get(18)?,
            findings_json: row.try_get(19)?,
            input_tokens: row.try_get(20)?,
            output_tokens: row.try_get(21)?,
            cost_micros: row.try_get(22)?,
            log: row.try_get(23)?,
            retry_of: row.try_get(24)?,
            forge: row.try_get(25)?,
        }))
    }
}

/// A pull request at one head commit, to review.
#[derive(Debug, Clone, Copy)]
pub struct NewJob<'a> {
    pub repo: &'a str,
    pub number: i64,
    pub title: &'a str,
    pub author: &'a str,
    pub url: &'a str,
    pub head_sha: &'a str,
}

/// Queues a job for `job`, unless that commit already has one. Returns
/// the new job, or `None` when it was already queued. The trigger is
/// `opened` for a pull request's first job and `pushed` after that.
pub async fn add(
    pool: &SqlitePool,
    job: NewJob<'_>,
    now: i64,
) -> Result<Option<ReviewJobRow>, DbError> {
    add_on(pool, "github", job, now).await
}

/// [`add`] for a pull request on `forge`, `github` or `gitlab` (#544).
pub async fn add_on(
    pool: &SqlitePool,
    forge: &str,
    job: NewJob<'_>,
    now: i64,
) -> Result<Option<ReviewJobRow>, DbError> {
    let read: Option<Read> = sqlx::query_as(&format!(
        "INSERT OR IGNORE INTO review_jobs \
         (id, repo, number, title, author, url, head_sha, state, created_at, trigger, forge) \
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, ?5, ?6, 'queued', ?7, \
         CASE WHEN EXISTS (SELECT 1 FROM review_jobs WHERE forge = ?8 AND repo = ?1 \
         AND number = ?2) THEN 'pushed' ELSE 'opened' END, ?8) \
         RETURNING {COLUMNS}"
    ))
    .bind(job.repo)
    .bind(job.number)
    .bind(job.title)
    .bind(job.author)
    .bind(job.url)
    .bind(job.head_sha)
    .bind(now)
    .bind(forge)
    .fetch_optional(pool)
    .await?;
    Ok(read.map(|r| r.0))
}

/// The job with `id`.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<ReviewJobRow>, DbError> {
    let read: Option<Read> =
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM review_jobs WHERE id = ?1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(read.map(|r| r.0))
}

/// The newest jobs first, at most `limit`.
pub async fn list(pool: &SqlitePool, limit: i64) -> Result<Vec<ReviewJobRow>, DbError> {
    list_where(pool, Filter::default(), limit).await
}

/// Which jobs [`list_where`] returns; `None` matches any.
#[derive(Debug, Clone, Copy, Default)]
pub struct Filter<'a> {
    pub repo: Option<&'a str>,
    pub state: Option<&'a str>,
}

/// The newest jobs that match `filter` first, at most `limit`. The
/// repository matches whatever its case.
pub async fn list_where(
    pool: &SqlitePool,
    filter: Filter<'_>,
    limit: i64,
) -> Result<Vec<ReviewJobRow>, DbError> {
    let read: Vec<Read> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM review_jobs \
         WHERE (?1 IS NULL OR lower(repo) = lower(?1)) AND (?2 IS NULL OR state = ?2) \
         ORDER BY created_at DESC, rowid DESC LIMIT ?3"
    ))
    .bind(filter.repo)
    .bind(filter.state)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(read.into_iter().map(|r| r.0).collect())
}

/// The queued jobs, oldest first.
pub async fn queued(pool: &SqlitePool) -> Result<Vec<ReviewJobRow>, DbError> {
    let read: Vec<Read> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM review_jobs WHERE state = 'queued' ORDER BY created_at, rowid"
    ))
    .fetch_all(pool)
    .await?;
    Ok(read.into_iter().map(|r| r.0).collect())
}

/// A pull request Reviewer posted reviews on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewedPull {
    pub repo: String,
    pub number: i64,
    /// The addresses of the reviews posted on it.
    pub review_urls: Vec<String>,
}

/// The pull requests with a review posted since `since`, the most recently
/// reviewed first, at most `limit` (#542).
pub async fn reviewed_pulls(
    pool: &SqlitePool,
    since: i64,
    limit: i64,
) -> Result<Vec<ReviewedPull>, DbError> {
    let rows: Vec<(String, i64, String)> = sqlx::query_as(
        "SELECT repo, number, review_url FROM review_jobs \
         WHERE state = 'done' AND review_url IS NOT NULL AND finished_at >= ?1 \
         AND forge = 'github' \
         ORDER BY finished_at DESC, rowid DESC",
    )
    .bind(since)
    .fetch_all(pool)
    .await?;
    let mut pulls: Vec<ReviewedPull> = Vec::new();
    for (repo, number, url) in rows {
        match pulls
            .iter_mut()
            .find(|p| p.repo == repo && p.number == number)
        {
            Some(pull) => pull.review_urls.push(url),
            None => pulls.push(ReviewedPull {
                repo,
                number,
                review_urls: vec![url],
            }),
        }
    }
    pulls.truncate(limit.max(0) as usize);
    Ok(pulls)
}

/// A finished review, as throughput metrics read it (#543).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricJob {
    pub forge: String,
    pub repo: String,
    pub number: i64,
    pub head_sha: String,
    pub finished_at: i64,
    pub findings_json: Option<String>,
}

/// A finished job as [`metric_jobs`] reads it.
type MetricRow = (String, String, i64, String, i64, Option<String>);

/// Every finished review of the pull requests with one finished since
/// `from`, earlier ones included, oldest first (#543).
pub async fn metric_jobs(pool: &SqlitePool, from: i64) -> Result<Vec<MetricJob>, DbError> {
    let rows: Vec<MetricRow> = sqlx::query_as(
        "SELECT forge, repo, number, head_sha, finished_at, findings_json FROM review_jobs j \
         WHERE state = 'done' AND finished_at IS NOT NULL AND EXISTS ( \
           SELECT 1 FROM review_jobs k WHERE k.forge = j.forge AND k.repo = j.repo \
           AND k.number = j.number \
           AND k.state = 'done' AND k.finished_at >= ?1) \
         ORDER BY finished_at, rowid",
    )
    .bind(from)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(forge, repo, number, head_sha, finished_at, findings_json)| MetricJob {
                forge,
                repo,
                number,
                head_sha,
                finished_at,
                findings_json,
            },
        )
        .collect())
}

/// Every GitHub repository with a job, sorted (#542).
pub async fn repos(pool: &SqlitePool) -> Result<Vec<String>, DbError> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT DISTINCT repo FROM review_jobs WHERE forge = 'github' ORDER BY repo",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Queues `id`'s commit again: a retry of a failed job or a re-run of a
/// finished one. `None` when `id` is unknown, queued or running.
pub async fn again(pool: &SqlitePool, id: &str, now: i64) -> Result<Option<ReviewJobRow>, DbError> {
    let read: Option<Read> = sqlx::query_as(&format!(
        "INSERT INTO review_jobs \
         (id, repo, number, title, author, url, head_sha, state, created_at, trigger, retry_of, \
         forge) \
         SELECT lower(hex(randomblob(16))), repo, number, title, author, url, head_sha, 'queued', \
         ?2, CASE state WHEN 'failed' THEN 'retry' ELSE 'rerun' END, id, forge \
         FROM review_jobs WHERE id = ?1 AND state IN ('done', 'failed') \
         RETURNING {COLUMNS}"
    ))
    .bind(id)
    .bind(now)
    .fetch_optional(pool)
    .await?;
    Ok(read.map(|r| r.0))
}

/// Marks a queued job running with the model it uses, when one could be
/// chosen. False when another run already took it.
pub async fn start(
    pool: &SqlitePool,
    id: &str,
    provider: Option<&str>,
    model: Option<&str>,
    now: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE review_jobs SET state = 'running', provider = ?2, model = ?3, started_at = ?4, \
         error = NULL WHERE id = ?1 AND state = 'queued'",
    )
    .bind(id)
    .bind(provider)
    .bind(model)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// What a job spent and did, kept whether it finished or failed.
#[derive(Debug, Clone, Copy, Default)]
pub struct Record<'a> {
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cost_micros: Option<i64>,
    pub log: &'a str,
}

/// Keeps what a job spent and did.
pub async fn record(pool: &SqlitePool, id: &str, record: Record<'_>) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE review_jobs SET input_tokens = ?2, output_tokens = ?3, cost_micros = ?4, \
         log = ?5 WHERE id = ?1",
    )
    .bind(id)
    .bind(record.input_tokens)
    .bind(record.output_tokens)
    .bind(record.cost_micros)
    .bind(record.log)
    .execute(pool)
    .await?;
    Ok(())
}

/// What a finished review posted.
#[derive(Debug, Clone, Copy)]
pub struct Posted<'a> {
    pub verdict: &'a str,
    pub findings: i64,
    pub summary: &'a str,
    pub review_url: Option<&'a str>,
    /// The findings as JSON.
    pub findings_json: &'a str,
}

/// Marks a job done with what it posted.
pub async fn finish(
    pool: &SqlitePool,
    id: &str,
    posted: Posted<'_>,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE review_jobs SET state = 'done', verdict = ?2, findings = ?3, summary = ?4, \
         review_url = ?5, finished_at = ?6, findings_json = ?7 WHERE id = ?1",
    )
    .bind(id)
    .bind(posted.verdict)
    .bind(posted.findings)
    .bind(posted.summary)
    .bind(posted.review_url)
    .bind(now)
    .bind(posted.findings_json)
    .execute(pool)
    .await?;
    Ok(())
}

/// Marks a job failed with why.
pub async fn fail(pool: &SqlitePool, id: &str, why: &str, now: i64) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE review_jobs SET state = 'failed', error = ?2, finished_at = ?3 WHERE id = ?1",
    )
    .bind(id)
    .bind(why)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// Fails every job left running, as when the host stopped mid-review.
pub async fn fail_running(pool: &SqlitePool, why: &str, now: i64) -> Result<u64, DbError> {
    let done = sqlx::query(
        "UPDATE review_jobs SET state = 'failed', error = ?1, finished_at = ?2 \
         WHERE state = 'running'",
    )
    .bind(why)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(sha: &str) -> NewJob<'_> {
        NewJob {
            repo: "acme/web",
            number: 7,
            title: "Fix the login",
            author: "dev",
            url: "https://github.com/acme/web/pull/7",
            head_sha: sha,
        }
    }

    #[tokio::test]
    async fn each_head_commit_gets_one_job() {
        let pool = crate::connect(":memory:").await.unwrap();
        let first = add(&pool, job("aaa"), 1).await.unwrap().unwrap();
        assert_eq!(first.state, "queued");
        assert!(add(&pool, job("aaa"), 2).await.unwrap().is_none());
        let second = add(&pool, job("bbb"), 3).await.unwrap().unwrap();
        assert_eq!(queued(&pool).await.unwrap().len(), 2);

        start(&pool, &first.id, Some("anthropic"), Some("claude"), 4)
            .await
            .unwrap();
        let posted = Posted {
            verdict: "changes_requested",
            findings: 2,
            summary: "Two problems",
            review_url: Some("https://github.com/acme/web/pull/7#r1"),
            findings_json: "[]",
        };
        finish(&pool, &first.id, posted, 5).await.unwrap();
        let reviewed = reviewed_pulls(&pool, 0, 10).await.unwrap();
        assert_eq!(reviewed.len(), 1);
        assert_eq!(
            reviewed[0].review_urls,
            vec!["https://github.com/acme/web/pull/7#r1"]
        );
        assert!(reviewed_pulls(&pool, 6, 10).await.unwrap().is_empty());
        assert_eq!(repos(&pool).await.unwrap(), vec!["acme/web".to_string()]);
        start(&pool, &second.id, Some("anthropic"), Some("claude"), 6)
            .await
            .unwrap();
        assert_eq!(fail_running(&pool, "stopped", 7).await.unwrap(), 1);

        let done = get(&pool, &first.id).await.unwrap().unwrap();
        assert_eq!(done.state, "done");
        assert_eq!(done.verdict.as_deref(), Some("changes_requested"));
        assert_eq!((done.findings, done.finished_at), (2, Some(5)));
        let failed = get(&pool, &second.id).await.unwrap().unwrap();
        assert_eq!(
            (failed.state.as_str(), failed.error.as_deref()),
            ("failed", Some("stopped"))
        );
        let all = list(&pool, 10).await.unwrap();
        assert_eq!(all[0].id, second.id);
        assert_eq!(
            (first.trigger.as_str(), second.trigger.as_str()),
            ("opened", "pushed")
        );
        let failed_only = Filter {
            repo: Some("ACME/web"),
            state: Some("failed"),
        };
        let found = list_where(&pool, failed_only, 10).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, second.id);
        let elsewhere = Filter {
            repo: Some("acme/api"),
            state: None,
        };
        assert!(list_where(&pool, elsewhere, 10).await.unwrap().is_empty());
        assert!(queued(&pool).await.unwrap().is_empty());

        // A failed job is retried and a finished one re-run, on the same
        // commit; the watcher still queues nothing new for it.
        let retry = again(&pool, &second.id, 8).await.unwrap().unwrap();
        assert_eq!(
            (retry.trigger.as_str(), retry.head_sha.as_str()),
            ("retry", "bbb")
        );
        assert_eq!(retry.retry_of.as_deref(), Some(second.id.as_str()));
        let rerun = again(&pool, &first.id, 9).await.unwrap().unwrap();
        assert_eq!(rerun.trigger, "rerun");
        assert!(
            again(&pool, &rerun.id, 10).await.unwrap().is_none(),
            "still queued"
        );
        assert!(add(&pool, job("aaa"), 11).await.unwrap().is_none());

        let record_row = Record {
            input_tokens: Some(1200),
            output_tokens: Some(300),
            cost_micros: Some(4500),
            log: "Read the diff",
        };
        record(&pool, &retry.id, record_row).await.unwrap();
        let kept = get(&pool, &retry.id).await.unwrap().unwrap();
        assert_eq!(
            (kept.input_tokens, kept.cost_micros),
            (Some(1200), Some(4500))
        );
        assert_eq!(kept.log.as_deref(), Some("Read the diff"));
        let done = get(&pool, &first.id).await.unwrap().unwrap();
        assert_eq!(done.findings_json.as_deref(), Some("[]"));
    }
}
