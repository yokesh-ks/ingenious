//! Reviewed pull requests' times (PRD 2.0 §12, #543): when each was
//! opened, merged or closed, for Reviewer's throughput metrics.

use sqlx::SqlitePool;

use crate::DbError;

/// One pull request's times, in milliseconds since the Unix epoch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PullTimes {
    /// `github` or `gitlab` (#544); empty means `github`.
    pub forge: String,
    pub repo: String,
    pub number: i64,
    pub opened_at: Option<i64>,
    pub merged_at: Option<i64>,
    pub closed_at: Option<i64>,
}

/// Notes `pull` as read from GitHub at `now`. A time GitHub left out
/// keeps the one already known.
pub async fn record(pool: &SqlitePool, pull: &PullTimes, now: i64) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO review_pulls \
         (repo, number, opened_at, merged_at, closed_at, checked_at, forge) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
         ON CONFLICT (forge, repo, number) DO UPDATE SET \
           opened_at = COALESCE(excluded.opened_at, review_pulls.opened_at), \
           merged_at = COALESCE(excluded.merged_at, review_pulls.merged_at), \
           closed_at = COALESCE(excluded.closed_at, review_pulls.closed_at), \
           checked_at = excluded.checked_at",
    )
    .bind(&pull.repo)
    .bind(pull.number)
    .bind(pull.opened_at)
    .bind(pull.merged_at)
    .bind(pull.closed_at)
    .bind(now)
    .bind(if pull.forge.is_empty() {
        "github"
    } else {
        pull.forge.as_str()
    })
    .execute(pool)
    .await?;
    Ok(())
}

/// Reviewed pull requests on `forge` worth reading again: those never
/// read, and open ones last read before `before`, the least recently read
/// first, at most `limit`.
pub async fn stale(
    pool: &SqlitePool,
    forge: &str,
    before: i64,
    limit: i64,
) -> Result<Vec<(String, i64)>, DbError> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT j.repo, j.number FROM review_jobs j \
         LEFT JOIN review_pulls p ON p.forge = j.forge AND p.repo = j.repo \
           AND p.number = j.number \
         WHERE j.state = 'done' AND j.forge = ?3 AND (p.repo IS NULL OR \
           (p.merged_at IS NULL AND p.closed_at IS NULL AND p.checked_at < ?1)) \
         GROUP BY j.repo, j.number \
         ORDER BY COALESCE(MAX(p.checked_at), 0), MAX(j.finished_at) DESC \
         LIMIT ?2",
    )
    .bind(before)
    .bind(limit)
    .bind(forge)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// A `review_pulls` row as read: forge, repo, number and the three times.
type TimesRow = (String, String, i64, Option<i64>, Option<i64>, Option<i64>);

/// The pull requests merged since `from`, and those with a review finished
/// since then.
pub async fn for_metrics(pool: &SqlitePool, from: i64) -> Result<Vec<PullTimes>, DbError> {
    let rows: Vec<TimesRow> = sqlx::query_as(
        "SELECT forge, repo, number, opened_at, merged_at, closed_at FROM review_pulls p \
         WHERE merged_at >= ?1 OR EXISTS (SELECT 1 FROM review_jobs j \
           WHERE j.forge = p.forge AND j.repo = p.repo AND j.number = p.number \
           AND j.state = 'done' AND j.finished_at >= ?1) \
         ORDER BY forge, repo, number",
    )
    .bind(from)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(forge, repo, number, opened_at, merged_at, closed_at)| PullTimes {
                forge,
                repo,
                number,
                opened_at,
                merged_at,
                closed_at,
            },
        )
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review_jobs::{self, NewJob, Posted};

    /// A finished review of `number` at commit `sha`, with `findings` as JSON.
    async fn reviewed_at(pool: &SqlitePool, number: i64, sha: &str, findings: &str, at: i64) {
        let job = NewJob {
            repo: "acme/web",
            number,
            title: "t",
            author: "sam",
            url: "https://github.com/acme/web/pull/1",
            head_sha: sha,
        };
        let row = review_jobs::add(pool, job, at).await.unwrap().unwrap();
        review_jobs::start(pool, &row.id, None, None, at)
            .await
            .unwrap();
        let posted = Posted {
            verdict: "commented",
            findings: 0,
            summary: "",
            review_url: None,
            findings_json: findings,
        };
        review_jobs::finish(pool, &row.id, posted, at + 10)
            .await
            .unwrap();
    }

    async fn reviewed(pool: &SqlitePool, number: i64, at: i64) {
        reviewed_at(pool, number, "abc", "[]", at).await;
    }

    #[tokio::test]
    async fn reviewed_pulls_are_read_until_they_close() {
        let pool = crate::connect(":memory:").await.unwrap();
        reviewed(&pool, 1, 1_000).await;
        reviewed(&pool, 2, 2_000).await;
        assert_eq!(stale(&pool, "github", 5_000, 10).await.unwrap().len(), 2);

        let open = PullTimes {
            repo: "acme/web".into(),
            number: 1,
            opened_at: Some(500),
            ..Default::default()
        };
        record(&pool, &open, 3_000).await.unwrap();
        let merged = PullTimes {
            repo: "acme/web".into(),
            number: 2,
            opened_at: Some(900),
            merged_at: Some(4_000),
            closed_at: Some(4_000),
            ..Default::default()
        };
        record(&pool, &merged, 4_000).await.unwrap();
        // The open one is read again once its last read is old enough.
        assert!(stale(&pool, "github", 3_000, 10).await.unwrap().is_empty());
        assert_eq!(
            stale(&pool, "github", 3_001, 10).await.unwrap(),
            vec![("acme/web".to_owned(), 1)]
        );
        // A later read without the opening time keeps it.
        let later = PullTimes {
            opened_at: None,
            merged_at: Some(6_000),
            ..open
        };
        record(&pool, &later, 6_000).await.unwrap();
        let found = for_metrics(&pool, 5_000).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].opened_at, found[0].merged_at),
            (Some(500), Some(6_000))
        );
        assert_eq!(for_metrics(&pool, 0).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn metric_jobs_bring_earlier_reviews_of_recent_pull_requests() {
        let pool = crate::connect(":memory:").await.unwrap();
        reviewed_at(&pool, 1, "a1", "[]", 1_000).await;
        reviewed_at(&pool, 1, "a2", "[]", 5_000).await;
        reviewed_at(&pool, 2, "b1", "[]", 1_500).await;
        let jobs = review_jobs::metric_jobs(&pool, 4_000).await.unwrap();
        let shas: Vec<&str> = jobs.iter().map(|j| j.head_sha.as_str()).collect();
        assert_eq!(shas, ["a1", "a2"]);
    }

    #[tokio::test]
    async fn the_same_commit_on_two_forges_gets_a_job_on_each() {
        let pool = crate::connect(":memory:").await.unwrap();
        let job = NewJob {
            repo: "acme/web",
            number: 4,
            title: "t",
            author: "sam",
            url: "u",
            head_sha: "abc",
        };
        let hub = review_jobs::add(&pool, job, 1).await.unwrap().unwrap();
        let lab = review_jobs::add_on(&pool, "gitlab", job, 2)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            (hub.forge.as_str(), lab.forge.as_str()),
            ("github", "gitlab")
        );
        assert_eq!(lab.trigger, "opened");
        assert!(review_jobs::add_on(&pool, "gitlab", job, 3)
            .await
            .unwrap()
            .is_none());
        review_jobs::start(&pool, &lab.id, None, None, 4)
            .await
            .unwrap();
        review_jobs::fail(&pool, &lab.id, "no", 5).await.unwrap();
        let again = review_jobs::again(&pool, &lab.id, 6)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(again.forge, "gitlab");
        // Only GitHub repositories feed memory's REVIEW.md import.
        assert_eq!(review_jobs::repos(&pool).await.unwrap(), ["acme/web"]);
        let times = PullTimes {
            forge: "gitlab".into(),
            repo: "acme/web".into(),
            number: 4,
            opened_at: Some(1),
            ..Default::default()
        };
        record(&pool, &times, 7).await.unwrap();
        let found = for_metrics(&pool, 0).await.unwrap();
        assert!(found.is_empty(), "no finished job yet");
    }
}
