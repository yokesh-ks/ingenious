//! Feeding Reviewer memory (PRD 2.0 §12, #542): each reviewed
//! repository's REVIEW.md is imported as convention entries, again when it
//! changes, and a resolved thread on one of Reviewer's comments that got a
//! reply becomes a feedback entry. Where each import stands is kept so the
//! Memory page can show it.

use std::sync::Arc;

use api_types::{
    ReviewImport, ReviewImportState, ReviewMemoryKind, ReviewMemorySource, ReviewMemorySync,
    ReviewScope,
};
use axum::{extract::State, routing::get, Json, Router};
use db::{
    review_jobs,
    review_memory::{self, Filter, NewEntry},
};
use serde::Deserialize;
use serde_json::json;
use services::review_memory::{review_id, review_md_entries, thread_feedback};

use crate::{github, state::AppState};

/// The settings key the sync status is kept under.
const SETTING: &str = "reviewer_memory_sync";
/// How often memory is fed without being asked.
const EVERY_MS: i64 = 30 * 60 * 1000;
/// Pull requests reviewed this recently have their threads read.
const WINDOW_MS: i64 = 14 * 24 * 60 * 60 * 1000;
const MAX_PULLS: i64 = 30;
const MAX_REPOS: usize = 50;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/api/reviewer/memory/sync", get(read).post(sync_now))
}

fn api(state: &AppState) -> String {
    state
        .settings
        .github_api
        .clone()
        .unwrap_or_else(|| github::DEFAULT_API.to_string())
}

/// GitHub's GraphQL endpoint for a REST base: `…/api/v3` on GitHub
/// Enterprise becomes `…/api/graphql`.
fn graphql(api: &str) -> String {
    let api = api.trim_end_matches('/');
    match api.strip_suffix("/v3") {
        Some(base) => format!("{base}/graphql"),
        None => format!("{api}/graphql"),
    }
}

/// Where feeding memory stands.
pub async fn status(state: &AppState) -> ReviewMemorySync {
    match db::get_setting(&state.db, SETTING).await {
        Ok(Some(json)) => serde_json::from_str(&json).unwrap_or_default(),
        _ => ReviewMemorySync::default(),
    }
}

async fn save(state: &AppState, status: &ReviewMemorySync) {
    let json = serde_json::to_string(status).unwrap_or_default();
    if let Err(err) = db::set_setting(&state.db, SETTING, &json).await {
        tracing::warn!(%err, "could not keep Reviewer memory's sync status");
    }
}

fn last_run(status: &ReviewMemorySync) -> i64 {
    status
        .imports
        .iter()
        .map(|i| i.checked_at)
        .chain(status.threads_checked_at)
        .max()
        .unwrap_or(0)
}

/// Feeds memory. Unless `force`, only while Reviewer is on and at most
/// every half hour.
pub async fn sync_once(state: &AppState, now: i64, force: bool) -> ReviewMemorySync {
    let mut status = status(state).await;
    let config = crate::reviewer::load(state).await;
    if !force && (!config.enabled || now - last_run(&status) < EVERY_MS) {
        return status;
    }
    let settings = crate::reviewer_memory::settings(state).await;
    let Some(token) = github::token(state).await else {
        status.error = Some("GitHub is not connected".into());
        save(state, &status).await;
        return status;
    };
    status.error = None;
    let api = api(state);

    if settings.import_review_md {
        let mut repos: Vec<String> = match config.scope {
            ReviewScope::Selected => config.repos.clone(),
            ReviewScope::All => Vec::new(),
        };
        repos.extend(review_jobs::repos(&state.db).await.unwrap_or_default());
        repos.retain(|r| services::reviewer::is_repo_name(r));
        repos.sort_by_key(|r| r.to_lowercase());
        repos.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        repos.truncate(MAX_REPOS);
        let mut imports = Vec::new();
        for repo in repos {
            let before = status
                .imports
                .iter()
                .find(|i| i.repo.eq_ignore_ascii_case(&repo))
                .cloned();
            imports.push(import(state, &api, &token, &repo, before, now).await);
        }
        status.imports = imports;
    }
    if settings.capture_threads {
        match capture(state, &api, &token, now).await {
            Ok((pulls, captured)) => {
                status.threads_pulls = pulls;
                status.threads_captured = captured;
                status.threads_error = None;
            }
            Err(why) => status.threads_error = Some(why),
        }
        status.threads_checked_at = Some(now);
    }
    save(state, &status).await;
    crate::reviewer_memory::prune(state, now).await;
    status
}

/// The reference of entry `n` (from 1) of `repo`'s REVIEW.md.
fn reference(repo: &str, n: usize) -> String {
    format!("{repo}/REVIEW.md#{n}")
}

/// Imports one repository's REVIEW.md, replacing its entries when the file
/// changed and removing them when it is gone.
async fn import(
    state: &AppState,
    api: &str,
    token: &str,
    repo: &str,
    before: Option<ReviewImport>,
    now: i64,
) -> ReviewImport {
    let prefix = format!("{repo}/REVIEW.md#");
    let source = ReviewMemorySource::ReviewMd.as_str();
    let mut result = ReviewImport {
        repo: repo.to_string(),
        checked_at: now,
        changed_at: before.as_ref().and_then(|b| b.changed_at),
        ..Default::default()
    };
    let reply = reqwest::Client::new()
        .get(format!("{api}/repos/{repo}/contents/REVIEW.md"))
        .header("authorization", format!("Bearer {token}"))
        .header("accept", "application/vnd.github.raw")
        .header("user-agent", "ingenious")
        .send()
        .await;
    let text = match reply {
        Ok(res) if res.status() == reqwest::StatusCode::NOT_FOUND => {
            let gone = review_memory::clear_imported(&state.db, source, &prefix)
                .await
                .unwrap_or(0);
            result.state = ReviewImportState::Missing;
            if gone > 0 {
                result.changed_at = Some(now);
            }
            return result;
        }
        Ok(res) if res.status().is_success() => match res.text().await {
            Ok(text) => text,
            Err(e) => return failed(result, before, e.without_url().to_string()),
        },
        Ok(res) => return failed(result, before, format!("GitHub answered {}", res.status())),
        Err(e) => return failed(result, before, e.without_url().to_string()),
    };

    let wanted = review_md_entries(&text);
    let filter = Filter {
        repo: Some(Some(repo)),
        source: Some(source),
        ..Default::default()
    };
    let mut stored: Vec<(usize, String)> = review_memory::list(&state.db, filter, 1_000)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| {
            let n = row.source_ref?.strip_prefix(&prefix)?.parse().ok()?;
            Some((n, row.content))
        })
        .collect();
    stored.sort_by_key(|(n, _)| *n);
    let same = stored.len() == wanted.len()
        && stored
            .iter()
            .zip(&wanted)
            .enumerate()
            .all(|(at, ((n, old), new))| *n == at + 1 && old == new);
    result.entries = wanted.len() as u32;
    if same {
        result.state = ReviewImportState::Unchanged;
        return result;
    }
    if let Err(err) = review_memory::clear_imported(&state.db, source, &prefix).await {
        return failed(result, before, err.to_string());
    }
    for (at, content) in wanted.iter().enumerate() {
        let source_ref = reference(repo, at + 1);
        let entry = NewEntry {
            repo: Some(repo),
            kind: ReviewMemoryKind::Convention.as_str(),
            source,
            content,
            source_ref: Some(&source_ref),
        };
        if let Err(err) = review_memory::add(&state.db, entry, now).await {
            return failed(result, before, err.to_string());
        }
    }
    result.state = ReviewImportState::Imported;
    result.changed_at = Some(now);
    result
}

fn failed(mut result: ReviewImport, before: Option<ReviewImport>, why: String) -> ReviewImport {
    result.state = ReviewImportState::Failed;
    result.entries = before.map_or(0, |b| b.entries);
    result.error = Some(why);
    result
}

#[derive(Deserialize)]
struct Answer {
    data: Option<Data>,
    errors: Option<Vec<GraphError>>,
}

#[derive(Deserialize)]
struct GraphError {
    message: String,
}

#[derive(Deserialize)]
struct Data {
    repository: Option<Repository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    pull_request: Option<PullThreads>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullThreads {
    review_threads: Nodes<Thread>,
}

#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    is_resolved: bool,
    path: Option<String>,
    comments: Nodes<Comment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    author: Option<Login>,
    body: String,
    url: String,
    pull_request_review: Option<Review>,
}

#[derive(Deserialize)]
struct Login {
    login: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    database_id: Option<i64>,
}

const THREADS: &str = "query($owner: String!, $name: String!, $number: Int!) { \
     repository(owner: $owner, name: $name) { pullRequest(number: $number) { \
     reviewThreads(first: 100) { nodes { isResolved path comments(first: 20) { \
     nodes { author { login } body url pullRequestReview { databaseId } } } } } } } }";

/// Reads the threads of recently reviewed pull requests. Returns how many
/// pull requests were read and how many entries were added.
async fn capture(state: &AppState, api: &str, token: &str, now: i64) -> Result<(u32, u32), String> {
    let pulls = review_jobs::reviewed_pulls(&state.db, now - WINDOW_MS, MAX_PULLS)
        .await
        .map_err(|e| e.to_string())?;
    let client = reqwest::Client::new();
    let mut captured = 0;
    let mut read = 0;
    for pull in pulls {
        let Some((owner, name)) = pull.repo.split_once('/') else {
            continue;
        };
        let ours: Vec<i64> = pull
            .review_urls
            .iter()
            .filter_map(|u| review_id(u))
            .collect();
        let answer: Answer = client
            .post(graphql(api))
            .header("authorization", format!("Bearer {token}"))
            .header("user-agent", "ingenious")
            .json(&json!({
                "query": THREADS,
                "variables": { "owner": owner, "name": name, "number": pull.number },
            }))
            .send()
            .await
            .map_err(|e| e.without_url().to_string())?
            .json()
            .await
            .map_err(|e| format!("GitHub's answer could not be read: {}", e.without_url()))?;
        if let Some(errors) = answer.errors.filter(|e| !e.is_empty()) {
            return Err(errors
                .into_iter()
                .map(|e| e.message)
                .collect::<Vec<_>>()
                .join("; "));
        }
        read += 1;
        let threads = answer
            .data
            .and_then(|d| d.repository)
            .and_then(|r| r.pull_request)
            .map(|p| p.review_threads.nodes)
            .unwrap_or_default();
        for thread in threads.into_iter().filter(|t| t.is_resolved) {
            let mut comments = thread.comments.nodes.into_iter();
            let Some(first) = comments.next() else {
                continue;
            };
            let review = first
                .pull_request_review
                .as_ref()
                .and_then(|r| r.database_id);
            if !review.is_some_and(|id| ours.contains(&id)) {
                continue;
            }
            if review_memory::seen(&state.db, &first.url)
                .await
                .map_err(|e| e.to_string())?
            {
                continue;
            }
            let replies: Vec<(String, String)> = comments
                .map(|c| {
                    (
                        c.author.map_or_else(|| "someone".into(), |a| a.login),
                        c.body,
                    )
                })
                .collect();
            if let Some(text) = thread_feedback(thread.path.as_deref(), &first.body, &replies) {
                let entry = NewEntry {
                    repo: Some(&pull.repo),
                    kind: ReviewMemoryKind::Feedback.as_str(),
                    source: ReviewMemorySource::Thread.as_str(),
                    content: &text,
                    source_ref: Some(&first.url),
                };
                review_memory::add(&state.db, entry, now)
                    .await
                    .map_err(|e| e.to_string())?;
                captured += 1;
            }
            review_memory::mark_seen(&state.db, &first.url, now)
                .await
                .map_err(|e| e.to_string())?;
        }
    }
    Ok((read, captured))
}

/// `GET /api/reviewer/memory/sync`.
async fn read(State(state): State<Arc<AppState>>) -> Json<ReviewMemorySync> {
    Json(status(&state).await)
}

/// `POST /api/reviewer/memory/sync`: feeds memory now.
async fn sync_now(State(state): State<Arc<AppState>>) -> Json<ReviewMemorySync> {
    Json(sync_once(&state, services::projects::now_ms(), true).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{
        extract::Path,
        http::StatusCode,
        routing::{get as route_get, post as route_post},
    };
    use serde_json::Value;
    use services::{secrets::SecretStore, EventService};
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake {
        review_md: Mutex<String>,
    }

    async fn fake_github(fake: Arc<Fake>) -> String {
        let threads = json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": [
            {"isResolved": true, "path": "src/app.rs", "comments": {"nodes": [
                {"author": {"login": "dev"}, "body": "**high** Divides by zero\n\nGuard it.",
                 "url": "https://github.com/acme/web/pull/7#discussion_r1",
                 "pullRequestReview": {"databaseId": 1}},
                {"author": {"login": "lead"}, "body": "b is checked by the caller",
                 "url": "https://github.com/acme/web/pull/7#discussion_r2",
                 "pullRequestReview": {"databaseId": 5}}]}},
            {"isResolved": true, "path": "src/b.rs", "comments": {"nodes": [
                {"author": {"login": "dev"}, "body": "**low** Name", "url": "u3",
                 "pullRequestReview": {"databaseId": 1}}]}},
            {"isResolved": false, "path": "src/c.rs", "comments": {"nodes": [
                {"author": {"login": "dev"}, "body": "**low** Open", "url": "u4",
                 "pullRequestReview": {"databaseId": 1}},
                {"author": {"login": "lead"}, "body": "later", "url": "u5",
                 "pullRequestReview": null}]}},
            {"isResolved": true, "path": "src/d.rs", "comments": {"nodes": [
                {"author": {"login": "lead"}, "body": "Someone else's thread", "url": "u6",
                 "pullRequestReview": {"databaseId": 9}},
                {"author": {"login": "dev"}, "body": "ok", "url": "u7",
                 "pullRequestReview": null}]}}
        ]}}}}});
        let app = Router::new()
            .route(
                "/repos/{owner}/{name}/contents/REVIEW.md",
                route_get(
                    |State(fake): State<Arc<Fake>>, Path((_, name)): Path<(String, String)>| async move {
                        let text = fake.review_md.lock().unwrap().clone();
                        if name == "web" && !text.is_empty() {
                            (StatusCode::OK, text)
                        } else {
                            (StatusCode::NOT_FOUND, String::new())
                        }
                    },
                ),
            )
            .route(
                "/graphql",
                route_post(move |Json(body): Json<Value>| {
                    let threads = threads.clone();
                    async move {
                        assert_eq!(body["variables"]["number"], 7);
                        Json(threads)
                    }
                }),
            )
            .with_state(fake);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        url
    }

    async fn state(fake: Arc<Fake>) -> Arc<AppState> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        crate::test_support::chat_data_dir();
        let dir = std::env::temp_dir().join(format!(
            "ig-memory-feed-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(":memory:").await.unwrap();
        let secrets = SecretStore::open(pool.clone(), &dir.join("secret.key")).unwrap();
        secrets.set("github-token", "ghp_good").await.unwrap();
        let config = api_types::ReviewerConfig {
            enabled: true,
            scope: ReviewScope::Selected,
            repos: vec!["acme/web".into(), "acme/api".into()],
            ..Default::default()
        };
        db::set_setting(
            &pool,
            services::reviewer::SETTING,
            &serde_json::to_string(&config).unwrap(),
        )
        .await
        .unwrap();
        let events = EventService::new();
        Arc::new(AppState {
            db: pool,
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: crate::settings::Settings {
                secrets: Some(secrets),
                github_api: Some(fake_github(fake).await),
                ..Default::default()
            },
        })
    }

    async fn imported(state: &AppState) -> Vec<String> {
        let filter = Filter {
            source: Some("review_md"),
            ..Default::default()
        };
        let mut rows = review_memory::list(&state.db, filter, 100).await.unwrap();
        rows.sort_by_key(|r| r.source_ref.clone());
        rows.into_iter().map(|r| r.content).collect()
    }

    #[tokio::test]
    async fn review_md_is_imported_and_imported_again_when_it_changes() {
        let fake = Arc::new(Fake::default());
        *fake.review_md.lock().unwrap() = "- Guard every division\n- Log once\n".into();
        let state = state(fake.clone()).await;

        let first = sync_once(&state, 1_000, true).await;
        assert_eq!(first.error, None);
        let web = first.imports.iter().find(|i| i.repo == "acme/web").unwrap();
        assert_eq!(
            (web.state, web.entries, web.changed_at),
            (ReviewImportState::Imported, 2, Some(1_000))
        );
        let api = first.imports.iter().find(|i| i.repo == "acme/api").unwrap();
        assert_eq!(api.state, ReviewImportState::Missing);
        assert_eq!(
            imported(&state).await,
            vec!["Guard every division", "Log once"]
        );
        let kept = crate::reviewer_memory::notes(&state, "acme/web", false).await;
        assert_eq!(kept.len(), 2);
        assert!(
            crate::reviewer_memory::notes(&state, "acme/web", true)
                .await
                .is_empty(),
            "a review that follows REVIEW.md does not read it twice"
        );

        let again = sync_once(&state, 2_000, true).await;
        let web = again.imports.iter().find(|i| i.repo == "acme/web").unwrap();
        assert_eq!(
            (web.state, web.changed_at),
            (ReviewImportState::Unchanged, Some(1_000))
        );

        assert_eq!(
            sync_once(&state, 3_000, false).await.imports[0].checked_at,
            2_000,
            "without being asked it waits half an hour"
        );

        *fake.review_md.lock().unwrap() = "- Guard every division\n".into();
        let changed = sync_once(&state, 4_000, true).await;
        let web = changed
            .imports
            .iter()
            .find(|i| i.repo == "acme/web")
            .unwrap();
        assert_eq!((web.state, web.entries), (ReviewImportState::Imported, 1));
        assert_eq!(imported(&state).await, vec!["Guard every division"]);

        fake.review_md.lock().unwrap().clear();
        let gone = sync_once(&state, 5_000, true).await;
        let web = gone.imports.iter().find(|i| i.repo == "acme/web").unwrap();
        assert_eq!(
            (web.state, web.changed_at),
            (ReviewImportState::Missing, Some(5_000))
        );
        assert!(imported(&state).await.is_empty());
        assert_eq!(status(&state).await, gone);
    }

    #[tokio::test]
    async fn a_resolved_thread_with_a_reply_becomes_feedback_once() {
        let state = state(Arc::new(Fake::default())).await;
        let job = review_jobs::NewJob {
            repo: "acme/web",
            number: 7,
            title: "Fix",
            author: "dev",
            url: "https://github.com/acme/web/pull/7",
            head_sha: "a1",
        };
        let row = review_jobs::add(&state.db, job, 1).await.unwrap().unwrap();
        review_jobs::start(&state.db, &row.id, None, None, 1)
            .await
            .unwrap();
        let posted = review_jobs::Posted {
            verdict: "changes_requested",
            findings: 1,
            summary: "s",
            review_url: Some("https://github.com/acme/web/pull/7#pullrequestreview-1"),
            findings_json: "[]",
        };
        review_jobs::finish(&state.db, &row.id, posted, 1_000)
            .await
            .unwrap();

        let synced = sync_once(&state, 2_000, true).await;
        assert_eq!((synced.threads_pulls, synced.threads_captured), (1, 1));
        assert_eq!(synced.threads_error, None);
        let filter = Filter {
            source: Some("thread"),
            ..Default::default()
        };
        let rows = review_memory::list(&state.db, filter, 10).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].kind, "feedback");
        assert_eq!(rows[0].repo.as_deref(), Some("acme/web"));
        assert!(rows[0].content.contains("Divides by zero"));
        assert!(rows[0]
            .content
            .contains("lead: \"b is checked by the caller\""));

        review_memory::delete(&state.db, &rows[0].id).await.unwrap();
        let later = sync_once(&state, 3_000, true).await;
        assert_eq!(
            later.threads_captured, 0,
            "a deleted entry is not captured again"
        );
        assert!(review_memory::list(&state.db, filter, 10)
            .await
            .unwrap()
            .is_empty());
    }

    #[test]
    fn graphql_lives_beside_the_rest_api() {
        assert_eq!(
            graphql("https://api.github.com"),
            "https://api.github.com/graphql"
        );
        assert_eq!(
            graphql("https://git.acme.dev/api/v3/"),
            "https://git.acme.dev/api/graphql"
        );
    }
}
