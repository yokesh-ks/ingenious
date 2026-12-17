//! Reviewer (PRD 2.0 §12). R1 (#536): its configuration, kept in the
//! settings table, and the repositories the GitHub connection can reach.
//! R4 (#539): the review jobs. R5 (#540): a job's detail, and running it
//! again.

use std::sync::Arc;

use api_types::{
    ReviewDefaults, ReviewFinding, ReviewJob, ReviewJobDetail, ReviewJobState, ReviewProvider,
    ReviewRepo, ReviewRepos, ReviewTrigger, ReviewVerdict, ReviewerConfig,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use db::review_jobs::{self, ReviewJobRow};
use serde::Deserialize;
use services::reviewer;

use crate::{github, projects::ApiFailure, state::AppState};

/// Pages of 100 repositories read at most.
const MAX_PAGES: u32 = 10;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/reviewer/config", get(config).put(save))
        .route("/api/reviewer/repos", get(repos))
        .route("/api/reviewer/effective", get(effective))
        .route("/api/reviewer/jobs", get(jobs))
        .route("/api/reviewer/jobs/{id}", get(job_detail))
        .route("/api/reviewer/jobs/{id}/retry", post(retry))
        .merge(crate::reviewer_memory::router())
        .merge(crate::reviewer_metrics::router())
}

/// Jobs listed at most.
const MAX_JOBS: i64 = 500;

/// A stored job as the API shows it.
pub fn job_from_row(row: ReviewJobRow) -> ReviewJob {
    ReviewJob {
        trigger: match row.trigger.as_str() {
            "pushed" => ReviewTrigger::Pushed,
            "retry" => ReviewTrigger::Retry,
            "rerun" => ReviewTrigger::Rerun,
            _ => ReviewTrigger::Opened,
        },
        state: ReviewJobState::parse(&row.state).unwrap_or(ReviewJobState::Failed),
        verdict: match row.verdict.as_deref() {
            Some("changes_requested") => Some(ReviewVerdict::ChangesRequested),
            Some("commented") => Some(ReviewVerdict::Commented),
            _ => None,
        },
        id: row.id,
        repo: row.repo,
        number: row.number,
        title: row.title,
        author: row.author,
        url: row.url,
        head_sha: row.head_sha,
        findings: row.findings,
        summary: row.summary,
        review_url: row.review_url,
        error: row.error,
        provider: row.provider,
        model: row.model,
        created_at: row.created_at,
        started_at: row.started_at,
        finished_at: row.finished_at,
        forge: match row.forge.as_str() {
            "gitlab" => ReviewProvider::Gitlab,
            _ => ReviewProvider::Github,
        },
    }
}

/// A stored job with everything its detail shows. The log is masked again
/// as it is read, so a secret added since the job ran is hidden too.
pub fn detail_from_row(row: ReviewJobRow, masker: &services::mask::Masker) -> ReviewJobDetail {
    let findings: Vec<ReviewFinding> = row
        .findings_json
        .as_deref()
        .and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or_default();
    let duration_ms = match (row.started_at, row.finished_at) {
        (Some(start), Some(end)) if end >= start => Some(end - start),
        _ => None,
    };
    let log = masker.text(row.log.as_deref().unwrap_or("")).into_owned();
    let error = row.error.as_deref().map(|e| masker.text(e).into_owned());
    let input_tokens = row.input_tokens;
    let output_tokens = row.output_tokens;
    let cost_usd = row.cost_micros.map(|m| m as f64 / 1_000_000.0);
    let retry_of = row.retry_of.clone();
    let mut job = job_from_row(row);
    job.error = error;
    ReviewJobDetail {
        job,
        findings,
        duration_ms,
        input_tokens,
        output_tokens,
        cost_usd,
        log,
        retry_of,
    }
}

/// `GET /api/reviewer/jobs/{id}`: one job's detail (#540).
async fn job_detail(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<ReviewJobDetail>, ApiFailure> {
    let row = review_jobs::get(&state.db, &id)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
        .ok_or_else(|| ApiFailure::new(StatusCode::NOT_FOUND, "no such review job"))?;
    let masker = state.events.masker().read().unwrap();
    Ok(Json(detail_from_row(row, &masker)))
}

/// `POST /api/reviewer/jobs/{id}/retry`: queues a new job for the same
/// commit, a retry after a failure or a re-run after a review, and starts
/// it (#540).
async fn retry(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<ReviewJob>), ApiFailure> {
    let now = services::projects::now_ms();
    let Some(row) = review_jobs::again(&state.db, &id, now)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
    else {
        let known = review_jobs::get(&state.db, &id)
            .await
            .map_err(|e| ApiFailure::internal(e.to_string()))?;
        return Err(match known {
            Some(_) => ApiFailure::new(StatusCode::CONFLICT, "this job is still queued or running"),
            None => ApiFailure::new(StatusCode::NOT_FOUND, "no such review job"),
        });
    };
    let runner = state.clone();
    tokio::spawn(async move {
        if let Err(err) = crate::review_watch::run_queued(&runner).await {
            tracing::warn!(%err, "a retried review job did not run");
        }
    });
    Ok((StatusCode::CREATED, Json(job_from_row(row))))
}

#[derive(Deserialize)]
struct JobsQuery {
    repo: Option<String>,
    state: Option<String>,
    limit: Option<i64>,
}

/// `GET /api/reviewer/jobs?repo=owner/name&state=failed&limit=100`: the
/// newest jobs first (#539).
async fn jobs(
    State(state): State<Arc<AppState>>,
    Query(query): Query<JobsQuery>,
) -> Result<Json<Vec<ReviewJob>>, ApiFailure> {
    let repo = query
        .repo
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty());
    let wanted = query
        .state
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if wanted.is_some_and(|s| ReviewJobState::parse(s).is_none()) {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "state must be queued, running, done or failed",
        ));
    }
    let filter = review_jobs::Filter {
        repo,
        state: wanted,
    };
    let limit = query.limit.unwrap_or(200).clamp(1, MAX_JOBS);
    let rows = review_jobs::list_where(&state.db, filter, limit)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(rows.into_iter().map(job_from_row).collect()))
}

/// The saved configuration, or the defaults.
pub async fn load(state: &AppState) -> ReviewerConfig {
    match db::get_setting(&state.db, reviewer::SETTING).await {
        Ok(Some(json)) => serde_json::from_str(&json).unwrap_or_else(|err| {
            tracing::warn!(%err, "ignoring an unreadable Reviewer configuration");
            ReviewerConfig::default()
        }),
        _ => ReviewerConfig::default(),
    }
}

async fn config(State(state): State<Arc<AppState>>) -> Json<ReviewerConfig> {
    Json(load(&state).await)
}

async fn save(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ReviewerConfig>,
) -> Result<Json<ReviewerConfig>, ApiFailure> {
    let config =
        reviewer::validate(&body).map_err(|why| ApiFailure::new(StatusCode::BAD_REQUEST, why))?;
    let json = serde_json::to_string(&config).map_err(|e| ApiFailure::internal(e.to_string()))?;
    db::set_setting(&state.db, reviewer::SETTING, &json)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(config))
}

#[derive(Deserialize)]
struct EffectiveQuery {
    repo: String,
}

/// `GET /api/reviewer/effective?repo=owner/name`: what a review of that
/// repository uses, its override applied to the defaults (#537).
async fn effective(
    State(state): State<Arc<AppState>>,
    Query(query): Query<EffectiveQuery>,
) -> Result<Json<ReviewDefaults>, ApiFailure> {
    let config = load(&state).await;
    if !reviewer::is_name_for(config.provider, query.repo.trim()) {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("repo must be {}", reviewer::shape(config.provider)),
        ));
    }
    Ok(Json(reviewer::effective(&config, query.repo.trim())))
}

#[derive(Deserialize)]
struct Repo {
    full_name: String,
    #[serde(default)]
    private: bool,
}

/// Every repository the token can reach, by name.
pub(crate) async fn reachable(api: &str, token: &str) -> Result<Vec<ReviewRepo>, String> {
    let client = reqwest::Client::new();
    let mut found = Vec::new();
    for page in 1..=MAX_PAGES {
        let res = client
            .get(format!(
                "{api}/user/repos?per_page=100&sort=full_name&page={page}"
            ))
            .bearer_auth(token)
            .header("user-agent", "ingenious")
            .header("accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| format!("cannot reach GitHub: {}", e.without_url()))?;
        if !res.status().is_success() {
            return Err(format!("GitHub answered {}", res.status()));
        }
        let repos: Vec<Repo> = res
            .json()
            .await
            .map_err(|e| format!("unexpected GitHub reply: {}", e.without_url()))?;
        let last = repos.len() < 100;
        found.extend(repos.into_iter().map(|r| ReviewRepo {
            full_name: r.full_name,
            private: r.private,
        }));
        if last {
            break;
        }
    }
    found.sort_by_key(|r| r.full_name.to_lowercase());
    Ok(found)
}

#[derive(Deserialize)]
struct ReposQuery {
    provider: Option<ReviewProvider>,
}

/// `GET /api/reviewer/repos?provider=gitlab`: the repositories, or GitLab
/// projects, of that provider, or of the one Reviewer uses.
async fn repos(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ReposQuery>,
) -> Json<ReviewRepos> {
    let provider = match query.provider {
        Some(provider) => provider,
        None => load(&state).await.provider,
    };
    let found = if provider == ReviewProvider::Gitlab {
        let Some(token) = crate::gitlab::token(&state).await else {
            return Json(ReviewRepos::default());
        };
        let api = crate::gitlab::api(&crate::gitlab::base(&state).await);
        crate::gitlab::projects(&api, &token).await
    } else {
        let Some(token) = github::token(&state).await else {
            return Json(ReviewRepos::default());
        };
        let api = state
            .settings
            .github_api
            .as_deref()
            .unwrap_or(github::DEFAULT_API);
        reachable(api, &token).await
    };
    Json(match found {
        Ok(repos) => ReviewRepos {
            connected: true,
            repos,
            error: None,
        },
        Err(why) => ReviewRepos {
            connected: true,
            repos: Vec::new(),
            error: Some(why),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use api_types::{ReviewScope, ReviewStyle};
    use axum::http::HeaderMap;
    use serde_json::{json, Value};
    use services::{secrets::SecretStore, EventService};
    use std::collections::HashMap;

    /// A stand-in GitHub that lists 150 repositories over two pages for
    /// one token.
    async fn fake_github() -> String {
        let app = Router::new().route(
            "/user/repos",
            get(
                |headers: HeaderMap, Query(query): Query<HashMap<String, String>>| async move {
                    if headers["authorization"] != "Bearer ghp_good" {
                        return (StatusCode::UNAUTHORIZED, Json(json!({})));
                    }
                    let page: usize = query["page"].parse().unwrap();
                    let names: Vec<Value> = (0..150)
                        .rev()
                        .map(|n| json!({ "full_name": format!("acme/repo-{n:03}"), "private": n % 2 == 0 }))
                        .skip((page - 1) * 100)
                        .take(100)
                        .collect();
                    (StatusCode::OK, Json(Value::Array(names)))
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        url
    }

    async fn start(token: Option<&str>, github_api: String) -> String {
        start_with(token, github_api).await.0
    }

    async fn start_with(token: Option<&str>, github_api: String) -> (String, Arc<AppState>) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        crate::test_support::chat_data_dir();
        let dir = std::env::temp_dir().join(format!(
            "ig-reviewer-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(":memory:").await.unwrap();
        let secrets = SecretStore::open(pool.clone(), &dir.join("secret.key")).unwrap();
        if let Some(token) = token {
            secrets.set("github-token", token).await.unwrap();
        }
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool,
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: crate::settings::Settings {
                secrets: Some(secrets),
                github_api: Some(github_api),
                ..Default::default()
            },
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = router().with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api/reviewer"), state)
    }

    #[tokio::test]
    async fn a_job_s_detail_shows_its_log_masked_and_it_can_run_again() {
        let (base, state) = start_with(None, "http://127.0.0.1:9".into()).await;
        let client = reqwest::Client::new();
        let job = review_jobs::NewJob {
            repo: "acme/web",
            number: 7,
            title: "Fix the login",
            author: "dev",
            url: "https://github.com/acme/web/pull/7",
            head_sha: "a1",
        };
        let row = review_jobs::add(&state.db, job, 1).await.unwrap().unwrap();
        assert!(
            review_jobs::start(&state.db, &row.id, Some("default"), Some("default"), 1_000)
                .await
                .unwrap()
        );
        let findings = json!([{
            "severity": "high", "path": "src/a.rs", "line": 3, "title": "Divides by zero",
            "body": "b is zero", "inline": true, "excerpt": ["+let c = a / 0;"]
        }])
        .to_string();
        state
            .events
            .masker()
            .write()
            .unwrap()
            .add("sk-later-secret");
        let record = review_jobs::Record {
            input_tokens: Some(1200),
            output_tokens: Some(300),
            cost_micros: Some(4_500),
            log: "Asked the model with sk-later-secret\nPosted the review",
        };
        review_jobs::record(&state.db, &row.id, record)
            .await
            .unwrap();
        let posted = review_jobs::Posted {
            verdict: "changes_requested",
            findings: 1,
            summary: "One bug",
            review_url: Some("https://github.com/acme/web/pull/7#pullrequestreview-1"),
            findings_json: &findings,
        };
        review_jobs::finish(&state.db, &row.id, posted, 3_500)
            .await
            .unwrap();

        let detail: ReviewJobDetail = client
            .get(format!("{base}/jobs/{}", row.id))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(detail.duration_ms, Some(2_500));
        assert_eq!(detail.input_tokens, Some(1200));
        assert_eq!(detail.cost_usd, Some(0.0045));
        assert_eq!(detail.findings.len(), 1);
        assert_eq!(detail.findings[0].excerpt, vec!["+let c = a / 0;"]);
        assert!(detail.log.contains("Posted the review"));
        assert!(!detail.log.contains("sk-later-secret"), "{}", detail.log);
        assert_eq!(detail.job.summary.as_deref(), Some("One bug"));

        let missing = client
            .get(format!("{base}/jobs/nope"))
            .send()
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);

        let again = client
            .post(format!("{base}/jobs/{}/retry", row.id))
            .send()
            .await
            .unwrap();
        assert_eq!(again.status(), StatusCode::CREATED);
        let rerun: ReviewJob = again.json().await.unwrap();
        assert_eq!(rerun.trigger, ReviewTrigger::Rerun);
        assert_eq!(rerun.head_sha, "a1");
        let stored = review_jobs::get(&state.db, &rerun.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.retry_of.as_deref(), Some(row.id.as_str()));

        let twice = client
            .post(format!("{base}/jobs/{}/retry", rerun.id))
            .send()
            .await
            .unwrap();
        // The new job is queued or already running, or failed quickly
        // without a GitHub connection: never a 404.
        assert_ne!(twice.status(), StatusCode::NOT_FOUND);
        let unknown = client
            .post(format!("{base}/jobs/nope/retry"))
            .send()
            .await
            .unwrap();
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn the_jobs_list_filters_by_repository_and_state() {
        let (base, state) = start_with(None, "http://127.0.0.1:9".into()).await;
        let client = reqwest::Client::new();
        for (repo, sha) in [("acme/web", "a1"), ("acme/web", "a2"), ("acme/api", "b1")] {
            let job = review_jobs::NewJob {
                repo,
                number: 7,
                title: "Fix the login",
                author: "dev",
                url: "https://github.com/acme/web/pull/7",
                head_sha: sha,
            };
            review_jobs::add(&state.db, job, 1).await.unwrap();
        }
        let first = review_jobs::list(&state.db, 10)
            .await
            .unwrap()
            .pop()
            .unwrap();
        review_jobs::fail(&state.db, &first.id, "no model", 2)
            .await
            .unwrap();

        let all: Vec<ReviewJob> = client
            .get(format!("{base}/jobs"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].repo, "acme/api");
        assert_eq!(all[1].trigger, ReviewTrigger::Pushed);
        let failed: Vec<ReviewJob> = client
            .get(format!("{base}/jobs?repo=acme/web&state=failed"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].state, ReviewJobState::Failed);
        assert_eq!(failed[0].trigger, ReviewTrigger::Opened);
        assert_eq!(failed[0].error.as_deref(), Some("no model"));
        let bad = client
            .get(format!("{base}/jobs?state=lost"))
            .send()
            .await
            .unwrap();
        assert_eq!(bad.status(), 400);
    }

    #[tokio::test]
    async fn the_configuration_saves_and_loads_every_field() {
        let base = start(None, "http://127.0.0.1:9".into()).await;
        let client = reqwest::Client::new();
        let first: ReviewerConfig = client
            .get(format!("{base}/config"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(first, ReviewerConfig::default());
        assert!(first.defaults.skip_bot_prs && first.defaults.use_review_md);

        let body = json!({
            "provider": "github",
            "enabled": true,
            "scope": "selected",
            "repos": ["acme/web", " acme/web "],
            "defaults": {
                "model": {"provider": "anthropic", "model": "claude", "effort": "low"},
                "gate": "critical",
                "style": "roast",
                "use_review_md": false,
                "guideline_repos": ["acme/handbook"],
                "skip_bot_prs": false,
                "resolve_fixed_threads": false,
                "focus_areas": ["security"],
                "skipped_branches": ["release/*"]
            }
        });
        let saved = client
            .put(format!("{base}/config"))
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(saved.status(), 200);
        let saved: ReviewerConfig = saved.json().await.unwrap();
        assert_eq!(saved.repos, vec!["acme/web".to_string()]);
        let loaded: ReviewerConfig = client
            .get(format!("{base}/config"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(loaded, saved);
        assert_eq!(loaded.scope, ReviewScope::Selected);
        assert_eq!(loaded.defaults.style, ReviewStyle::Roast);
        assert!(!loaded.defaults.resolve_fixed_threads);
        assert_eq!(loaded.defaults.model.unwrap().model, "claude");
    }

    #[tokio::test]
    async fn a_review_uses_the_repository_s_override_over_the_defaults() {
        let base = start(None, "http://127.0.0.1:9".into()).await;
        let client = reqwest::Client::new();
        let body = json!({
            "defaults": {"style": "lenient", "focus_areas": ["docs"]},
            "overrides": [{"repo": "acme/web", "style": "strict"}]
        });
        let res = client
            .put(format!("{base}/config"))
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        let web: ReviewDefaults = client
            .get(format!("{base}/effective?repo=acme/web"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(web.style, ReviewStyle::Strict);
        assert_eq!(web.focus_areas, vec!["docs".to_string()]);
        let api: ReviewDefaults = client
            .get(format!("{base}/effective?repo=acme/api"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(api.style, ReviewStyle::Lenient);
        let bad = client
            .get(format!("{base}/effective?repo=nope"))
            .send()
            .await
            .unwrap();
        assert_eq!(bad.status(), 400);
    }

    #[tokio::test]
    async fn a_configuration_that_fails_its_checks_is_not_saved() {
        let base = start(None, "http://127.0.0.1:9".into()).await;
        let client = reqwest::Client::new();
        let bad = json!({"enabled": true, "scope": "selected", "repos": []});
        let res = client
            .put(format!("{base}/config"))
            .json(&bad)
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 400);
        assert!(res.text().await.unwrap().contains("at least one"));
        let loaded: ReviewerConfig = client
            .get(format!("{base}/config"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(!loaded.enabled);
    }

    #[tokio::test]
    async fn the_repositories_come_from_the_github_connection() {
        let api = fake_github().await;
        let client = reqwest::Client::new();

        let none = start(None, api.clone()).await;
        let found: ReviewRepos = client
            .get(format!("{none}/repos"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(found, ReviewRepos::default());

        let good = start(Some("ghp_good"), api.clone()).await;
        let found: ReviewRepos = client
            .get(format!("{good}/repos"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(found.connected && found.error.is_none());
        assert_eq!(found.repos.len(), 150, "both pages are read");
        assert_eq!(found.repos[0].full_name, "acme/repo-000");
        assert!(found.repos[0].private);

        let bad = start(Some("ghp_bad"), api).await;
        let found: ReviewRepos = client
            .get(format!("{bad}/repos"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(found.connected && found.repos.is_empty());
        assert!(found.error.unwrap().contains("401"));
    }
}
