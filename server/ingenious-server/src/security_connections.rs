//! Security Hub connections (PRD 2.0 §13, #550): external security tools
//! added with their API key where they need one, synced on request, with
//! their status, last sync and rate limit. Their findings join the Hub's
//! normalised findings.

use std::{collections::BTreeMap, path::Path, sync::Arc};

use api_types::{CreateSecurityConnection, SecurityConnection, SecurityProvider};
use axum::{
    extract::{Path as UrlPath, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, post},
    Json, Router,
};
use serde_json::Value;
use services::security_sources::{self as sources, Auth, Package};

use crate::{projects::ApiFailure, state::AppState};

/// How many packages one OSV batch asks about.
const BATCH: usize = 500;
/// How many vulnerability records one sync reads in full.
const MOST_RECORDS: usize = 300;
/// How many lock files one sync reads.
const MOST_LOCK_FILES: usize = 50;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/security/providers", get(list_providers))
        .route(
            "/security/connections",
            get(list_connections).post(add_connection),
        )
        .route("/security/connections/{id}", delete(remove_connection))
        .route("/security/connections/{id}/sync", post(sync))
}

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn bad_request(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text.into())
}

fn not_found() -> ApiFailure {
    ApiFailure::new(StatusCode::NOT_FOUND, "no such connection".to_string())
}

fn secret_name(id: &str) -> String {
    format!("security-connection:{id}")
}

async fn api_key(state: &AppState, id: &str) -> Option<String> {
    let store = state.settings.secrets.as_ref()?;
    store.get(&secret_name(id)).await.ok().flatten()
}

async fn connection_of(state: &AppState, row: db::security::ConnectionRow) -> SecurityConnection {
    let key_hint = api_key(state, &row.id)
        .await
        .map(|k| services::secrets::hint(&k));
    SecurityConnection {
        id: row.id,
        provider: row.provider,
        name: row.name,
        project_id: row.project_id,
        url: row.url,
        status: row.status,
        last_sync_at: row.last_sync_at,
        last_error: row.last_error,
        findings: row.findings,
        rate_limit: row.rate_limit,
        rate_remaining: row.rate_remaining,
        key_hint,
        created_at: row.created_at,
    }
}

async fn found(state: &AppState, id: &str) -> Result<db::security::ConnectionRow, ApiFailure> {
    db::security::connection(&state.db, id)
        .await
        .map_err(internal)?
        .ok_or_else(not_found)
}

/// `GET /api/security/providers`.
async fn list_providers() -> Json<Vec<SecurityProvider>> {
    Json(
        sources::PROVIDERS
            .iter()
            .map(|p| SecurityProvider {
                id: p.id.into(),
                name: p.name.into(),
                auth: match p.auth {
                    Auth::None => "none".into(),
                    Auth::ApiKey => "api_key".into(),
                },
                default_url: p.default_url.into(),
            })
            .collect(),
    )
}

/// `GET /api/security/connections`.
async fn list_connections(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<SecurityConnection>>, ApiFailure> {
    let rows = db::security::connections(&state.db)
        .await
        .map_err(internal)?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(connection_of(&state, row).await);
    }
    Ok(Json(out))
}

/// `POST /api/security/connections`: adds a connection for a repository.
/// A provider that signs requests needs an API key, kept in the secret
/// store; a custom address must be http or https.
async fn add_connection(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateSecurityConnection>,
) -> Result<(StatusCode, Json<SecurityConnection>), ApiFailure> {
    let provider = sources::provider(&body.provider)
        .ok_or_else(|| bad_request(format!("unknown provider {:?}", body.provider)))?;
    let project = services::projects::get_project(&state.db, &body.project_id).await?;
    let url = body
        .url
        .as_deref()
        .map(|u| u.trim().trim_end_matches('/'))
        .filter(|u| !u.is_empty())
        .map(str::to_owned);
    if let Some(url) = &url {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(bad_request(
                "the address must start with https:// or http://",
            ));
        }
    }
    let key = body
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty());
    if provider.auth == Auth::ApiKey && key.is_none() {
        return Err(bad_request(format!("{} needs an API key", provider.name)));
    }
    let name = body
        .name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or(provider.name);
    let now = services::projects::now_ms();
    let id = db::security::add_connection(
        &state.db,
        provider.id,
        name,
        &project.id,
        url.as_deref(),
        now,
    )
    .await
    .map_err(internal)?;
    if let Some(key) = key {
        let Some(store) = state.settings.secrets.as_ref() else {
            db::security::remove_connection(&state.db, &id)
                .await
                .map_err(internal)?;
            return Err(internal("there is no secret store to keep the key in"));
        };
        if let Err(e) = store.set(&secret_name(&id), key).await {
            db::security::remove_connection(&state.db, &id)
                .await
                .map_err(internal)?;
            return Err(internal(e));
        }
    }
    let row = found(&state, &id).await?;
    Ok((StatusCode::CREATED, Json(connection_of(&state, row).await)))
}

/// `DELETE /api/security/connections/{id}`: removes it and its key. The
/// findings it synced stay.
async fn remove_connection(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<StatusCode, ApiFailure> {
    if !db::security::remove_connection(&state.db, &id)
        .await
        .map_err(internal)?
    {
        return Err(not_found());
    }
    if let Some(store) = state.settings.secrets.as_ref() {
        let _ = store.remove(&secret_name(&id)).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/security/connections/{id}/sync`: starts a sync in the
/// background and answers the connection as `syncing`.
async fn sync(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<(StatusCode, Json<SecurityConnection>), ApiFailure> {
    found(&state, &id).await?;
    if !db::security::start_sync(&state.db, &id)
        .await
        .map_err(internal)?
    {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "this connection is already syncing".to_string(),
        ));
    }
    let background = state.clone();
    let sync_id = id.clone();
    tokio::spawn(async move {
        run_sync(&background, &sync_id).await;
    });
    let row = found(&state, &id).await?;
    Ok((StatusCode::ACCEPTED, Json(connection_of(&state, row).await)))
}

/// Requests left and allowed, from the usual rate limit headers.
fn rate_limit(headers: &HeaderMap) -> (Option<i64>, Option<i64>) {
    let number = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse().ok())
    };
    (
        number("x-ratelimit-limit").or_else(|| number("ratelimit-limit")),
        number("x-ratelimit-remaining").or_else(|| number("ratelimit-remaining")),
    )
}

/// The packages pinned by the lock files in the repository's working copy.
fn repository_packages(repo: &Path) -> Result<Vec<Package>, String> {
    let files = git::listed_files(repo)?;
    let mut out = Vec::new();
    let locks = files.iter().filter(|f| {
        let name = f.rsplit('/').next().unwrap_or(f);
        sources::LOCK_FILES.contains(&name)
            && !f
                .split('/')
                .any(|part| part == "node_modules" || part == "vendor")
    });
    for file in locks.take(MOST_LOCK_FILES) {
        if let Ok(text) = std::fs::read_to_string(repo.join(file)) {
            out.extend(sources::packages(file, &text));
        }
    }
    Ok(out)
}

/// What one sync found, and the last rate limit the provider reported.
#[derive(Default)]
struct Synced {
    findings: Vec<services::security::Finding>,
    rate: (Option<i64>, Option<i64>),
}

async fn osv_sync(base: &str, key: Option<&str>, packages: &[Package]) -> Result<Synced, String> {
    let client = reqwest::Client::new();
    let request = |req: reqwest::RequestBuilder| {
        let req = req.header("user-agent", "ingenious");
        match key {
            Some(key) => req.bearer_auth(key),
            None => req,
        }
    };
    let mut synced = Synced::default();
    let mut ids = Vec::with_capacity(packages.len());
    for chunk in packages.chunks(BATCH) {
        let res = request(client.post(format!("{base}/v1/querybatch")))
            .json(&sources::osv_query(chunk))
            .send()
            .await
            .map_err(|e| format!("cannot reach {base}: {e}"))?;
        synced.rate = merge_rate(synced.rate, rate_limit(res.headers()));
        if !res.status().is_success() {
            return Err(format!("{base} answered {}", res.status()));
        }
        let answer: Value = res
            .json()
            .await
            .map_err(|e| format!("unexpected answer from {base}: {e}"))?;
        let mut batch = sources::osv_batch_ids(&answer);
        batch.resize(chunk.len(), Vec::new());
        ids.extend(batch);
    }
    let wanted: std::collections::BTreeSet<&String> = ids.iter().flatten().collect();
    let mut records = BTreeMap::new();
    for id in wanted.into_iter().take(MOST_RECORDS) {
        let Ok(res) = request(client.get(format!("{base}/v1/vulns/{id}")))
            .send()
            .await
        else {
            continue;
        };
        synced.rate = merge_rate(synced.rate, rate_limit(res.headers()));
        if !res.status().is_success() {
            continue;
        }
        if let Ok(record) = res.json::<Value>().await {
            records.insert(id.clone(), record);
        }
    }
    synced.findings = sources::osv_findings(packages, &ids, &records);
    Ok(synced)
}

fn merge_rate(
    old: (Option<i64>, Option<i64>),
    new: (Option<i64>, Option<i64>),
) -> (Option<i64>, Option<i64>) {
    (new.0.or(old.0), new.1.or(old.1))
}

/// Syncs a connection that [`db::security::start_sync`] marked, keeps
/// what it found and records how it ended.
pub(crate) async fn run_sync(state: &AppState, id: &str) {
    let outcome = sync_once(state, id).await;
    let now = services::projects::now_ms();
    let result = match &outcome {
        Ok((count, rate)) => db::security::SyncResult {
            error: None,
            findings: *count,
            rate_limit: rate.0,
            rate_remaining: rate.1,
        },
        Err(e) => db::security::SyncResult {
            error: Some(e.as_str()),
            ..Default::default()
        },
    };
    if let Err(e) = db::security::finish_sync(&state.db, id, &result, now).await {
        tracing::warn!(connection = %id, "cannot record a connection's sync: {e}");
    }
}

async fn sync_once(
    state: &AppState,
    id: &str,
) -> Result<(i64, (Option<i64>, Option<i64>)), String> {
    let row = db::security::connection(&state.db, id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("the connection was removed")?;
    let provider = sources::provider(&row.provider)
        .ok_or_else(|| format!("unknown provider {:?}", row.provider))?;
    let project = services::projects::get_project(&state.db, &row.project_id)
        .await
        .map_err(|e| e.to_string())?;
    let repo = std::path::PathBuf::from(&project.path);
    let packages = tokio::task::spawn_blocking(move || repository_packages(&repo))
        .await
        .map_err(|e| e.to_string())??;
    let base = row
        .url
        .clone()
        .unwrap_or_else(|| provider.default_url.to_string());
    let key = api_key(state, id).await;
    let synced = match provider.id {
        id if id == sources::OSV.id => osv_sync(&base, key.as_deref(), &packages).await?,
        other => return Err(format!("{other} cannot sync yet")),
    };
    let now = services::projects::now_ms();
    for finding in &synced.findings {
        let new = db::security::NewFinding {
            kind: "finding",
            scan_id: None,
            repo: &project.path,
            scanner: &finding.scanner,
            fingerprint: &finding.fingerprint,
            severity: &finding.severity,
            title: &finding.title,
            detail: &finding.detail,
            package: finding.package.as_deref(),
            version: finding.version.as_deref(),
            advisory: finding.advisory.as_deref(),
            fix: finding.fix.as_deref(),
            path: finding.path.as_deref(),
            line: finding.line,
        };
        db::security::record_finding(&state.db, &new, now)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok((synced.findings.len() as i64, synced.rate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{body::Body, http::Request};
    use services::EventService;
    use tower::ServiceExt;

    /// A stand-in for OSV that knows one lodash vulnerability and sends
    /// rate limit headers.
    async fn fake_osv() -> String {
        let app = Router::new()
            .route(
                "/v1/querybatch",
                post(|Json(body): Json<Value>| async move {
                    let results: Vec<Value> = body["queries"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|q| {
                            if q["package"]["name"] == "lodash" {
                                serde_json::json!({"vulns": [{"id": "GHSA-35jh"}]})
                            } else {
                                serde_json::json!({})
                            }
                        })
                        .collect();
                    (
                        [
                            ("x-ratelimit-limit", "100"),
                            ("x-ratelimit-remaining", "98"),
                        ],
                        Json(serde_json::json!({ "results": results })),
                    )
                }),
            )
            .route(
                "/v1/vulns/{id}",
                get(|| async {
                    Json(serde_json::json!({
                        "id": "GHSA-35jh",
                        "summary": "Command injection in lodash",
                        "database_specific": {"severity": "HIGH"},
                        "affected": [{"package": {"name": "lodash"},
                            "ranges": [{"events": [{"introduced": "0"}, {"fixed": "4.17.21"}]}]}]
                    }))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    async fn call(
        app: &Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
            .unwrap();
        let res = app.clone().oneshot(request).await.unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn a_connection_is_added_synced_and_its_findings_normalised() {
        crate::test_support::chat_data_dir();
        let pool = db::connect(":memory:").await.unwrap();
        let repo = std::env::temp_dir().join(format!("ig-osv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        git::init(&repo).unwrap();
        std::fs::write(
            repo.join("package-lock.json"),
            r#"{"packages": {"node_modules/lodash": {"version": "4.17.20"}, "node_modules/ok": {"version": "1.0.0"}}}"#,
        )
        .unwrap();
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
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());

        let (status, providers) = call(&app, "GET", "/api/security/providers", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(providers[0]["id"], "osv");

        for bad in [
            serde_json::json!({"provider": "nope", "project_id": project.id}),
            serde_json::json!({"provider": "osv", "project_id": project.id, "url": "ftp://x"}),
        ] {
            let (status, _) = call(&app, "POST", "/api/security/connections", Some(bad)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }
        let (status, added) = call(
            &app,
            "POST",
            "/api/security/connections",
            Some(serde_json::json!({"provider": "osv", "project_id": project.id, "url": format!("{}/", fake_osv().await)})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{added}");
        let added: SecurityConnection = serde_json::from_value(added).unwrap();
        assert_eq!((added.name.as_str(), added.status.as_str()), ("OSV", "new"));

        // The sync runs here rather than in the background, to wait on it.
        assert!(db::security::start_sync(&pool, &added.id).await.unwrap());
        let (status, _) = call(
            &app,
            "POST",
            &format!("/api/security/connections/{}/sync", added.id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        run_sync(&state, &added.id).await;

        let (_, listed) = call(&app, "GET", "/api/security/connections", None).await;
        let listed: Vec<SecurityConnection> = serde_json::from_value(listed).unwrap();
        let seen = &listed[0];
        assert_eq!(seen.status, "ok", "{:?}", seen.last_error);
        assert_eq!(seen.findings, 1);
        assert!(seen.last_sync_at.is_some());
        assert_eq!(
            (seen.rate_limit, seen.rate_remaining),
            (Some(100), Some(98))
        );

        let filter = db::security::FindingFilter::default();
        let findings = db::security::findings(&pool, &filter, 10).await.unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].scanner, "osv-npm");
        assert_eq!(findings[0].severity, "high");
        assert_eq!(findings[0].fix.as_deref(), Some("4.17.21"));
        assert_eq!(findings[0].repo, project.path);

        let (status, _) = call(
            &app,
            "DELETE",
            &format!("/api/security/connections/{}", added.id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = call(
            &app,
            "POST",
            &format!("/api/security/connections/{}/sync", added.id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        std::fs::remove_dir_all(repo).ok();
    }
}
