//! Reviewer memory (PRD 2.0 §12, #541): entries by type and source, for
//! every repository or one, that reviews keep in mind, with search, bulk
//! clear and retention limits.

use std::sync::Arc;

use api_types::{
    ReviewMemory, ReviewMemoryClear, ReviewMemoryCleared, ReviewMemoryInput, ReviewMemoryKind,
    ReviewMemorySettings, ReviewMemorySource,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post, put},
    Json, Router,
};
use db::review_memory::{self, Filter, NewEntry, ReviewMemoryRow};
use serde::Deserialize;
use services::{
    review::MemoryNote,
    reviewer::{self, MEMORY_SETTING},
};

use crate::{projects::ApiFailure, state::AppState};

/// Entries listed at most.
const MAX_LIST: i64 = 1_000;
/// Entries a review reads at most; [`services::review::MAX_MEMORY`] cuts
/// them further by size.
const MAX_FOR_REVIEW: i64 = 200;
const MAX_CONTENT: usize = 2_000;
const MAX_RETENTION_DAYS: u32 = 3_650;
const MAX_KEPT: u32 = 100_000;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/reviewer/memory", get(list).post(create))
        .route("/api/reviewer/memory/clear", post(clear))
        .route(
            "/api/reviewer/memory/settings",
            get(settings_route).put(save_settings),
        )
        .route("/api/reviewer/memory/{id}", put(change).delete(remove))
        .merge(crate::memory_feed::router())
}

/// A stored entry as the API shows it.
pub fn memory_from_row(row: ReviewMemoryRow) -> ReviewMemory {
    ReviewMemory {
        kind: ReviewMemoryKind::parse(&row.kind).unwrap_or_default(),
        source: ReviewMemorySource::parse(&row.source).unwrap_or_default(),
        id: row.id,
        repo: row.repo,
        content: row.content,
        source_ref: row.source_ref,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

/// The saved memory settings, or the defaults.
pub async fn settings(state: &AppState) -> ReviewMemorySettings {
    match db::get_setting(&state.db, MEMORY_SETTING).await {
        Ok(Some(json)) => serde_json::from_str(&json).unwrap_or_default(),
        _ => ReviewMemorySettings::default(),
    }
}

/// Applies the retention limits.
pub async fn prune(state: &AppState, now: i64) {
    let limits = settings(state).await;
    let before =
        (limits.retention_days > 0).then(|| now - i64::from(limits.retention_days) * DAY_MS);
    let keep = (limits.max_entries > 0).then_some(i64::from(limits.max_entries));
    if let Err(err) = review_memory::prune(&state.db, before, keep).await {
        tracing::warn!(%err, "could not apply Reviewer memory's retention limits");
    }
}

/// What a review of `repo` keeps in mind: the entries for every repository
/// and its own, the most recently changed first. Empty when memory is off
/// for reviews. With `has_review_md`, the review already follows `repo`'s
/// REVIEW.md, so the entries imported from it are left out.
pub async fn notes(state: &AppState, repo: &str, has_review_md: bool) -> Vec<MemoryNote> {
    if !settings(state).await.use_in_reviews {
        return Vec::new();
    }
    match review_memory::for_repo(&state.db, repo, MAX_FOR_REVIEW).await {
        Ok(rows) => rows
            .into_iter()
            .filter(|row| {
                !(has_review_md
                    && row.source == ReviewMemorySource::ReviewMd.as_str()
                    && row
                        .repo
                        .as_deref()
                        .is_some_and(|r| r.eq_ignore_ascii_case(repo)))
            })
            .map(|row| MemoryNote {
                kind: ReviewMemoryKind::parse(&row.kind).unwrap_or_default(),
                text: row.content,
            })
            .collect(),
        Err(err) => {
            tracing::warn!(%err, "could not read Reviewer memory");
            Vec::new()
        }
    }
}

fn bad(message: &str) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, message)
}

fn internal(err: db::DbError) -> ApiFailure {
    ApiFailure::internal(err.to_string())
}

/// `global` or empty means every repository; otherwise `owner/name`.
fn repo_of(text: Option<&str>) -> Result<Option<String>, ApiFailure> {
    let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    if text.eq_ignore_ascii_case("global") {
        return Ok(None);
    }
    if !reviewer::is_repo_name(text) {
        return Err(bad("a repository is written owner/name"));
    }
    Ok(Some(text.to_string()))
}

/// A list or clear scope: none is everything, `global` the entries for
/// every repository, `owner/name` one repository's.
fn scope_of(text: Option<&str>) -> Result<Option<Option<String>>, ApiFailure> {
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) if t.eq_ignore_ascii_case("global") => Ok(Some(None)),
        Some(t) => repo_of(Some(t)).map(Some),
    }
}

fn content_of(text: &str) -> Result<&str, ApiFailure> {
    let text = text.trim();
    if text.is_empty() {
        return Err(bad("a memory entry needs some text"));
    }
    if text.chars().count() > MAX_CONTENT {
        return Err(bad("a memory entry is at most 2000 characters"));
    }
    Ok(text)
}

#[derive(Deserialize)]
struct ListQuery {
    scope: Option<String>,
    kind: Option<String>,
    source: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
}

/// `GET /api/reviewer/memory?scope=global|owner/name&kind=&source=&q=`.
async fn list(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<ReviewMemory>>, ApiFailure> {
    let scope = scope_of(query.scope.as_deref())?;
    let kind = match query.kind.as_deref().filter(|k| !k.is_empty()) {
        Some(k) => Some(
            ReviewMemoryKind::parse(k)
                .ok_or_else(|| bad("kind must be convention, architecture or feedback"))?,
        ),
        None => None,
    };
    let source = match query.source.as_deref().filter(|s| !s.is_empty()) {
        Some(s) => Some(
            ReviewMemorySource::parse(s)
                .ok_or_else(|| bad("source must be human, thread or review_md"))?,
        ),
        None => None,
    };
    let filter = Filter {
        repo: scope.as_ref().map(|s| s.as_deref()),
        kind: kind.map(ReviewMemoryKind::as_str),
        source: source.map(ReviewMemorySource::as_str),
        query: query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()),
    };
    let limit = query.limit.unwrap_or(MAX_LIST).clamp(1, MAX_LIST);
    let rows = review_memory::list(&state.db, filter, limit)
        .await
        .map_err(internal)?;
    Ok(Json(rows.into_iter().map(memory_from_row).collect()))
}

/// `POST /api/reviewer/memory`: adds an entry written by hand.
async fn create(
    State(state): State<Arc<AppState>>,
    Json(input): Json<ReviewMemoryInput>,
) -> Result<(StatusCode, Json<ReviewMemory>), ApiFailure> {
    let repo = repo_of(input.repo.as_deref())?;
    let content = content_of(&input.content)?;
    let now = services::projects::now_ms();
    let entry = NewEntry {
        repo: repo.as_deref(),
        kind: input.kind.as_str(),
        source: ReviewMemorySource::Human.as_str(),
        content,
        source_ref: None,
    };
    let row = review_memory::add(&state.db, entry, now)
        .await
        .map_err(internal)?;
    prune(&state, now).await;
    Ok((StatusCode::CREATED, Json(memory_from_row(row))))
}

/// `PUT /api/reviewer/memory/{id}`: changes an entry's scope, kind and text.
async fn change(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(input): Json<ReviewMemoryInput>,
) -> Result<Json<ReviewMemory>, ApiFailure> {
    let repo = repo_of(input.repo.as_deref())?;
    let content = content_of(&input.content)?;
    let now = services::projects::now_ms();
    let row = review_memory::update(
        &state.db,
        &id,
        repo.as_deref(),
        input.kind.as_str(),
        content,
        now,
    )
    .await
    .map_err(internal)?
    .ok_or_else(|| ApiFailure::new(StatusCode::NOT_FOUND, "no such memory entry"))?;
    Ok(Json(memory_from_row(row)))
}

/// `DELETE /api/reviewer/memory/{id}`.
async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    if review_memory::delete(&state.db, &id)
        .await
        .map_err(internal)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            "no such memory entry",
        ))
    }
}

/// `POST /api/reviewer/memory/clear`: deletes every entry that matches.
async fn clear(
    State(state): State<Arc<AppState>>,
    Json(input): Json<ReviewMemoryClear>,
) -> Result<Json<ReviewMemoryCleared>, ApiFailure> {
    let scope = scope_of(input.scope.as_deref())?;
    let filter = Filter {
        repo: scope.as_ref().map(|s| s.as_deref()),
        kind: input.kind.map(ReviewMemoryKind::as_str),
        source: input.source.map(ReviewMemorySource::as_str),
        query: input
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty()),
    };
    let removed = review_memory::clear(&state.db, filter)
        .await
        .map_err(internal)?;
    Ok(Json(ReviewMemoryCleared { removed }))
}

async fn settings_route(State(state): State<Arc<AppState>>) -> Json<ReviewMemorySettings> {
    Json(settings(&state).await)
}

/// `PUT /api/reviewer/memory/settings`: saves the settings and applies the
/// new retention limits at once.
async fn save_settings(
    State(state): State<Arc<AppState>>,
    Json(input): Json<ReviewMemorySettings>,
) -> Result<Json<ReviewMemorySettings>, ApiFailure> {
    if input.retention_days > MAX_RETENTION_DAYS {
        return Err(bad("retention is at most 3650 days"));
    }
    if input.max_entries > MAX_KEPT {
        return Err(bad("at most 100000 entries can be kept"));
    }
    let json = serde_json::to_string(&input).map_err(|e| ApiFailure::internal(e.to_string()))?;
    db::set_setting(&state.db, MEMORY_SETTING, &json)
        .await
        .map_err(internal)?;
    prune(&state, services::projects::now_ms()).await;
    Ok(Json(input))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use serde_json::json;
    use services::EventService;

    async fn start() -> (String, Arc<AppState>) {
        crate::test_support::chat_data_dir();
        let pool = db::connect(":memory:").await.unwrap();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool,
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = router().with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api/reviewer/memory"), state)
    }

    #[tokio::test]
    async fn entries_are_created_searched_changed_and_cleared() {
        let (base, state) = start().await;
        let client = reqwest::Client::new();
        let mut ids = Vec::new();
        for (repo, kind, content) in [
            (None, "convention", "Use snake_case in SQL"),
            (
                Some("acme/web"),
                "architecture",
                "The web app talks only to the API",
            ),
            (Some("acme/web"), "feedback", "Do not flag TODO comments"),
        ] {
            let made = client
                .post(&base)
                .json(&json!({ "repo": repo, "kind": kind, "content": content }))
                .send()
                .await
                .unwrap();
            assert_eq!(made.status(), StatusCode::CREATED);
            let made: ReviewMemory = made.json().await.unwrap();
            assert_eq!(made.source, ReviewMemorySource::Human);
            ids.push(made.id);
        }
        let refused = client
            .post(&base)
            .json(&json!({ "repo": "not a repo", "kind": "feedback", "content": "x" }))
            .send()
            .await
            .unwrap();
        assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
        let empty = client
            .post(&base)
            .json(&json!({ "kind": "feedback", "content": "  " }))
            .send()
            .await
            .unwrap();
        assert_eq!(empty.status(), StatusCode::BAD_REQUEST);

        let read = |query: &'static str| {
            let client = client.clone();
            let url = format!("{base}{query}");
            async move {
                client
                    .get(url)
                    .send()
                    .await
                    .unwrap()
                    .json::<Vec<ReviewMemory>>()
                    .await
                    .unwrap()
            }
        };
        assert_eq!(read("").await.len(), 3);
        assert_eq!(read("?scope=global").await.len(), 1);
        assert_eq!(read("?scope=acme/web&kind=feedback").await.len(), 1);
        assert_eq!(read("?q=api").await.len(), 1);
        assert_eq!(read("?source=thread").await.len(), 0);

        let changed: ReviewMemory = client
            .put(format!("{base}/{}", ids[0]))
            .json(&json!({ "repo": "acme/web", "kind": "feedback", "content": "Prefer early returns" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(changed.repo.as_deref(), Some("acme/web"));
        assert_eq!(changed.kind, ReviewMemoryKind::Feedback);

        let kept = notes(&state, "ACME/web", false).await;
        assert_eq!(kept.len(), 3);
        assert_eq!(kept[0].text, "Prefer early returns");
        assert!(notes(&state, "acme/api", false).await.is_empty());

        let gone = client
            .delete(format!("{base}/{}", ids[1]))
            .send()
            .await
            .unwrap();
        assert_eq!(gone.status(), StatusCode::NO_CONTENT);
        let again = client
            .delete(format!("{base}/{}", ids[1]))
            .send()
            .await
            .unwrap();
        assert_eq!(again.status(), StatusCode::NOT_FOUND);

        let cleared: ReviewMemoryCleared = client
            .post(format!("{base}/clear"))
            .json(&json!({ "scope": "acme/web", "kind": "feedback" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(cleared.removed, 2);
        assert!(read("").await.is_empty());
    }

    #[tokio::test]
    async fn settings_turn_memory_off_for_reviews_and_limit_what_is_kept() {
        let (base, state) = start().await;
        let client = reqwest::Client::new();
        for n in 0..3 {
            client
                .post(&base)
                .json(&json!({ "kind": "convention", "content": format!("Rule {n}") }))
                .send()
                .await
                .unwrap();
        }
        let defaults: ReviewMemorySettings = client
            .get(format!("{base}/settings"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(defaults.use_in_reviews);

        let saved = client
            .put(format!("{base}/settings"))
            .json(&json!({ "use_in_reviews": false, "retention_days": 30, "max_entries": 2 }))
            .send()
            .await
            .unwrap();
        assert_eq!(saved.status(), StatusCode::OK);
        let left: Vec<ReviewMemory> = client
            .get(&base)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(left.len(), 2, "the oldest entry is pruned");
        assert!(notes(&state, "acme/web", false).await.is_empty());

        let refused = client
            .put(format!("{base}/settings"))
            .json(&json!({ "use_in_reviews": true, "retention_days": 99999, "max_entries": 2 }))
            .send()
            .await
            .unwrap();
        assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    }
}
