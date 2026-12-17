//! The GitLab connection (PRD 2.0 §12, #544): a personal access token for
//! GitLab.com or a self-managed GitLab, checked against its API and stored
//! encrypted, and the calls Reviewer makes to review merge requests.

use std::sync::Arc;

use api_types::{ConnectGitLabRequest, GitLabConnection, ReviewRepo};
use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::{projects::ApiFailure, state::AppState};

pub const DEFAULT_URL: &str = "https://gitlab.com";
const TOKEN: &str = "gitlab-token";
const USERNAME: &str = "gitlab-username";
const URL: &str = "gitlab-url";
/// Pages of 100 projects read for the repository list.
const MAX_PAGES: u32 = 10;
/// Pages of 100 changed files read for one merge request's diff.
const MAX_DIFF_PAGES: u32 = 10;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route(
        "/settings/gitlab",
        get(connection).put(connect).delete(disconnect),
    )
}

/// The stored token, when GitLab is connected.
pub async fn token(state: &AppState) -> Option<String> {
    let store = state.settings.secrets.as_ref()?;
    store.get(TOKEN).await.unwrap_or_else(|err| {
        tracing::warn!(%err, "ignoring the stored GitLab token");
        None
    })
}

/// The GitLab address, such as `https://gitlab.com`.
pub async fn base(state: &AppState) -> String {
    db::get_setting(&state.db, URL)
        .await
        .ok()
        .flatten()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| DEFAULT_URL.to_string())
}

/// The REST API under a GitLab address.
pub fn api(base: &str) -> String {
    format!("{}/api/v4", base.trim_end_matches('/'))
}

/// A GitLab address as it is kept: http or https, with no path beyond
/// the GitLab's own, no query and no credentials.
pub fn tidy_url(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(DEFAULT_URL.to_string());
    }
    let url = reqwest::Url::parse(text).map_err(|_| format!("\"{text}\" is not an address"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("the GitLab address must start with https://".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("leave the user name out of the GitLab address".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("the GitLab address takes no query".into());
    }
    let mut out = url.as_str().trim_end_matches('/').to_string();
    if let Some(stripped) = out.strip_suffix("/api/v4") {
        out = stripped.to_string();
    }
    Ok(out)
}

/// A project path as one URL segment: `acme/web` becomes `acme%2Fweb`.
pub fn project_id(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn request(
    client: &reqwest::Client,
    method: reqwest::Method,
    token: &str,
    url: String,
) -> reqwest::RequestBuilder {
    client
        .request(method, url)
        .header("PRIVATE-TOKEN", token)
        .header("user-agent", "ingenious")
        .header("accept", "application/json")
}

fn get_json(token: &str, url: String) -> reqwest::RequestBuilder {
    request(&reqwest::Client::new(), reqwest::Method::GET, token, url)
}

fn unreachable(e: reqwest::Error) -> String {
    format!("cannot reach GitLab: {}", e.without_url())
}

async fn read<T: serde::de::DeserializeOwned>(
    res: reqwest::Response,
    what: &str,
) -> Result<T, String> {
    let status = res.status();
    if !status.is_success() {
        return Err(format!("GitLab answered {status} for {what}"));
    }
    res.json()
        .await
        .map_err(|e| format!("unexpected GitLab reply: {}", e.without_url()))
}

#[derive(Deserialize)]
struct User {
    username: String,
}

async fn current(state: &AppState) -> GitLabConnection {
    let url = base(state).await;
    if token(state).await.is_none() {
        return GitLabConnection {
            url,
            ..Default::default()
        };
    }
    GitLabConnection {
        connected: true,
        username: db::get_setting(&state.db, USERNAME).await.ok().flatten(),
        url,
    }
}

async fn connection(State(state): State<Arc<AppState>>) -> Json<GitLabConnection> {
    Json(current(&state).await)
}

/// The username of the account `token` belongs to.
async fn username_for(api: &str, token: &str) -> Result<String, ApiFailure> {
    let res = get_json(token, format!("{api}/user"))
        .send()
        .await
        .map_err(|e| ApiFailure::new(StatusCode::BAD_GATEWAY, unreachable(e)))?;
    match res.status() {
        status if status.is_success() => {
            res.json::<User>().await.map(|u| u.username).map_err(|e| {
                ApiFailure::new(
                    StatusCode::BAD_GATEWAY,
                    format!("unexpected GitLab reply: {}", e.without_url()),
                )
            })
        }
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "GitLab did not accept this token",
        )),
        status => Err(ApiFailure::new(
            StatusCode::BAD_GATEWAY,
            format!("GitLab answered {status}"),
        )),
    }
}

async fn connect(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ConnectGitLabRequest>,
) -> Result<Json<GitLabConnection>, ApiFailure> {
    let token = body.token.trim();
    if token.is_empty() {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "enter a GitLab token",
        ));
    }
    let url = tidy_url(body.url.as_deref().unwrap_or_default())
        .map_err(|why| ApiFailure::new(StatusCode::BAD_REQUEST, why))?;
    let store = state
        .settings
        .secrets
        .as_ref()
        .ok_or_else(|| ApiFailure::internal("secret storage is not available"))?;
    let username = username_for(&api(&url), token).await?;
    store
        .set(TOKEN, token)
        .await
        .map_err(ApiFailure::internal)?;
    for (key, value) in [(USERNAME, username.as_str()), (URL, url.as_str())] {
        db::set_setting(&state.db, key, value)
            .await
            .map_err(|e| ApiFailure::internal(e.to_string()))?;
    }
    Ok(Json(GitLabConnection {
        connected: true,
        username: Some(username),
        url,
    }))
}

async fn disconnect(
    State(state): State<Arc<AppState>>,
) -> Result<Json<GitLabConnection>, ApiFailure> {
    if let Some(store) = &state.settings.secrets {
        store.remove(TOKEN).await.map_err(ApiFailure::internal)?;
    }
    Ok(Json(current(&state).await))
}

#[derive(Deserialize)]
struct Project {
    path_with_namespace: String,
    #[serde(default)]
    visibility: Option<String>,
}

/// Every project the token is a member of, by path.
pub async fn projects(api: &str, token: &str) -> Result<Vec<ReviewRepo>, String> {
    let mut found = Vec::new();
    for page in 1..=MAX_PAGES {
        let res = get_json(
            token,
            format!(
                "{api}/projects?membership=true&archived=false&order_by=path&sort=asc\
                 &per_page=100&page={page}"
            ),
        )
        .send()
        .await
        .map_err(unreachable)?;
        let projects: Vec<Project> = read(res, "the projects").await?;
        let last = projects.len() < 100;
        found.extend(projects.into_iter().map(|p| ReviewRepo {
            full_name: p.path_with_namespace,
            private: p.visibility.as_deref() != Some("public"),
        }));
        if last {
            break;
        }
    }
    found.sort_by_key(|r| r.full_name.to_lowercase());
    Ok(found)
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Author {
    #[serde(default)]
    pub username: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DiffRefs {
    #[serde(default)]
    pub base_sha: Option<String>,
    #[serde(default)]
    pub start_sha: Option<String>,
    #[serde(default)]
    pub head_sha: Option<String>,
}

/// A merge request as GitLab answers it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct MergeRequest {
    pub iid: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub web_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub work_in_progress: bool,
    /// `opened`, `closed`, `merged` or `locked`.
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub author: Author,
    #[serde(default)]
    pub sha: Option<String>,
    #[serde(default)]
    pub source_branch: String,
    #[serde(default)]
    pub target_branch: String,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub diff_refs: Option<DiffRefs>,
}

impl MergeRequest {
    pub fn is_draft(&self) -> bool {
        self.draft || self.work_in_progress
    }

    /// GitLab's project and group access tokens act as bot users named
    /// `project_<id>_bot…` or `group_<id>_bot…`.
    pub fn by_bot(&self) -> bool {
        let name = &self.author.username;
        name.ends_with("[bot]")
            || ((name.starts_with("project_") || name.starts_with("group_"))
                && name.contains("_bot"))
    }
}

/// The open merge requests of `project`, the most recently updated first.
pub async fn open_merge_requests(
    api: &str,
    token: &str,
    project: &str,
) -> Result<Vec<MergeRequest>, String> {
    let id = project_id(project);
    let res = get_json(
        token,
        format!(
            "{api}/projects/{id}/merge_requests?state=opened&order_by=updated_at&sort=desc\
             &per_page=50"
        ),
    )
    .send()
    .await
    .map_err(unreachable)?;
    read(res, project).await
}

/// One merge request.
pub async fn merge_request(
    api: &str,
    token: &str,
    project: &str,
    iid: i64,
) -> Result<MergeRequest, String> {
    let id = project_id(project);
    let res = get_json(token, format!("{api}/projects/{id}/merge_requests/{iid}"))
        .send()
        .await
        .map_err(unreachable)?;
    read(res, "the merge request").await
}

#[derive(Debug, Clone, Default, Deserialize)]
struct Change {
    #[serde(default)]
    old_path: String,
    #[serde(default)]
    new_path: String,
    #[serde(default)]
    new_file: bool,
    #[serde(default)]
    deleted_file: bool,
    #[serde(default)]
    diff: String,
}

#[derive(Deserialize)]
struct Changes {
    #[serde(default)]
    changes: Vec<Change>,
}

/// A unified diff, as `git diff` writes it, from GitLab's changed files.
fn unified(changes: &[Change]) -> String {
    let mut out = String::new();
    for c in changes {
        out.push_str(&format!("diff --git a/{} b/{}\n", c.old_path, c.new_path));
        if c.new_file {
            out.push_str("--- /dev/null\n");
        } else {
            out.push_str(&format!("--- a/{}\n", c.old_path));
        }
        if c.deleted_file {
            out.push_str("+++ /dev/null\n");
        } else {
            out.push_str(&format!("+++ b/{}\n", c.new_path));
        }
        out.push_str(&c.diff);
        if !c.diff.is_empty() && !c.diff.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

/// A merge request's changes as a unified diff. Newer GitLabs list them
/// page by page; older ones answer them at once.
pub async fn diff(api: &str, token: &str, project: &str, iid: i64) -> Result<String, String> {
    let id = project_id(project);
    let mut changes: Vec<Change> = Vec::new();
    for page in 1..=MAX_DIFF_PAGES {
        let res = get_json(
            token,
            format!("{api}/projects/{id}/merge_requests/{iid}/diffs?per_page=100&page={page}"),
        )
        .send()
        .await
        .map_err(unreachable)?;
        if res.status() == StatusCode::NOT_FOUND && page == 1 {
            let res = get_json(
                token,
                format!("{api}/projects/{id}/merge_requests/{iid}/changes"),
            )
            .send()
            .await
            .map_err(unreachable)?;
            let all: Changes = read(res, "the diff").await?;
            return Ok(unified(&all.changes));
        }
        let found: Vec<Change> = read(res, "the diff").await?;
        let last = found.len() < 100;
        changes.extend(found);
        if last {
            break;
        }
    }
    Ok(unified(&changes))
}

/// A project's REVIEW.md, at `at` or its default branch, when it has one.
pub async fn review_md(api: &str, token: &str, project: &str, at: Option<&str>) -> Option<String> {
    if !services::reviewer::is_project_path(project) {
        return None;
    }
    let id = project_id(project);
    let reference = at.map(project_id).unwrap_or_else(|| "HEAD".into());
    let res = get_json(
        token,
        format!("{api}/projects/{id}/repository/files/REVIEW.md/raw?ref={reference}"),
    )
    .send()
    .await
    .ok()?;
    if !res.status().is_success() {
        return None;
    }
    res.text().await.ok().filter(|t| !t.trim().is_empty())
}

/// The old file's line for `new_line` in `path`'s part of `diff`: `None`
/// for an added line, `Some` for a line the change kept.
pub fn old_line(diff: &str, path: &str, new_line: u32) -> Option<u32> {
    let mut in_file = false;
    let (mut old, mut new) = (0u32, 0u32);
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            in_file = false;
            continue;
        }
        if let Some(name) = line.strip_prefix("+++ ") {
            in_file = name.strip_prefix("b/") == Some(path);
            continue;
        }
        if !in_file || line.starts_with("--- ") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("@@ -") {
            let mut parts = rest.split(' ');
            let start = |p: Option<&str>| -> u32 {
                p.and_then(|p| p.trim_start_matches(['-', '+']).split(',').next())
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0)
            };
            old = start(parts.next());
            new = start(parts.next());
            continue;
        }
        match line.chars().next() {
            Some('+') => {
                if new == new_line {
                    return None;
                }
                new += 1;
            }
            Some('-') => old += 1,
            Some('\\') => {}
            _ => {
                if new == new_line {
                    return Some(old);
                }
                old += 1;
                new += 1;
            }
        }
    }
    None
}

/// The file `new_path` was before the change, from the diff's headers;
/// a new file keeps its new path, as GitLab expects.
fn old_path<'a>(diff: &'a str, new_path: &'a str) -> &'a str {
    let mut last_old = None;
    for line in diff.lines() {
        if let Some(name) = line.strip_prefix("--- ") {
            last_old = name.strip_prefix("a/");
        }
        if line.strip_prefix("+++ b/") == Some(new_path) {
            return last_old.unwrap_or(new_path);
        }
    }
    new_path
}

#[derive(Deserialize)]
struct Note {
    id: i64,
}

/// Posts a review on a merge request: each comment as a discussion on its
/// line, then the summary as a note, listing the comments GitLab refused
/// on their lines. Answers the summary's address and the steps taken.
pub async fn post(
    api: &str,
    token: &str,
    project: &str,
    mr: &MergeRequest,
    diff: &str,
    outcome: &services::review::Outcome,
) -> Result<(Option<String>, Vec<String>), String> {
    let client = reqwest::Client::new();
    let id = project_id(project);
    let iid = mr.iid;
    let refs = mr.diff_refs.clone().unwrap_or_default();
    let mut steps = Vec::new();
    let mut refused = Vec::new();
    let mut placed = 0;
    for (path, line, text) in &outcome.comments {
        let old = old_line(diff, path, *line);
        let before = old_path(diff, path);
        let mut position = json!({
            "position_type": "text",
            "base_sha": refs.base_sha,
            "start_sha": refs.start_sha,
            "head_sha": refs.head_sha,
            "new_path": path,
            "old_path": before,
            "new_line": line,
        });
        if let Some(old) = old {
            position["old_line"] = json!(old);
        }
        let res = request(
            &client,
            reqwest::Method::POST,
            token,
            format!("{api}/projects/{id}/merge_requests/{iid}/discussions"),
        )
        .json(&json!({"body": text, "position": position}))
        .send()
        .await
        .map_err(unreachable)?;
        if res.status().is_success() {
            placed += 1;
        } else {
            refused.push((path, line, text));
        }
    }
    if !outcome.comments.is_empty() {
        steps.push(format!(
            "Posted {placed} comments on their lines{}",
            if refused.is_empty() {
                String::new()
            } else {
                format!("; GitLab refused {} there", refused.len())
            }
        ));
    }
    let mut body = String::new();
    if outcome.changes_requested {
        body.push_str("**Changes requested:** a finding fails the review gate.\n\n");
    }
    body.push_str(&outcome.body);
    for (path, line, text) in refused {
        body.push_str(&format!(
            "\n- `{path}:{line}` {}",
            text.replace("\n\n", ": ")
        ));
    }
    let res = request(
        &client,
        reqwest::Method::POST,
        token,
        format!("{api}/projects/{id}/merge_requests/{iid}/notes"),
    )
    .json(&json!({"body": body}))
    .send()
    .await
    .map_err(unreachable)?;
    let status = res.status();
    if !status.is_success() {
        return Err(format!("GitLab refused the review ({status})"));
    }
    steps.push("Posted the summary as a note".to_string());
    let note: Option<Note> = res.json().await.ok();
    let url = note
        .filter(|_| !mr.web_url.is_empty())
        .map(|n| format!("{}#note_{}", mr.web_url, n.id));
    Ok((url, steps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{body::Body, http::HeaderMap, http::Request};
    use serde_json::Value;
    use services::{secrets::SecretStore, EventService};
    use tower::ServiceExt;

    #[test]
    fn addresses_are_tidied_and_checked() {
        assert_eq!(tidy_url("").unwrap(), DEFAULT_URL);
        assert_eq!(
            tidy_url("https://git.acme.io/api/v4/").unwrap(),
            "https://git.acme.io"
        );
        assert_eq!(
            tidy_url("https://acme.io/gitlab").unwrap(),
            "https://acme.io/gitlab"
        );
        for bad in [
            "ftp://acme.io",
            "https://me:pw@acme.io",
            "https://acme.io?x=1",
            "not an address",
        ] {
            assert!(tidy_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_project_path_is_one_segment() {
        assert_eq!(project_id("acme/team/web"), "acme%2Fteam%2Fweb");
        assert_eq!(project_id("a.b-c_d"), "a.b-c_d");
    }

    const CHANGE: &str =
        "@@ -10,3 +10,4 @@\n let a = 1;\n-let b = 2;\n+let b = 3;\n+let c = a / 0;\n done();\n";

    #[test]
    fn changed_files_become_a_unified_diff() {
        let changes = vec![
            Change {
                old_path: "src/app.rs".into(),
                new_path: "src/app.rs".into(),
                diff: CHANGE.into(),
                ..Default::default()
            },
            Change {
                old_path: "new.txt".into(),
                new_path: "new.txt".into(),
                new_file: true,
                diff: "@@ -0,0 +1 @@\n+hi".into(),
                ..Default::default()
            },
        ];
        let diff = unified(&changes);
        assert!(diff.starts_with(
            "diff --git a/src/app.rs b/src/app.rs\n--- a/src/app.rs\n+++ b/src/app.rs\n@@"
        ));
        assert!(diff.contains("--- /dev/null\n+++ b/new.txt\n@@ -0,0 +1 @@\n+hi\n"));
    }

    #[test]
    fn kept_lines_have_an_old_line_and_added_ones_do_not() {
        let diff = unified(&[Change {
            old_path: "src/old.rs".into(),
            new_path: "src/app.rs".into(),
            diff: CHANGE.into(),
            ..Default::default()
        }]);
        assert_eq!(old_line(&diff, "src/app.rs", 10), Some(10));
        assert_eq!(old_line(&diff, "src/app.rs", 11), None);
        assert_eq!(old_line(&diff, "src/app.rs", 12), None);
        assert_eq!(old_line(&diff, "src/app.rs", 13), Some(12));
        assert_eq!(old_line(&diff, "other.rs", 10), None);
        assert_eq!(old_path(&diff, "src/app.rs"), "src/old.rs");
        assert_eq!(old_path(&diff, "gone.rs"), "gone.rs");
    }

    #[test]
    fn project_and_group_tokens_count_as_bots() {
        let by = |name: &str| MergeRequest {
            author: Author {
                username: name.into(),
            },
            ..Default::default()
        };
        assert!(by("project_42_bot_1a2b").by_bot());
        assert!(by("group_7_bot").by_bot());
        assert!(by("renovate[bot]").by_bot());
        assert!(!by("project_lead").by_bot());
        assert!(!by("dev").by_bot());
    }

    async fn fake_gitlab() -> String {
        let app = Router::new().route(
            "/api/v4/user",
            get(|headers: HeaderMap| async move {
                if headers["private-token"] == "glpat-good" {
                    (StatusCode::OK, Json(json!({"username": "yokesh"})))
                } else {
                    (StatusCode::UNAUTHORIZED, Json(json!({})))
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        url
    }

    async fn state() -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let dir = std::env::temp_dir().join(format!("ig-gitlab-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(":memory:").await.unwrap();
        let secrets = SecretStore::open(pool.clone(), &dir.join("secret.key")).unwrap();
        let events = EventService::new();
        Arc::new(AppState {
            db: pool,
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: crate::settings::Settings {
                secrets: Some(secrets),
                ..Default::default()
            },
        })
    }

    async fn call(state: &Arc<AppState>, method: &str, body: Value) -> (StatusCode, Value) {
        let res = Router::new()
            .nest("/api", router())
            .with_state(state.clone())
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri("/api/settings/gitlab")
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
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
    async fn a_token_connects_a_self_managed_gitlab_and_disconnects() {
        let state = state().await;
        let url = fake_gitlab().await;
        let (status, _) = call(&state, "PUT", json!({"token": "nope", "url": url})).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(token(&state).await.is_none());

        let (status, body) = call(
            &state,
            "PUT",
            json!({"token": " glpat-good ", "url": format!("{url}/api/v4/")}),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({"connected": true, "username": "yokesh", "url": url})
        );
        assert_eq!(token(&state).await.as_deref(), Some("glpat-good"));
        let (_, body) = call(&state, "GET", Value::Null).await;
        assert_eq!(body["connected"], true);

        let (status, body) = call(&state, "DELETE", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["connected"], false);
        assert!(token(&state).await.is_none());
    }
}
