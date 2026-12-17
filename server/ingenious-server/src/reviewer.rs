//! Reviewer (PRD 2.0 §12). R1 (#536): its configuration, kept in the
//! settings table, and the repositories the GitHub connection can reach.

use std::sync::Arc;

use api_types::{ReviewDefaults, ReviewRepo, ReviewRepos, ReviewerConfig};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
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
    if !reviewer::is_repo_name(query.repo.trim()) {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "repo must be an owner/name repository",
        ));
    }
    let config = load(&state).await;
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

async fn repos(State(state): State<Arc<AppState>>) -> Json<ReviewRepos> {
    let Some(token) = github::token(&state).await else {
        return Json(ReviewRepos::default());
    };
    let api = state
        .settings
        .github_api
        .as_deref()
        .unwrap_or(github::DEFAULT_API);
    Json(match reachable(api, &token).await {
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
        let app = router().with_state(state);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}/api/reviewer")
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
