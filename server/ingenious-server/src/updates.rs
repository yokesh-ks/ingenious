//! Whether a newer Ingenious is out (PRD 2.0 §2, issue #578): the latest
//! release on GitHub Releases against this build's version. The desktop app
//! asks at start and the Settings Server page shows the answer with a link
//! to the release, where the person downloads it.
//!
//! `INGENIOUS_UPDATE_REPO` names another `owner/repo` to read releases
//! from, and `INGENIOUS_UPDATE_CHECK=off` turns the check off, so the host
//! never asks GitHub.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use api_types::UpdateCheck;
use axum::{http::StatusCode, routing::get, Json, Router};
use serde::Deserialize;

use crate::projects::ApiFailure;

/// The repository whose releases are Ingenious's.
pub const DEFAULT_REPO: &str = "yokesh-ks/ingenious";
/// How long an answer is kept before GitHub is asked again.
const KEEP: Duration = Duration::from_secs(6 * 60 * 60);
/// The longest GitHub may take to answer.
const LIMIT: Duration = Duration::from_secs(10);

/// Where to look, read once from the environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// The GitHub API's base address.
    pub api: String,
    /// `owner/repo`, or `None` when the check is off.
    pub repo: Option<String>,
}

impl Source {
    pub fn from_env() -> Self {
        Self::from_vars(
            std::env::var("INGENIOUS_UPDATE_REPO").ok().as_deref(),
            std::env::var("INGENIOUS_UPDATE_CHECK").ok().as_deref(),
        )
    }

    fn from_vars(repo: Option<&str>, check: Option<&str>) -> Self {
        let off = check.is_some_and(|value| value.eq_ignore_ascii_case("off"));
        let repo = repo
            .map(str::trim)
            .filter(|repo| !repo.is_empty())
            .unwrap_or(DEFAULT_REPO);
        Self {
            api: crate::github::DEFAULT_API.to_owned(),
            repo: (!off).then(|| repo.to_owned()),
        }
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
}

/// The version a release tag names, without a leading `v` or a product
/// prefix such as `ingenious-`.
pub fn tag_version(tag: &str) -> Option<semver::Version> {
    let start = tag.find(|c: char| c.is_ascii_digit())?;
    semver::Version::parse(&tag[start..]).ok()
}

/// What the person is told, from this build's version and the latest
/// release, if any.
pub fn answer(current: &str, latest: Option<(&str, &str)>) -> UpdateCheck {
    let found = latest.and_then(|(tag, url)| Some((tag_version(tag)?, url)));
    let newer = match (&found, semver::Version::parse(current)) {
        (Some((latest, _)), Ok(current)) => *latest > current,
        _ => false,
    };
    UpdateCheck {
        current: current.to_owned(),
        latest: found.as_ref().map(|(version, _)| version.to_string()),
        newer,
        url: found.map(|(_, url)| url.to_owned()),
        checking: true,
    }
}

/// Ask GitHub for the latest release of `source.repo`.
pub async fn check(source: &Source, current: &str) -> Result<UpdateCheck, ApiFailure> {
    let Some(repo) = &source.repo else {
        return Ok(UpdateCheck {
            current: current.to_owned(),
            checking: false,
            ..UpdateCheck::default()
        });
    };
    let unreachable = |why: String| {
        ApiFailure::new(
            StatusCode::BAD_GATEWAY,
            format!("cannot reach GitHub: {why}"),
        )
        .code("github_unreachable")
    };
    let response = reqwest::Client::new()
        .get(format!("{}/repos/{repo}/releases/latest", source.api))
        .header("user-agent", "ingenious")
        .header("accept", "application/vnd.github+json")
        .timeout(LIMIT)
        .send()
        .await
        .map_err(|e| unreachable(e.to_string()))?;
    // No release yet is an answer, not a failure.
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(answer(current, None));
    }
    if !response.status().is_success() {
        return Err(unreachable(format!("HTTP {}", response.status())));
    }
    let release: Release = response
        .json()
        .await
        .map_err(|e| unreachable(e.to_string()))?;
    Ok(answer(
        current,
        Some((&release.tag_name, &release.html_url)),
    ))
}

/// The last answer and when it came, shared by every request.
#[derive(Default)]
struct Kept(Mutex<Option<(Instant, UpdateCheck)>>);

/// `GET /api/updates`.
pub fn router<S: Clone + Send + Sync + 'static>(source: Source) -> Router<S> {
    let source = Arc::new(source);
    let kept = Arc::new(Kept::default());
    Router::new().route(
        "/api/updates",
        get(move || {
            let source = source.clone();
            let kept = kept.clone();
            async move {
                let fresh = kept.0.lock().unwrap().clone();
                if let Some((_, found)) = fresh.filter(|(at, _)| at.elapsed() < KEEP) {
                    return Ok(Json(found));
                }
                let found = check(&source, env!("CARGO_PKG_VERSION")).await?;
                *kept.0.lock().unwrap() = Some((Instant::now(), found.clone()));
                Ok::<_, ApiFailure>(Json(found))
            }
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_read_with_or_without_a_prefix() {
        assert_eq!(tag_version("v2.1.0"), Some(semver::Version::new(2, 1, 0)));
        assert_eq!(
            tag_version("ingenious-2.0.0"),
            Some(semver::Version::new(2, 0, 0))
        );
        assert_eq!(tag_version("nightly"), None);
    }

    #[test]
    fn only_a_later_release_is_offered() {
        let later = answer("2.0.0", Some(("v2.1.0", "https://example.test/r")));
        assert!(later.newer);
        assert_eq!(later.latest.as_deref(), Some("2.1.0"));
        assert_eq!(later.url.as_deref(), Some("https://example.test/r"));
        assert!(!answer("2.1.0", Some(("v2.1.0", "u"))).newer);
        assert!(!answer("2.2.0", Some(("v2.1.0", "u"))).newer);
        assert!(!answer("2.0.0-rc.1", Some(("v1.9.0", "u"))).newer);
        let none = answer("2.0.0", None);
        assert!(!none.newer && none.latest.is_none() && none.checking);
    }

    #[test]
    fn the_repository_and_the_off_switch_come_from_the_environment() {
        assert_eq!(
            Source::from_vars(None, None).repo.as_deref(),
            Some(DEFAULT_REPO)
        );
        assert_eq!(
            Source::from_vars(Some("me/fork"), None).repo.as_deref(),
            Some("me/fork")
        );
        assert_eq!(Source::from_vars(Some("me/fork"), Some("OFF")).repo, None);
    }

    async fn serve(status: StatusCode, body: &'static str) -> Source {
        let app = Router::new().route(
            "/repos/{owner}/{repo}/releases/latest",
            get(move || async move { (status, body) }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Source {
            api: format!("http://{addr}"),
            repo: Some("me/app".into()),
        }
    }

    #[tokio::test]
    async fn the_latest_release_is_read_from_github() {
        let source = serve(
            StatusCode::OK,
            r#"{"tag_name":"v9.0.0","html_url":"https://example.test/v9"}"#,
        )
        .await;
        let found = check(&source, "2.0.0").await.unwrap();
        assert!(found.newer);
        assert_eq!(found.latest.as_deref(), Some("9.0.0"));
    }

    #[tokio::test]
    async fn no_release_yet_is_no_update_and_an_error_is_a_failure() {
        let none = serve(StatusCode::NOT_FOUND, "{}").await;
        assert!(!check(&none, "2.0.0").await.unwrap().newer);
        let broken = serve(StatusCode::INTERNAL_SERVER_ERROR, "").await;
        assert!(check(&broken, "2.0.0").await.is_err());
    }

    #[tokio::test]
    async fn an_off_check_never_asks() {
        let off = Source {
            api: "http://127.0.0.1:9".into(),
            repo: None,
        };
        let found = check(&off, "2.0.0").await.unwrap();
        assert!(!found.checking && !found.newer);
    }
}
