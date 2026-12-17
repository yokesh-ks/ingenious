//! Security Hub (PRD 2.0 §13): the Overview's counts (#545), and scans
//! that run a scan type's scanners over a repository and keep what they
//! find (#546).

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use api_types::{
    SecurityFinding, SecurityOverview, SecurityScan, SeverityCounts, StartSecurityScan,
};
use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use services::security::Scanner;
use sqlx::SqlitePool;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/security/overview", get(overview))
        .route("/security/scans", get(list_scans).post(start_scan))
        .route("/security/findings", get(list_findings))
}

fn counts(by: [i64; 5]) -> SeverityCounts {
    let [critical, high, medium, low, info] = by;
    SeverityCounts {
        critical,
        high,
        medium,
        low,
        info,
    }
}

/// `GET /api/security/overview`: open findings and threats by severity,
/// and the scans.
async fn overview(
    State(state): State<Arc<AppState>>,
) -> Result<Json<SecurityOverview>, ApiFailure> {
    let seen = db::security::overview(&state.db)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(SecurityOverview {
        findings: counts(seen.findings),
        threats: counts(seen.threats),
        scans: seen.scans,
        running: seen.running,
        last_scan_at: seen.last_scan_at,
    }))
}

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn scan_of(row: db::security::ScanRow) -> SecurityScan {
    SecurityScan {
        id: row.id,
        repo: row.repo,
        branch: row.branch,
        kind: row.kind,
        state: row.state,
        session_id: row.session_id,
        findings: row.findings,
        error: row.error,
        created_at: row.created_at,
        started_at: row.started_at,
        finished_at: row.finished_at,
    }
}

fn finding_of(row: db::security::FindingRow) -> SecurityFinding {
    SecurityFinding {
        id: row.id,
        kind: row.kind,
        scan_id: row.scan_id,
        repo: row.repo,
        scanner: row.scanner,
        severity: row.severity,
        title: row.title,
        detail: row.detail,
        package: row.package,
        version: row.version,
        advisory: row.advisory,
        fix: row.fix,
        path: row.path,
        line: row.line,
        status: row.status,
        status_reason: row.status_reason,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

/// `GET /api/security/scans`: the latest scans, newest first.
async fn list_scans(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<SecurityScan>>, ApiFailure> {
    let rows = db::security::scans(&state.db, 100)
        .await
        .map_err(internal)?;
    Ok(Json(rows.into_iter().map(scan_of).collect()))
}

/// `GET /api/security/findings`: findings, worst first.
async fn list_findings(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<SecurityFinding>>, ApiFailure> {
    let rows = db::security::findings(&state.db, 500)
        .await
        .map_err(internal)?;
    Ok(Json(rows.into_iter().map(finding_of).collect()))
}

/// `POST /api/security/scans`: starts a scan of a repository, with a
/// session in it, and answers the queued scan; it runs in the background.
async fn start_scan(
    State(state): State<Arc<AppState>>,
    Json(body): Json<StartSecurityScan>,
) -> Result<(StatusCode, Json<SecurityScan>), ApiFailure> {
    if !services::security::kinds().contains(&body.kind.as_str()) {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("unknown scan type {:?}", body.kind),
        ));
    }
    let project = services::projects::get_project(&state.db, &body.project_id).await?;
    let repo = PathBuf::from(&project.path);
    let branch = body
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .map(str::to_owned);
    if let Some(branch) = &branch {
        let (dir, rev) = (repo.clone(), branch.clone());
        let known = tokio::task::spawn_blocking(move || git::is_commit(&dir, &rev))
            .await
            .unwrap_or(false);
        if !known {
            return Err(ApiFailure::new(
                StatusCode::BAD_REQUEST,
                format!("{branch:?} is not a branch of this repository"),
            ));
        }
    }
    let now = services::projects::now_ms();
    let id = db::security::add_scan(&state.db, &project.path, branch.as_deref(), &body.kind, now)
        .await
        .map_err(internal)?;
    let title = match &branch {
        Some(b) => format!("Security scan: {} on {b}", body.kind),
        None => format!("Security scan: {}", body.kind),
    };
    let session = db::create_session_with(&state.db, &project.id, &title, now, None)
        .await
        .map_err(internal)?;
    db::security::set_scan_session(&state.db, &id, &session.id)
        .await
        .map_err(internal)?;
    let pool = state.db.clone();
    let (scan_id, kind) = (id.clone(), body.kind.clone());
    tokio::spawn(async move {
        let runner: Arc<dyn Runner> = Arc::new(SystemRunner);
        if let Err(e) = run_scan(&pool, &scan_id, &repo, branch.as_deref(), &kind, runner).await {
            tracing::warn!(scan = %scan_id, "security scan failed: {e}");
        }
    });
    let row = db::security::scan(&state.db, &id)
        .await
        .map_err(internal)?
        .ok_or_else(|| internal("the scan was not saved"))?;
    Ok((StatusCode::ACCEPTED, Json(scan_of(row))))
}

/// Why a scanner's program gave no report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RunError {
    /// The program is not installed.
    Missing,
    Failed(String),
}

/// Runs a scanner's program and answers its report.
pub(crate) trait Runner: Send + Sync {
    fn run(&self, program: &str, args: &[String], dir: &Path) -> Result<String, RunError>;
}

/// Runs programs on this computer.
struct SystemRunner;

impl Runner for SystemRunner {
    fn run(&self, program: &str, args: &[String], dir: &Path) -> Result<String, RunError> {
        let out = std::process::Command::new(program)
            .args(args)
            .current_dir(dir)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => RunError::Missing,
                _ => RunError::Failed(e.to_string()),
            })?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        // Audit tools exit non-zero when they find something; the report
        // is what counts.
        if !stdout.trim().is_empty() {
            return Ok(stdout);
        }
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        if stderr.contains("no such command") || stderr.contains("No module named") {
            return Err(RunError::Missing);
        }
        Err(RunError::Failed(if stderr.is_empty() {
            format!("{program} gave no report")
        } else {
            stderr.lines().take(3).collect::<Vec<_>>().join(" ")
        }))
    }
}

/// The contents of `file` in `repo`: at `branch` when one is given,
/// otherwise as it is on disk. `None` when it is not there.
fn read_file(repo: &Path, branch: Option<&str>, file: &str) -> Option<Vec<u8>> {
    match branch {
        Some(branch) => {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(repo)
                .args(["show", &format!("{branch}:{file}")])
                .output()
                .ok()?;
            out.status.success().then_some(out.stdout)
        }
        None => std::fs::read(repo.join(file)).ok(),
    }
}

/// The program a scanner needs installed, as people know it.
fn tool_name(scanner: &dyn Scanner) -> String {
    let (program, args) = scanner.command();
    match program {
        "cargo" | "npm" => format!("{program} {}", args.first().cloned().unwrap_or_default()),
        _ => program.to_owned(),
    }
}

/// Runs a scan: copies the files each scanner reads into a folder of its
/// own, runs the scanners whose files are there, and keeps their
/// findings. The scan ends `done`, noting any scanner it could not run,
/// or `failed` when none ran.
pub(crate) async fn run_scan(
    pool: &SqlitePool,
    scan_id: &str,
    repo: &Path,
    branch: Option<&str>,
    kind: &str,
    runner: Arc<dyn Runner>,
) -> Result<(), String> {
    let now = services::projects::now_ms;
    db::security::start_scan(pool, scan_id, now())
        .await
        .map_err(|e| e.to_string())?;
    let work = utils::data_dir().join("security-scans").join(scan_id);
    let mut notes = Vec::new();
    let (mut ran, mut found) = (0, 0i64);
    let mut applied = Vec::new();
    for scanner in services::security::scanners(kind) {
        let dir = work.join(scanner.name());
        let (repo2, branch2) = (repo.to_owned(), branch.map(str::to_owned));
        let files = scanner.files();
        let copied = {
            let dir = dir.clone();
            tokio::task::spawn_blocking(move || -> Result<bool, String> {
                let mut first = true;
                for file in files {
                    let present = read_file(&repo2, branch2.as_deref(), file);
                    match present {
                        Some(bytes) => {
                            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                            std::fs::write(dir.join(file), bytes).map_err(|e| e.to_string())?;
                        }
                        None if first => return Ok(false),
                        None => {}
                    }
                    first = false;
                }
                Ok(true)
            })
            .await
            .map_err(|e| e.to_string())??
        };
        if !copied {
            continue;
        }
        applied.push(scanner.files()[0]);
        let (program, args) = scanner.command();
        let report = {
            let (runner, dir) = (runner.clone(), dir.clone());
            tokio::task::spawn_blocking(move || runner.run(program, &args, &dir))
                .await
                .map_err(|e| e.to_string())?
        };
        let findings = match report.map(|r| scanner.parse(&r, &dir)) {
            Ok(Ok(findings)) => findings,
            Ok(Err(e)) | Err(RunError::Failed(e)) => {
                notes.push(format!("{}: {e}", scanner.name()));
                continue;
            }
            Err(RunError::Missing) => {
                notes.push(format!("{} is not installed", tool_name(scanner.as_ref())));
                continue;
            }
        };
        ran += 1;
        let repo_text = repo.to_string_lossy();
        for f in &findings {
            let new = db::security::NewFinding {
                kind: "finding",
                scan_id: Some(scan_id),
                repo: &repo_text,
                scanner: &f.scanner,
                fingerprint: &f.fingerprint,
                severity: &f.severity,
                title: &f.title,
                detail: &f.detail,
                package: f.package.as_deref(),
                version: f.version.as_deref(),
                advisory: f.advisory.as_deref(),
                fix: f.fix.as_deref(),
                path: f.path.as_deref(),
                line: f.line,
            };
            db::security::record_finding(pool, &new, now())
                .await
                .map_err(|e| e.to_string())?;
        }
        found += findings.len() as i64;
    }
    let _ = std::fs::remove_dir_all(&work);
    if applied.is_empty() {
        let wanted: Vec<&str> = services::security::scanners(kind)
            .iter()
            .map(|s| s.files()[0])
            .collect();
        notes.push(format!("found none of {}", wanted.join(", ")));
    }
    let state = if ran > 0 { "done" } else { "failed" };
    let note = (!notes.is_empty()).then(|| notes.join("; "));
    db::security::finish_scan(pool, scan_id, state, found, note.as_deref(), now())
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{body::Body, http::Request};
    use services::EventService;
    use tower::ServiceExt;

    #[tokio::test]
    async fn the_overview_answers_counts_by_severity() {
        crate::test_support::chat_data_dir();
        let pool = db::connect(":memory:").await.unwrap();
        let finding = db::security::NewFinding {
            repo: "acme/web",
            scanner: "deps",
            fingerprint: "a",
            severity: "critical",
            title: "Remote code execution",
            ..Default::default()
        };
        db::security::record_finding(&pool, &finding, 1)
            .await
            .unwrap();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool,
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let res = Router::new()
            .nest("/api", router())
            .with_state(state)
            .oneshot(
                Request::get("/api/security/overview")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let seen: SecurityOverview = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(seen.findings.critical, 1);
        assert_eq!((seen.findings.total(), seen.threats.total()), (1, 0));
        assert_eq!((seen.scans, seen.last_scan_at), (0, None));
    }

    struct Fake;

    impl Runner for Fake {
        fn run(&self, program: &str, _args: &[String], dir: &Path) -> Result<String, RunError> {
            match program {
                "npm" => {
                    assert!(dir.join("package-lock.json").is_file());
                    Ok(r#"{"vulnerabilities":{"minimist":{"name":"minimist","severity":"high",
                      "via":[{"source":1,"title":"Prototype Pollution",
                      "url":"https://github.com/advisories/GHSA-1","severity":"high","range":"<1.2.6"}],
                      "fixAvailable":true}}}"#
                        .into())
                }
                _ => Err(RunError::Missing),
            }
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ig-sec-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn a_scan_keeps_findings_and_notes_scanners_it_could_not_run() {
        crate::test_support::chat_data_dir();
        let pool = db::connect(":memory:").await.unwrap();
        let repo = folder("deps");
        std::fs::write(repo.join("package-lock.json"), "{}").unwrap();
        std::fs::write(repo.join("package.json"), "{}").unwrap();
        std::fs::write(repo.join("Cargo.lock"), "").unwrap();
        let id = db::security::add_scan(&pool, "r", None, "dependencies", 1)
            .await
            .unwrap();
        run_scan(&pool, &id, &repo, None, "dependencies", Arc::new(Fake))
            .await
            .unwrap();
        let scan = db::security::scan(&pool, &id).await.unwrap().unwrap();
        assert_eq!((scan.state.as_str(), scan.findings), ("done", 1));
        assert_eq!(scan.error.as_deref(), Some("cargo audit is not installed"));
        let found = db::security::findings(&pool, 10).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].package.as_deref(), found[0].advisory.as_deref()),
            (Some("minimist"), Some("GHSA-1"))
        );
        assert_eq!(found[0].scan_id.as_deref(), Some(id.as_str()));

        // Nothing to scan: the scan fails and says what it looked for.
        let empty = folder("empty");
        let id = db::security::add_scan(&pool, "e", None, "dependencies", 2)
            .await
            .unwrap();
        run_scan(&pool, &id, &empty, None, "dependencies", Arc::new(Fake))
            .await
            .unwrap();
        let scan = db::security::scan(&pool, &id).await.unwrap().unwrap();
        assert_eq!(scan.state, "failed");
        assert!(scan
            .error
            .unwrap()
            .contains("package-lock.json, Cargo.lock, requirements.txt"));
        std::fs::remove_dir_all(repo).unwrap();
        std::fs::remove_dir_all(empty).unwrap();
    }

    #[tokio::test]
    async fn start_scan_makes_a_scan_and_a_session_and_lists_it() {
        crate::test_support::chat_data_dir();
        let pool = db::connect(":memory:").await.unwrap();
        let repo = folder("start");
        git::init(&repo).unwrap();
        let project = services::projects::open_project(&pool, &repo.to_string_lossy())
            .await
            .unwrap();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool.clone(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let app = Router::new().nest("/api", router()).with_state(state);
        let post = |body: serde_json::Value| {
            Request::post("/api/security/scans")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let res = app
            .clone()
            .oneshot(post(
                serde_json::json!({"project_id": project.id, "kind": "dependencies"}),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::ACCEPTED);
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let scan: SecurityScan = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(scan.kind, "dependencies");
        let session = scan.session_id.clone().unwrap();
        let (title,): (String,) = sqlx::query_as("SELECT title FROM sessions WHERE id = ?1")
            .bind(&session)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(title, "Security scan: dependencies");

        for bad in [
            serde_json::json!({"project_id": project.id, "kind": "nope"}),
            serde_json::json!({"project_id": project.id, "kind": "dependencies", "branch": "nope"}),
        ] {
            let res = app.clone().oneshot(post(bad)).await.unwrap();
            assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        }

        let res = app
            .clone()
            .oneshot(
                Request::get("/api/security/scans")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let listed: Vec<SecurityScan> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, scan.id);

        let res = app
            .oneshot(
                Request::get("/api/security/findings")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        std::fs::remove_dir_all(repo).unwrap();
    }
}
