//! The GitHub connection (PRD §6.2 Settings, Git actions): a personal
//! access token, checked against the GitHub API, stored encrypted (ADR
//! 0008) and used by git push for github.com remotes.

use std::sync::Arc;

use api_types::{
    ConnectGitHubRequest, GitHubConnection, PullRequestResult, PullRequestState, SessionPullRequest,
};
use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::{projects::ApiFailure, state::AppState};

pub const DEFAULT_API: &str = "https://api.github.com";
const TOKEN: &str = "github-token";
const LOGIN: &str = "github-login";

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route(
        "/settings/github",
        get(connection).put(connect).delete(disconnect),
    )
}

/// The stored token, when GitHub is connected.
pub async fn token(state: &AppState) -> Option<String> {
    let store = state.settings.secrets.as_ref()?;
    store.get(TOKEN).await.unwrap_or_else(|err| {
        tracing::warn!(%err, "ignoring the stored GitHub token");
        None
    })
}

async fn current(state: &AppState) -> GitHubConnection {
    if token(state).await.is_none() {
        return GitHubConnection::default();
    }
    GitHubConnection {
        connected: true,
        login: db::get_setting(&state.db, LOGIN).await.ok().flatten(),
    }
}

async fn connection(State(state): State<Arc<AppState>>) -> Json<GitHubConnection> {
    Json(current(&state).await)
}

#[derive(Deserialize)]
struct User {
    login: String,
}

/// The login of the account `token` belongs to.
async fn login_for(api: &str, token: &str) -> Result<String, ApiFailure> {
    let res = reqwest::Client::new()
        .get(format!("{api}/user"))
        .bearer_auth(token)
        .header("user-agent", "ingenious")
        .header("accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| {
            ApiFailure::new(StatusCode::BAD_GATEWAY, format!("cannot reach GitHub: {e}"))
                .code("github_unreachable")
        })?;
    match res.status() {
        status if status.is_success() => res.json::<User>().await.map(|u| u.login).map_err(|e| {
            ApiFailure::new(
                StatusCode::BAD_GATEWAY,
                format!("unexpected GitHub reply: {e}"),
            )
        }),
        StatusCode::UNAUTHORIZED => Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "GitHub did not accept this token",
        )),
        status => Err(ApiFailure::new(
            StatusCode::BAD_GATEWAY,
            format!("GitHub answered {status}"),
        )),
    }
}

#[derive(Deserialize)]
struct PullRequest {
    html_url: String,
    number: i64,
}

#[derive(Deserialize)]
struct GitHubError {
    message: String,
}

/// Opens a pull request from `head` into `base` on `owner/repo`, with the
/// stored token. `owner`/`repo`/`head`/`base` travel in the request body,
/// never interpolated into a URL path, so none needs escaping here.
pub async fn open_pull_request(
    state: &AppState,
    owner: &str,
    repo: &str,
    title: &str,
    body: &str,
    head: &str,
    base: &str,
) -> Result<PullRequestResult, ApiFailure> {
    let token = token(state).await.ok_or_else(|| {
        ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "connect a GitHub account in Settings first",
        )
    })?;
    let api = state.settings.github_api.as_deref().unwrap_or(DEFAULT_API);
    let res = reqwest::Client::new()
        .post(format!("{api}/repos/{owner}/{repo}/pulls"))
        .bearer_auth(&token)
        .header("user-agent", "ingenious")
        .header("accept", "application/vnd.github+json")
        .json(&json!({ "title": title, "body": body, "head": head, "base": base }))
        .send()
        .await
        .map_err(|e| {
            ApiFailure::new(StatusCode::BAD_GATEWAY, format!("cannot reach GitHub: {e}"))
                .code("github_unreachable")
        })?;
    let status = res.status();
    if status.is_success() {
        let pr = res.json::<PullRequest>().await.map_err(|e| {
            ApiFailure::new(
                StatusCode::BAD_GATEWAY,
                format!("unexpected GitHub reply: {e}"),
            )
        })?;
        return Ok(PullRequestResult {
            url: pr.html_url,
            number: pr.number,
        });
    }
    let message = res
        .json::<GitHubError>()
        .await
        .map(|e| e.message)
        .unwrap_or_else(|_| status.to_string());
    Err(ApiFailure::new(
        StatusCode::BAD_GATEWAY,
        format!("GitHub would not open the pull request: {message}"),
    ))
}

#[derive(Deserialize)]
struct PullRequestDetails {
    number: i64,
    html_url: String,
    title: String,
    /// `open` or `closed`.
    state: String,
    #[serde(default)]
    merged: bool,
    #[serde(default)]
    merged_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    head: Option<PullRequestHead>,
}

#[derive(Deserialize)]
struct PullRequestHead {
    sha: String,
}

#[derive(Deserialize)]
struct CheckRuns {
    #[serde(default)]
    check_runs: Vec<CheckRun>,
}

#[derive(Deserialize)]
struct CheckRun {
    /// `queued`, `in_progress` or `completed`.
    status: String,
    conclusion: Option<String>,
}

/// Where the checks of `runs` stand together: failing when any failed,
/// pending while any runs, passing when all passed; `None` with no checks.
fn checks_state(runs: &[CheckRun]) -> Option<api_types::ChecksState> {
    use api_types::ChecksState;
    if runs.is_empty() {
        return None;
    }
    let failed = |run: &CheckRun| {
        matches!(
            run.conclusion.as_deref(),
            Some("failure" | "cancelled" | "timed_out" | "action_required" | "startup_failure")
        )
    };
    Some(if runs.iter().any(failed) {
        ChecksState::Failing
    } else if runs.iter().any(|run| run.status != "completed") {
        ChecksState::Pending
    } else {
        ChecksState::Passing
    })
}

/// Where pull request `number` on `owner/repo` stands now, with its
/// checks. A failure to read the checks leaves them out rather than
/// failing the whole answer.
pub async fn pull_request_with_checks(
    state: &AppState,
    owner: &str,
    repo: &str,
    number: i64,
) -> Result<api_types::WorkItemPullRequest, ApiFailure> {
    let (pull_request, head) = pull_request_details(state, owner, repo, number).await?;
    let checks = match head {
        Some(sha) => check_runs(state, owner, repo, &sha).await,
        None => None,
    };
    Ok(api_types::WorkItemPullRequest {
        pull_request,
        checks,
    })
}

async fn check_runs(
    state: &AppState,
    owner: &str,
    repo: &str,
    sha: &str,
) -> Option<api_types::ChecksState> {
    let api = state.settings.github_api.as_deref().unwrap_or(DEFAULT_API);
    let mut req = reqwest::Client::new()
        .get(format!(
            "{api}/repos/{owner}/{repo}/commits/{sha}/check-runs"
        ))
        .header("user-agent", "ingenious")
        .header("accept", "application/vnd.github+json");
    if let Some(token) = token(state).await {
        req = req.bearer_auth(token);
    }
    let res = match req.send().await {
        Ok(res) if res.status().is_success() => res,
        Ok(res) => {
            tracing::debug!(status = %res.status(), "GitHub would not show the checks");
            return None;
        }
        Err(err) => {
            tracing::debug!(%err, "cannot reach GitHub for the checks");
            return None;
        }
    };
    let runs = res.json::<CheckRuns>().await.ok()?;
    checks_state(&runs.check_runs)
}

/// Where pull request `number` on `owner/repo` stands now, read with the
/// stored token when there is one (a public repository needs none).
pub async fn pull_request_status(
    state: &AppState,
    owner: &str,
    repo: &str,
    number: i64,
) -> Result<SessionPullRequest, ApiFailure> {
    Ok(pull_request_details(state, owner, repo, number).await?.0)
}

/// The pull request and the commit at its head.
async fn pull_request_details(
    state: &AppState,
    owner: &str,
    repo: &str,
    number: i64,
) -> Result<(SessionPullRequest, Option<String>), ApiFailure> {
    let api = state.settings.github_api.as_deref().unwrap_or(DEFAULT_API);
    let mut req = reqwest::Client::new()
        .get(format!("{api}/repos/{owner}/{repo}/pulls/{number}"))
        .header("user-agent", "ingenious")
        .header("accept", "application/vnd.github+json");
    if let Some(token) = token(state).await {
        req = req.bearer_auth(token);
    }
    let res = req.send().await.map_err(|e| {
        ApiFailure::new(StatusCode::BAD_GATEWAY, format!("cannot reach GitHub: {e}"))
            .code("github_unreachable")
    })?;
    let status = res.status();
    if !status.is_success() {
        let message = res
            .json::<GitHubError>()
            .await
            .map(|e| e.message)
            .unwrap_or_else(|_| status.to_string());
        return Err(ApiFailure::new(
            StatusCode::BAD_GATEWAY,
            format!("GitHub would not show the pull request: {message}"),
        ));
    }
    let pr = res.json::<PullRequestDetails>().await.map_err(|e| {
        ApiFailure::new(
            StatusCode::BAD_GATEWAY,
            format!("unexpected GitHub reply: {e}"),
        )
    })?;
    let state = if pr.merged || pr.merged_at.is_some() {
        PullRequestState::Merged
    } else if pr.state == "closed" {
        PullRequestState::Closed
    } else if pr.draft {
        PullRequestState::Draft
    } else {
        PullRequestState::Open
    };
    Ok((
        SessionPullRequest {
            number: pr.number,
            url: pr.html_url,
            title: pr.title,
            state,
        },
        pr.head.map(|head| head.sha),
    ))
}

/// The owner, repository and number of a GitHub pull request link such as
/// `https://github.com/acme/widgets/pull/12`.
pub fn parse_pull_request_link(link: &str) -> Option<(String, String, i64)> {
    let rest = link
        .trim()
        .strip_prefix("https://github.com/")
        .or_else(|| link.trim().strip_prefix("http://github.com/"))?;
    let mut parts = rest.split(['/', '?', '#']);
    let owner = parts.next().filter(|p| !p.is_empty())?;
    let repo = parts.next().filter(|p| !p.is_empty())?;
    if parts.next() != Some("pull") {
        return None;
    }
    let number = parts.next()?.parse().ok().filter(|n: &i64| *n > 0)?;
    Some((owner.to_string(), repo.to_string(), number))
}

/// Checks a personal access token with GitHub and stores it.
async fn connect(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ConnectGitHubRequest>,
) -> Result<Json<GitHubConnection>, ApiFailure> {
    let token = body.token.trim();
    if token.is_empty() {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "enter a GitHub token",
        ));
    }
    let store = state
        .settings
        .secrets
        .as_ref()
        .ok_or_else(|| ApiFailure::internal("secret storage is not available"))?;
    let api = state.settings.github_api.as_deref().unwrap_or(DEFAULT_API);
    let login = login_for(api, token).await?;
    store
        .set(TOKEN, token)
        .await
        .map_err(ApiFailure::internal)?;
    db::set_setting(&state.db, LOGIN, &login)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(GitHubConnection {
        connected: true,
        login: Some(login),
    }))
}

async fn disconnect(
    State(state): State<Arc<AppState>>,
) -> Result<Json<GitHubConnection>, ApiFailure> {
    if let Some(store) = &state.settings.secrets {
        store.remove(TOKEN).await.map_err(ApiFailure::internal)?;
    }
    Ok(Json(GitHubConnection::default()))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use agent::Agent;
    use axum::{http::HeaderMap, response::IntoResponse};
    use serde_json::{json, Value};
    use services::{secrets::SecretStore, EventService};

    use super::*;

    #[test]
    fn a_pull_request_link_names_its_repository_and_number() {
        assert_eq!(
            parse_pull_request_link("https://github.com/acme/widgets/pull/12/files"),
            Some(("acme".into(), "widgets".into(), 12))
        );
        assert_eq!(
            parse_pull_request_link("https://github.com/acme/widgets/issues/3"),
            None
        );
        assert_eq!(parse_pull_request_link("#12"), None);
        assert_eq!(
            parse_pull_request_link("https://gitlab.com/a/b/pull/1"),
            None
        );
    }

    #[test]
    fn checks_fail_on_any_failure_and_pass_only_when_all_pass() {
        use api_types::ChecksState;
        let run = |status: &str, conclusion: Option<&str>| CheckRun {
            status: status.into(),
            conclusion: conclusion.map(Into::into),
        };
        assert_eq!(checks_state(&[]), None);
        assert_eq!(
            checks_state(&[
                run("completed", Some("success")),
                run("completed", Some("skipped"))
            ]),
            Some(ChecksState::Passing)
        );
        assert_eq!(
            checks_state(&[run("completed", Some("success")), run("in_progress", None)]),
            Some(ChecksState::Pending)
        );
        assert_eq!(
            checks_state(&[run("in_progress", None), run("completed", Some("failure"))]),
            Some(ChecksState::Failing)
        );
    }
    use crate::settings::Settings;

    struct NoModel;
    impl agent::model::ModelClient for NoModel {
        fn stream(
            &self,
            _: agent::model::ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<agent::model::ModelEvent, agent::model::ModelError>>
        {
            tokio::sync::mpsc::channel(1).1
        }
    }

    /// A stand-in for the GitHub API that accepts one token, and opens a
    /// pull request for one `owner/repo`.
    async fn fake_github(seen: Arc<Mutex<Vec<String>>>) -> String {
        let app = Router::new()
            .route(
                "/user",
                get(move |headers: HeaderMap| {
                    let seen = seen.clone();
                    async move {
                        let auth = headers["authorization"].to_str().unwrap().to_string();
                        seen.lock().unwrap().push(auth.clone());
                        if auth == "Bearer ghp_good" {
                            (StatusCode::OK, Json(json!({ "login": "octo" })))
                        } else {
                            (
                                StatusCode::UNAUTHORIZED,
                                Json(json!({ "message": "Bad credentials" })),
                            )
                        }
                    }
                }),
            )
            .route(
                "/repos/acme/widgets/pulls",
                axum::routing::post(|Json(body): Json<Value>| async move {
                    if body["head"] == "feat/x" {
                        (
                            StatusCode::CREATED,
                            Json(json!({
                                "html_url": "https://github.com/acme/widgets/pull/9",
                                "number": 9
                            })),
                        )
                    } else {
                        (
                            StatusCode::UNPROCESSABLE_ENTITY,
                            Json(json!({ "message": "No commits between main and feat/none" })),
                        )
                    }
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    async fn start(github_api: String) -> (String, Arc<AppState>) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ig-github-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(dir.join("forge.db").to_str().unwrap())
            .await
            .unwrap();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool.clone(),
            agent: Agent::new(Arc::new(NoModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: Settings {
                secrets: Some(SecretStore::open(pool, &dir.join("secret.key")).unwrap()),
                github_api: Some(github_api),
                ..Settings::default()
            },
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api/settings/github"), state)
    }

    async fn call(method: reqwest::Method, url: &str, body: Option<Value>) -> (u16, String) {
        let mut req = reqwest::Client::new().request(method, url);
        if let Some(body) = body {
            req = req.json(&body);
        }
        let res = req.send().await.unwrap();
        (res.status().as_u16(), res.text().await.unwrap())
    }

    #[tokio::test]
    async fn a_valid_token_connects_the_account_and_is_stored_for_push() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (url, state) = start(fake_github(seen.clone()).await).await;

        let (_, before) = call(reqwest::Method::GET, &url, None).await;
        assert_eq!(
            serde_json::from_str::<Value>(&before).unwrap(),
            json!({ "connected": false, "login": null })
        );

        let (status, body) = call(
            reqwest::Method::PUT,
            &url,
            Some(json!({ "token": " ghp_good " })),
        )
        .await;

        assert_eq!(status, 200);
        assert!(!body.contains("ghp_good"), "{body}");
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap(),
            json!({ "connected": true, "login": "octo" })
        );
        assert_eq!(seen.lock().unwrap().as_slice(), ["Bearer ghp_good"]);
        assert_eq!(token(&state).await.as_deref(), Some("ghp_good"));
        let (_, after) = call(reqwest::Method::GET, &url, None).await;
        assert!(after.contains("octo"));
    }

    #[tokio::test]
    async fn a_rejected_token_is_not_stored() {
        let (url, state) = start(fake_github(Arc::default()).await).await;
        let (status, body) = call(
            reqwest::Method::PUT,
            &url,
            Some(json!({ "token": "ghp_bad" })),
        )
        .await;
        assert_eq!(status, 400);
        assert!(body.contains("did not accept"), "{body}");
        assert_eq!(token(&state).await, None);

        let (status, _) = call(reqwest::Method::PUT, &url, Some(json!({ "token": "  " }))).await;
        assert_eq!(status, 400);
    }

    #[tokio::test]
    async fn disconnecting_forgets_the_token() {
        let (url, state) = start(fake_github(Arc::default()).await).await;
        call(
            reqwest::Method::PUT,
            &url,
            Some(json!({ "token": "ghp_good" })),
        )
        .await;

        let (status, body) = call(reqwest::Method::DELETE, &url, None).await;

        assert_eq!(status, 200);
        assert!(body.contains("\"connected\":false"));
        assert_eq!(token(&state).await, None);
    }

    /// The status and body text an [`ApiFailure`] would send.
    async fn failure_text(err: ApiFailure) -> (StatusCode, String) {
        let resp = err.into_response();
        let status = resp.status();
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    #[tokio::test]
    async fn opening_a_pull_request_returns_its_url_and_number() {
        let (url, state) = start(fake_github(Arc::default()).await).await;
        call(
            reqwest::Method::PUT,
            &url,
            Some(json!({ "token": "ghp_good" })),
        )
        .await;

        let pr = open_pull_request(
            &state,
            "acme",
            "widgets",
            "Add widgets",
            "Adds some widgets",
            "feat/x",
            "main",
        )
        .await
        .unwrap();

        assert_eq!(pr.url, "https://github.com/acme/widgets/pull/9");
        assert_eq!(pr.number, 9);
    }

    #[tokio::test]
    async fn opening_a_pull_request_without_a_connection_is_a_bad_request() {
        let (_, state) = start(fake_github(Arc::default()).await).await;

        let err = open_pull_request(&state, "acme", "widgets", "t", "b", "feat/x", "main")
            .await
            .unwrap_err();
        let (status, body) = failure_text(err).await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body.contains("connect a GitHub account"), "{body}");
    }

    #[tokio::test]
    async fn githubs_rejection_is_reported_with_its_message() {
        let (url, state) = start(fake_github(Arc::default()).await).await;
        call(
            reqwest::Method::PUT,
            &url,
            Some(json!({ "token": "ghp_good" })),
        )
        .await;

        let err = open_pull_request(&state, "acme", "widgets", "t", "b", "feat/none", "main")
            .await
            .unwrap_err();
        let (status, body) = failure_text(err).await;

        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert!(
            body.contains("No commits between main and feat/none"),
            "{body}"
        );
    }

    #[tokio::test]
    async fn an_unreachable_github_is_reported() {
        let (url, _) = start("http://127.0.0.1:1".into()).await;
        let (status, body) = call(
            reqwest::Method::PUT,
            &url,
            Some(json!({ "token": "ghp_good" })),
        )
        .await;
        assert_eq!(status, 502);
        assert!(body.contains("cannot reach GitHub"), "{body}");
    }
}
