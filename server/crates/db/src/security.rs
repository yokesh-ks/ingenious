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

/// A scan as the Scans list shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct ScanRow {
    pub id: String,
    pub repo: String,
    pub branch: Option<String>,
    pub kind: String,
    pub state: String,
    pub session_id: Option<String>,
    pub findings: i64,
    pub error: Option<String>,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

const SCAN_COLUMNS: &str = "id, repo, branch, kind, state, session_id, findings, error, \
     created_at, started_at, finished_at";

/// The scan `id`, if there is one.
pub async fn scan(pool: &SqlitePool, id: &str) -> Result<Option<ScanRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {SCAN_COLUMNS} FROM security_scans WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

/// The latest scans, newest first.
pub async fn scans(pool: &SqlitePool, limit: i64) -> Result<Vec<ScanRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {SCAN_COLUMNS} FROM security_scans ORDER BY created_at DESC, rowid DESC LIMIT ?1"
    ))
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

/// Notes the session a scan works in.
pub async fn set_scan_session(
    pool: &SqlitePool,
    id: &str,
    session_id: &str,
) -> Result<(), DbError> {
    sqlx::query("UPDATE security_scans SET session_id = ?2 WHERE id = ?1")
        .bind(id)
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Marks a scan as running.
pub async fn start_scan(pool: &SqlitePool, id: &str, now: i64) -> Result<(), DbError> {
    sqlx::query("UPDATE security_scans SET state = 'running', started_at = ?2 WHERE id = ?1")
        .bind(id)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

/// Ends a scan: `done` or `failed`, with the findings it reported and a
/// note on anything it could not do.
pub async fn finish_scan(
    pool: &SqlitePool,
    id: &str,
    state: &str,
    findings: i64,
    error: Option<&str>,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE security_scans SET state = ?2, findings = ?3, error = ?4, finished_at = ?5 \
         WHERE id = ?1",
    )
    .bind(id)
    .bind(state)
    .bind(findings)
    .bind(error)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// A finding as the Findings list shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct FindingRow {
    pub id: String,
    pub kind: String,
    pub scan_id: Option<String>,
    pub repo: String,
    pub scanner: String,
    pub severity: String,
    pub title: String,
    pub detail: String,
    pub package: Option<String>,
    pub version: Option<String>,
    pub advisory: Option<String>,
    pub fix: Option<String>,
    pub path: Option<String>,
    pub line: Option<i64>,
    pub status: String,
    pub status_reason: Option<String>,
    pub status_at: Option<i64>,
    pub work_item_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

const FINDING_COLUMNS: &str = "id, kind, scan_id, repo, scanner, severity, title, detail, \
     package, version, advisory, fix, path, line, status, status_reason, status_at, \
     work_item_id, created_at, updated_at";

/// Statuses a finding can have.
pub const STATUSES: [&str; 4] = ["open", "dismissed", "false_positive", "fixed"];

/// Which findings a list keeps. Empty fields keep everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindingFilter {
    /// `finding` or `threat`.
    pub kind: Option<String>,
    /// Severities to keep.
    pub severities: Vec<String>,
    pub status: Option<String>,
}

/// Findings that pass `filter`, worst first, then newest.
pub async fn findings(
    pool: &SqlitePool,
    filter: &FindingFilter,
    limit: i64,
) -> Result<Vec<FindingRow>, DbError> {
    let mut sql = format!("SELECT {FINDING_COLUMNS} FROM security_findings WHERE 1 = 1");
    if filter.kind.is_some() {
        sql.push_str(" AND kind = ?1");
    }
    if filter.status.is_some() {
        sql.push_str(" AND status = ?2");
    }
    if !filter.severities.is_empty() {
        sql.push_str(" AND instr(',' || ?3 || ',', ',' || severity || ',') > 0");
    }
    sql.push_str(
        " ORDER BY CASE severity WHEN 'critical' THEN 0 WHEN 'high' THEN 1 WHEN 'medium' THEN 2 \
           WHEN 'low' THEN 3 ELSE 4 END, updated_at DESC, rowid DESC LIMIT ?4",
    );
    let severities = filter.severities.join(",");
    Ok(sqlx::query_as(&sql)
        .bind(filter.kind.as_deref())
        .bind(filter.status.as_deref())
        .bind(severities)
        .bind(limit)
        .fetch_all(pool)
        .await?)
}

/// The finding `id`, if there is one.
pub async fn finding(pool: &SqlitePool, id: &str) -> Result<Option<FindingRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {FINDING_COLUMNS} FROM security_findings WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

/// Sets a finding's status and why. False when there is no such finding.
pub async fn set_status(
    pool: &SqlitePool,
    id: &str,
    status: &str,
    reason: Option<&str>,
    now: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE security_findings SET status = ?2, status_reason = ?3, status_at = ?4 WHERE id = ?1",
    )
    .bind(id)
    .bind(status)
    .bind(reason)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Notes the work item that tracks a finding's fix.
pub async fn link_work_item(
    pool: &SqlitePool,
    id: &str,
    work_item_id: &str,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE security_findings SET work_item_id = ?2 WHERE id = ?1")
        .bind(id)
        .bind(work_item_id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// A session started to fix a finding, as the Sessions list shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct RemediationRow {
    pub id: String,
    pub finding_id: String,
    pub session_id: String,
    /// The pull request state last seen, when the session opened one.
    pub pr_state: Option<String>,
    pub created_at: i64,
}

/// Records that `session_id` works on fixing `finding_id`; answers its id.
pub async fn add_remediation(
    pool: &SqlitePool,
    finding_id: &str,
    session_id: &str,
    now: i64,
) -> Result<String, DbError> {
    let (id,): (String,) = sqlx::query_as(
        "INSERT INTO security_remediations (id, finding_id, session_id, created_at, updated_at) \
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?3) RETURNING id",
    )
    .bind(finding_id)
    .bind(session_id)
    .bind(now)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// The latest remediation sessions, newest first.
pub async fn remediations(pool: &SqlitePool, limit: i64) -> Result<Vec<RemediationRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT id, finding_id, session_id, pr_state, created_at FROM security_remediations \
         ORDER BY created_at DESC, rowid DESC LIMIT ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

/// Notes the pull request state last seen for a remediation.
pub async fn set_remediation_pr_state(
    pool: &SqlitePool,
    id: &str,
    pr_state: &str,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query("UPDATE security_remediations SET pr_state = ?2, updated_at = ?3 WHERE id = ?1")
        .bind(id)
        .bind(pr_state)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

/// An external tool the Hub syncs findings from.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct ConnectionRow {
    pub id: String,
    pub provider: String,
    pub name: String,
    pub project_id: String,
    pub url: Option<String>,
    /// `new`, `syncing`, `ok` or `error`.
    pub status: String,
    pub last_sync_at: Option<i64>,
    pub last_error: Option<String>,
    pub findings: i64,
    pub rate_limit: Option<i64>,
    pub rate_remaining: Option<i64>,
    pub created_at: i64,
}

const CONNECTION_COLUMNS: &str = "id, provider, name, project_id, url, status, last_sync_at, \
     last_error, findings, rate_limit, rate_remaining, created_at";

/// Adds a connection; answers its id.
pub async fn add_connection(
    pool: &SqlitePool,
    provider: &str,
    name: &str,
    project_id: &str,
    url: Option<&str>,
    now: i64,
) -> Result<String, DbError> {
    let (id,): (String,) = sqlx::query_as(
        "INSERT INTO security_connections (id, provider, name, project_id, url, created_at) \
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, ?5) RETURNING id",
    )
    .bind(provider)
    .bind(name)
    .bind(project_id)
    .bind(url)
    .bind(now)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Every connection, oldest first.
pub async fn connections(pool: &SqlitePool) -> Result<Vec<ConnectionRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {CONNECTION_COLUMNS} FROM security_connections ORDER BY created_at, rowid"
    ))
    .fetch_all(pool)
    .await?)
}

pub async fn connection(pool: &SqlitePool, id: &str) -> Result<Option<ConnectionRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {CONNECTION_COLUMNS} FROM security_connections WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

/// Removes a connection. False when there is no such connection.
pub async fn remove_connection(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM security_connections WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Marks a connection as syncing. False when it already is, so two syncs
/// never run at once.
pub async fn start_sync(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE security_connections SET status = 'syncing' WHERE id = ?1 AND status != 'syncing'",
    )
    .bind(id)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// How a sync ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncResult<'a> {
    pub error: Option<&'a str>,
    pub findings: i64,
    pub rate_limit: Option<i64>,
    pub rate_remaining: Option<i64>,
}

/// Ends a sync: `ok`, or `error` with why. A failed sync keeps the last
/// finding count.
pub async fn finish_sync(
    pool: &SqlitePool,
    id: &str,
    result: &SyncResult<'_>,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE security_connections SET \
           status = CASE WHEN ?2 IS NULL THEN 'ok' ELSE 'error' END, \
           last_error = ?2, last_sync_at = ?3, \
           findings = CASE WHEN ?2 IS NULL THEN ?4 ELSE findings END, \
           rate_limit = coalesce(?5, rate_limit), rate_remaining = coalesce(?6, rate_remaining) \
         WHERE id = ?1",
    )
    .bind(id)
    .bind(result.error)
    .bind(now)
    .bind(result.findings)
    .bind(result.rate_limit)
    .bind(result.rate_remaining)
    .execute(pool)
    .await?;
    Ok(())
}

/// A red-team simulation: `pending` until approved or `rejected`, then
/// `running`, `done` or `failed`.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct SimulationRow {
    pub id: String,
    pub project_id: String,
    pub repo: String,
    /// Scenario ids, comma-separated.
    pub scenarios: String,
    pub state: String,
    pub session_id: Option<String>,
    pub threats: i64,
    pub error: Option<String>,
    pub requested_at: i64,
    pub decided_at: Option<i64>,
    pub finished_at: Option<i64>,
}

const SIMULATION_COLUMNS: &str = "id, project_id, repo, scenarios, state, session_id, threats, \
     error, requested_at, decided_at, finished_at";

/// Asks for a simulation; it waits for approval. Answers its id.
pub async fn request_simulation(
    pool: &SqlitePool,
    project_id: &str,
    repo: &str,
    scenarios: &str,
    now: i64,
) -> Result<String, DbError> {
    let (id,): (String,) = sqlx::query_as(
        "INSERT INTO security_simulations (id, project_id, repo, scenarios, requested_at) \
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4) RETURNING id",
    )
    .bind(project_id)
    .bind(repo)
    .bind(scenarios)
    .bind(now)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn simulation(pool: &SqlitePool, id: &str) -> Result<Option<SimulationRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {SIMULATION_COLUMNS} FROM security_simulations WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

/// The latest simulations, newest first.
pub async fn simulations(pool: &SqlitePool, limit: i64) -> Result<Vec<SimulationRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {SIMULATION_COLUMNS} FROM security_simulations \
         ORDER BY requested_at DESC, rowid DESC LIMIT ?1"
    ))
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

/// Decides a pending simulation: `running` when approved, `rejected`
/// otherwise. False when it is not pending, so it is decided once.
pub async fn decide_simulation(
    pool: &SqlitePool,
    id: &str,
    state: &str,
    now: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE security_simulations SET state = ?2, decided_at = ?3 \
         WHERE id = ?1 AND state = 'pending'",
    )
    .bind(id)
    .bind(state)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Notes the session a simulation runs in.
pub async fn set_simulation_session(
    pool: &SqlitePool,
    id: &str,
    session_id: &str,
) -> Result<(), DbError> {
    sqlx::query("UPDATE security_simulations SET session_id = ?2 WHERE id = ?1")
        .bind(id)
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Ends a running simulation: `done` with the threats it logged, or
/// `failed` with why.
pub async fn finish_simulation(
    pool: &SqlitePool,
    id: &str,
    threats: i64,
    error: Option<&str>,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE security_simulations SET \
           state = CASE WHEN ?3 IS NULL THEN 'done' ELSE 'failed' END, \
           threats = ?2, error = ?3, finished_at = ?4 \
         WHERE id = ?1 AND state = 'running'",
    )
    .bind(id)
    .bind(threats)
    .bind(error)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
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

/// The id of repository `repo`'s Security Bot, if it has one (#552).
pub async fn security_bot(pool: &SqlitePool, repo: &str) -> Result<Option<String>, DbError> {
    Ok(
        sqlx::query_scalar("SELECT bot_id FROM security_bots WHERE repo = ?1")
            .bind(repo)
            .fetch_optional(pool)
            .await?,
    )
}

/// Makes bot `bot_id` repository `repo`'s Security Bot.
pub async fn set_security_bot(
    pool: &SqlitePool,
    repo: &str,
    bot_id: &str,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO security_bots (repo, bot_id, created_at) VALUES (?1, ?2, ?3) \
         ON CONFLICT (repo) DO UPDATE SET bot_id = excluded.bot_id, created_at = excluded.created_at",
    )
    .bind(repo)
    .bind(bot_id)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// The repository whose Security Bot bot `bot_id` is, if it is one.
pub async fn security_bot_repo(pool: &SqlitePool, bot_id: &str) -> Result<Option<String>, DbError> {
    Ok(
        sqlx::query_scalar("SELECT repo FROM security_bots WHERE bot_id = ?1 LIMIT 1")
            .bind(bot_id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Every repository's Security Bot, by repository.
pub async fn security_bots(pool: &SqlitePool) -> Result<Vec<(String, String)>, DbError> {
    Ok(
        sqlx::query_as("SELECT repo, bot_id FROM security_bots ORDER BY repo")
            .fetch_all(pool)
            .await?,
    )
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
    async fn connections_sync_one_at_a_time_and_keep_their_last_result() {
        let pool = crate::connect(":memory:").await.unwrap();
        let id = add_connection(&pool, "osv", "OSV", "p1", None, 1)
            .await
            .unwrap();
        assert!(start_sync(&pool, &id).await.unwrap());
        assert!(!start_sync(&pool, &id).await.unwrap());
        let ok = SyncResult {
            findings: 3,
            rate_limit: Some(100),
            rate_remaining: Some(99),
            ..Default::default()
        };
        finish_sync(&pool, &id, &ok, 2).await.unwrap();
        assert!(start_sync(&pool, &id).await.unwrap());
        let failed = SyncResult {
            error: Some("offline"),
            ..Default::default()
        };
        finish_sync(&pool, &id, &failed, 3).await.unwrap();
        let seen = connection(&pool, &id).await.unwrap().unwrap();
        assert_eq!(seen.status, "error");
        assert_eq!(seen.last_error.as_deref(), Some("offline"));
        assert_eq!((seen.findings, seen.last_sync_at), (3, Some(3)));
        assert_eq!(
            (seen.rate_limit, seen.rate_remaining),
            (Some(100), Some(99))
        );
        assert_eq!(connections(&pool).await.unwrap().len(), 1);
        assert!(remove_connection(&pool, &id).await.unwrap());
        assert!(!remove_connection(&pool, &id).await.unwrap());
    }

    #[tokio::test]
    async fn simulations_are_decided_once_and_end_once() {
        let pool = crate::connect(":memory:").await.unwrap();
        let id = request_simulation(&pool, "p1", "/src/web", "injection,ssrf", 1)
            .await
            .unwrap();
        let other = request_simulation(&pool, "p1", "/src/web", "ssrf", 2)
            .await
            .unwrap();
        assert_eq!(
            simulation(&pool, &id).await.unwrap().unwrap().state,
            "pending"
        );
        assert!(decide_simulation(&pool, &id, "running", 3).await.unwrap());
        assert!(!decide_simulation(&pool, &id, "rejected", 4).await.unwrap());
        assert!(decide_simulation(&pool, &other, "rejected", 4)
            .await
            .unwrap());
        // A rejected one never ends as done.
        finish_simulation(&pool, &other, 2, None, 5).await.unwrap();
        set_simulation_session(&pool, &id, "s1").await.unwrap();
        finish_simulation(&pool, &id, 2, None, 6).await.unwrap();
        let seen = simulations(&pool, 10).await.unwrap();
        assert_eq!(
            seen.iter()
                .map(|s| (s.state.as_str(), s.threats))
                .collect::<Vec<_>>(),
            vec![("rejected", 0), ("done", 2)]
        );
        assert_eq!(seen[1].session_id.as_deref(), Some("s1"));
        assert_eq!(seen[1].decided_at, Some(3));
    }

    #[tokio::test]
    async fn remediations_list_newest_first_and_keep_their_pull_request_state() {
        let pool = crate::connect(":memory:").await.unwrap();
        let first = add_remediation(&pool, "f1", "s1", 1).await.unwrap();
        add_remediation(&pool, "f2", "s2", 2).await.unwrap();
        set_remediation_pr_state(&pool, &first, "merged", 3)
            .await
            .unwrap();
        let seen = remediations(&pool, 10).await.unwrap();
        assert_eq!(
            seen.iter()
                .map(|r| (r.session_id.as_str(), r.pr_state.as_deref()))
                .collect::<Vec<_>>(),
            vec![("s2", None), ("s1", Some("merged"))]
        );
        assert_eq!(remediations(&pool, 1).await.unwrap().len(), 1);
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

    #[tokio::test]
    async fn scans_move_from_queued_to_done_and_findings_list_worst_first() {
        let pool = crate::connect(":memory:").await.unwrap();
        let id = add_scan(&pool, "/src/web", Some("main"), "dependencies", 1)
            .await
            .unwrap();
        set_scan_session(&pool, &id, "s1").await.unwrap();
        start_scan(&pool, &id, 2).await.unwrap();
        assert_eq!(scan(&pool, &id).await.unwrap().unwrap().state, "running");
        finish_scan(&pool, &id, "done", 2, Some("skipped pip-audit"), 3)
            .await
            .unwrap();
        let seen = scans(&pool, 10).await.unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(
            (
                seen[0].state.as_str(),
                seen[0].session_id.as_deref(),
                seen[0].findings,
                seen[0].finished_at
            ),
            ("done", Some("s1"), 2, Some(3))
        );
        assert!(scan(&pool, "nope").await.unwrap().is_none());

        record_finding(&pool, &finding("a", "low", ""), 1)
            .await
            .unwrap();
        record_finding(&pool, &finding("b", "critical", ""), 1)
            .await
            .unwrap();
        record_finding(&pool, &finding("c", "high", "threat"), 1)
            .await
            .unwrap();
        let only_findings = FindingFilter {
            kind: Some("finding".into()),
            ..Default::default()
        };
        let listed: Vec<String> = findings(&pool, &only_findings, 10)
            .await
            .unwrap()
            .into_iter()
            .map(|f| f.severity)
            .collect();
        assert_eq!(listed, ["critical", "low"]);

        let worst = FindingFilter {
            severities: vec!["critical".into(), "high".into()],
            ..Default::default()
        };
        let listed = findings(&pool, &worst, 10).await.unwrap();
        assert_eq!(listed.len(), 2);
        let id = listed[0].id.clone();
        assert!(set_status(&pool, &id, "dismissed", Some("test fixture"), 9)
            .await
            .unwrap());
        assert!(link_work_item(&pool, &id, "w1").await.unwrap());
        let seen = super::finding(&pool, &id).await.unwrap().unwrap();
        assert_eq!(
            (
                seen.status.as_str(),
                seen.status_reason.as_deref(),
                seen.status_at,
                seen.work_item_id.as_deref()
            ),
            ("dismissed", Some("test fixture"), Some(9), Some("w1"))
        );
        let open = FindingFilter {
            status: Some("open".into()),
            ..Default::default()
        };
        assert_eq!(findings(&pool, &open, 10).await.unwrap().len(), 2);
        assert!(!set_status(&pool, "nope", "open", None, 1).await.unwrap());
    }
}
