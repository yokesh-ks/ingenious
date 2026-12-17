//! Reviewer's throughput metrics (PRD 2.0 §12, #543): time to the first
//! review, time to merge and findings fixed, week by week. Reviewed pull
//! requests' opening and merge times are read from GitHub as the host
//! runs, so the metrics need no call to GitHub when the page opens.

use std::sync::Arc;

use api_types::ReviewMetrics;
use axum::{
    extract::{Query, State},
    routing::get,
    Json, Router,
};
use db::review_pulls::{self, PullTimes};
use serde::Deserialize;
use services::review_metrics::{compute, week_starts, MAX_WEEKS};

use crate::{github, gitlab, projects::ApiFailure, state::AppState};

/// An open pull request is read again after this long.
const STALE_MS: i64 = 60 * 60 * 1000;
/// Pull requests read from GitHub per pass.
const PER_PASS: i64 = 10;
const DEFAULT_WEEKS: u32 = 12;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/api/reviewer/metrics", get(read))
}

fn millis(stamp: Option<&str>) -> Option<i64> {
    stamp?
        .parse::<jiff::Timestamp>()
        .ok()
        .map(|t| t.as_millisecond())
}

/// A pull or merge request's times from its forge's answer for it.
/// GitHub and GitLab name them alike.
pub fn times(forge: &str, repo: &str, number: i64, pull: &serde_json::Value) -> PullTimes {
    let text = |key: &str| pull.get(key).and_then(|v| v.as_str());
    PullTimes {
        forge: forge.to_owned(),
        repo: repo.to_owned(),
        number,
        opened_at: millis(text("created_at")),
        merged_at: millis(text("merged_at")),
        closed_at: millis(text("closed_at")),
    }
}

/// Reads the times of reviewed pull and merge requests not yet read, and
/// of open ones not read for an hour. Only while Reviewer is on, for each
/// forge that is connected.
pub async fn refresh(state: &AppState, now: i64) {
    if !crate::reviewer::load(state).await.enabled {
        return;
    }
    if let Some(token) = github::token(state).await {
        let api = state
            .settings
            .github_api
            .clone()
            .unwrap_or_else(|| github::DEFAULT_API.to_string());
        refresh_on(state, now, "github", |repo, number| {
            reqwest::Client::new()
                .get(format!("{api}/repos/{repo}/pulls/{number}"))
                .header("user-agent", "ingenious")
                .header("accept", "application/vnd.github+json")
                .bearer_auth(&token)
        })
        .await;
    }
    if let Some(token) = gitlab::token(state).await {
        let api = gitlab::api(&gitlab::base(state).await);
        refresh_on(state, now, "gitlab", |repo, number| {
            reqwest::Client::new()
                .get(format!(
                    "{api}/projects/{}/merge_requests/{number}",
                    gitlab::project_id(repo)
                ))
                .header("user-agent", "ingenious")
                .header("PRIVATE-TOKEN", &token)
        })
        .await;
    }
}

async fn refresh_on(
    state: &AppState,
    now: i64,
    forge: &str,
    ask: impl Fn(&str, i64) -> reqwest::RequestBuilder,
) {
    let stale = match review_pulls::stale(&state.db, forge, now - STALE_MS, PER_PASS).await {
        Ok(stale) => stale,
        Err(err) => {
            tracing::warn!(%err, "could not list reviewed pull requests");
            return;
        }
    };
    for (repo, number) in stale {
        let pull = match ask(&repo, number).send().await {
            Ok(res) if res.status().is_success() => {
                res.json::<serde_json::Value>().await.unwrap_or_default()
            }
            Ok(res) => {
                tracing::debug!(status = %res.status(), %repo, number, forge, "no times");
                // Noted as read, so a gone request is not asked for on
                // every pass.
                serde_json::Value::Null
            }
            Err(err) => {
                tracing::warn!(err = %err.without_url(), forge, "cannot reach the forge");
                return;
            }
        };
        let found = times(forge, &repo, number, &pull);
        if let Err(err) = review_pulls::record(&state.db, &found, now).await {
            tracing::warn!(%err, "could not keep a pull request's times");
        }
    }
}

#[derive(Deserialize)]
struct Range {
    weeks: Option<u32>,
}

/// `GET /api/reviewer/metrics?weeks=12`: the weeks ending with this one,
/// Monday to Sunday in the host's time zone.
async fn read(
    State(state): State<Arc<AppState>>,
    Query(range): Query<Range>,
) -> Result<Json<ReviewMetrics>, ApiFailure> {
    let weeks = range.weeks.unwrap_or(DEFAULT_WEEKS);
    if weeks == 0 || weeks > MAX_WEEKS {
        return Err(ApiFailure::new(
            axum::http::StatusCode::BAD_REQUEST,
            format!("weeks must be between 1 and {MAX_WEEKS}"),
        ));
    }
    let now = services::projects::now_ms();
    Ok(Json(
        metrics(&state, now, weeks, &jiff::tz::TimeZone::system()).await?,
    ))
}

async fn metrics(
    state: &AppState,
    now: i64,
    weeks: u32,
    tz: &jiff::tz::TimeZone,
) -> Result<ReviewMetrics, ApiFailure> {
    let starts = week_starts(now, weeks, tz);
    let from = starts[0];
    let jobs = db::review_jobs::metric_jobs(&state.db, from)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    let pulls = review_pulls::for_metrics(&state.db, from)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(compute(&starts, &jobs, &pulls))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{extract::Path, response::IntoResponse};
    use db::review_jobs::{self, NewJob, Posted};
    use serde_json::json;
    use services::{secrets::SecretStore, EventService};

    const DAY: i64 = 86_400_000;
    // Monday 2027-01-04 00:00 UTC.
    const MONDAY: i64 = 1_799_020_800_000;

    async fn fake_github() -> String {
        let app = Router::new().route(
            "/repos/acme/web/pulls/{number}",
            get(|Path(number): Path<i64>| async move {
                match number {
                    1 => Json(json!({"created_at": "2027-01-04T00:00:00Z",
                        "merged_at": "2027-01-06T00:00:00Z", "closed_at": "2027-01-06T00:00:00Z"}))
                    .into_response(),
                    _ => axum::http::StatusCode::NOT_FOUND.into_response(),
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
        let dir = std::env::temp_dir().join(format!("ig-review-metrics-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(":memory:").await.unwrap();
        let secrets = SecretStore::open(pool.clone(), &dir.join("secret.key")).unwrap();
        secrets.set("github-token", "ghp_good").await.unwrap();
        let config = api_types::ReviewerConfig {
            enabled: true,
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
                github_api: Some(fake_github().await),
                ..Default::default()
            },
        })
    }

    async fn reviewed(state: &AppState, number: i64, at: i64) {
        let job = NewJob {
            repo: "acme/web",
            number,
            title: "t",
            author: "sam",
            url: "u",
            head_sha: "abc",
        };
        let row = review_jobs::add(&state.db, job, at).await.unwrap().unwrap();
        review_jobs::start(&state.db, &row.id, None, None, at)
            .await
            .unwrap();
        let posted = Posted {
            verdict: "commented",
            findings: 0,
            summary: "",
            review_url: None,
            findings_json: "[]",
        };
        review_jobs::finish(&state.db, &row.id, posted, at)
            .await
            .unwrap();
    }

    #[test]
    fn github_times_are_read_from_a_pull_request() {
        let pull = json!({"created_at": "2027-01-04T00:00:00Z", "merged_at": null});
        let found = times("github", "acme/web", 3, &pull);
        assert_eq!((found.opened_at, found.merged_at), (Some(MONDAY), None));
    }

    #[tokio::test]
    async fn metrics_come_from_jobs_and_pull_requests_read_from_github() {
        let state = state().await;
        reviewed(&state, 1, MONDAY + DAY / 2).await;
        reviewed(&state, 2, MONDAY + DAY).await;
        let now = MONDAY + 3 * DAY;
        refresh(&state, now).await;
        // Both were read, the missing one too, so neither is asked for
        // again straight away.
        assert!(review_pulls::stale(&state.db, "github", now - STALE_MS, 10)
            .await
            .unwrap()
            .is_empty());

        let m = metrics(&state, now, 2, &jiff::tz::TimeZone::UTC)
            .await
            .unwrap();
        assert_eq!(m.weeks.len(), 2);
        let week = &m.weeks[1];
        assert_eq!(week.start, MONDAY);
        assert_eq!(
            (week.first_reviews, week.first_review_ms),
            (2, Some(DAY / 2))
        );
        assert_eq!((week.merged, week.merge_ms), (1, Some(2 * DAY)));
    }
}
