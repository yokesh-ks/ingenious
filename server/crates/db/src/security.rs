//! Security Hub (PRD 2.0 §13, #545): scans and the findings every scanner
//! writes in one model, and the counts the Overview shows.

use sqlx::SqlitePool;

use crate::DbError;

/// Severities, worst first, as findings store them.
pub const SEVERITIES: [&str; 5] = ["critical", "high", "medium", "low", "info"];

/// A finding or threat as a scanner reports it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewFinding<'a> {
    /// `finding` or `threat`.
    pub kind: &'a str,
    pub scan_id: Option<&'a str>,
    pub repo: &'a str,
    pub scanner: &'a str,
    /// What makes the finding the same one on the next scan.
    pub fingerprint: &'a str,
    pub severity: &'a str,
    pub title: &'a str,
    pub detail: &'a str,
    pub package: Option<&'a str>,
    pub version: Option<&'a str>,
    pub advisory: Option<&'a str>,
    pub fix: Option<&'a str>,
    pub path: Option<&'a str>,
    pub line: Option<i64>,
}

/// Keeps `finding`. One a scanner already reported is updated and keeps
/// its status, so a dismissed finding stays dismissed. True when new.
pub async fn record_finding(
    pool: &SqlitePool,
    finding: &NewFinding<'_>,
    now: i64,
) -> Result<bool, DbError> {
    let kind = if finding.kind.is_empty() {
        "finding"
    } else {
        finding.kind
    };
    let (known,): (i64,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM security_findings \
         WHERE repo = ?1 AND scanner = ?2 AND fingerprint = ?3)",
    )
    .bind(finding.repo)
    .bind(finding.scanner)
    .bind(finding.fingerprint)
    .fetch_one(pool)
    .await?;
    sqlx::query(
        "INSERT INTO security_findings \
         (id, kind, scan_id, repo, scanner, fingerprint, severity, title, detail, package, \
          version, advisory, fix, path, line, created_at, updated_at) \
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, \
          ?12, ?13, ?14, ?15, ?15) \
         ON CONFLICT (repo, scanner, fingerprint) DO UPDATE SET \
           kind = excluded.kind, scan_id = excluded.scan_id, severity = excluded.severity, \
           title = excluded.title, detail = excluded.detail, package = excluded.package, \
           version = excluded.version, advisory = excluded.advisory, fix = excluded.fix, \
           path = excluded.path, line = excluded.line, updated_at = excluded.updated_at",
    )
    .bind(kind)
    .bind(finding.scan_id)
    .bind(finding.repo)
    .bind(finding.scanner)
    .bind(finding.fingerprint)
    .bind(finding.severity)
    .bind(finding.title)
    .bind(finding.detail)
    .bind(finding.package)
    .bind(finding.version)
    .bind(finding.advisory)
    .bind(finding.fix)
    .bind(finding.path)
    .bind(finding.line)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(known == 0)
}

/// Starts a scan record; answers its id.
pub async fn add_scan(
    pool: &SqlitePool,
    repo: &str,
    branch: Option<&str>,
    kind: &str,
    now: i64,
) -> Result<String, DbError> {
    let (id,): (String,) = sqlx::query_as(
        "INSERT INTO security_scans (id, repo, branch, kind, created_at) \
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4) RETURNING id",
    )
    .bind(repo)
    .bind(branch)
    .bind(kind)
    .bind(now)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Open findings and threats by severity, in [`SEVERITIES`] order, and
/// the scans.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overview {
    pub findings: [i64; 5],
    pub threats: [i64; 5],
    pub scans: i64,
    pub running: i64,
    pub last_scan_at: Option<i64>,
}

pub async fn overview(pool: &SqlitePool) -> Result<Overview, DbError> {
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT kind, severity, COUNT(*) FROM security_findings \
         WHERE status = 'open' GROUP BY kind, severity",
    )
    .fetch_all(pool)
    .await?;
    let mut out = Overview::default();
    for (kind, severity, count) in rows {
        let Some(at) = SEVERITIES.iter().position(|s| *s == severity) else {
            continue;
        };
        if kind == "threat" {
            out.threats[at] += count;
        } else {
            out.findings[at] += count;
        }
    }
    let (scans, running, last): (i64, i64, Option<i64>) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(state IN ('queued', 'running')), 0), MAX(created_at) \
         FROM security_scans",
    )
    .fetch_one(pool)
    .await?;
    out.scans = scans;
    out.running = running;
    out.last_scan_at = last;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding<'a>(fingerprint: &'a str, severity: &'a str, kind: &'a str) -> NewFinding<'a> {
        NewFinding {
            kind,
            repo: "acme/web",
            scanner: "deps",
            fingerprint,
            severity,
            title: "Prototype pollution",
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn the_overview_counts_open_findings_and_threats_by_severity() {
        let pool = crate::connect(":memory:").await.unwrap();
        assert_eq!(overview(&pool).await.unwrap(), Overview::default());

        assert!(record_finding(&pool, &finding("a", "high", ""), 1)
            .await
            .unwrap());
        assert!(
            record_finding(&pool, &finding("b", "critical", "finding"), 1)
                .await
                .unwrap()
        );
        assert!(record_finding(&pool, &finding("c", "low", "threat"), 1)
            .await
            .unwrap());
        // Seen again on the next scan: updated, not counted twice.
        assert!(!record_finding(&pool, &finding("a", "medium", ""), 2)
            .await
            .unwrap());
        sqlx::query("UPDATE security_findings SET status = 'dismissed' WHERE fingerprint = 'b'")
            .execute(&pool)
            .await
            .unwrap();
        // A dismissed finding stays dismissed when it is reported again.
        record_finding(&pool, &finding("b", "critical", ""), 3)
            .await
            .unwrap();
        add_scan(&pool, "acme/web", Some("main"), "dependencies", 5)
            .await
            .unwrap();

        let seen = overview(&pool).await.unwrap();
        assert_eq!(seen.findings, [0, 0, 1, 0, 0]);
        assert_eq!(seen.threats, [0, 0, 0, 1, 0]);
        assert_eq!(
            (seen.scans, seen.running, seen.last_scan_at),
            (1, 1, Some(5))
        );
    }
}
