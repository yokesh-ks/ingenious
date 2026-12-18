//! A chat's search settings (PRD 2.0 §7, issue #465): how many pages one
//! answer may fetch and how many tokens they may add.

use api_types::{SearchMode, SearchSettings, SearchSource, SessionKind};
use sqlx::SqlitePool;

use crate::projects::{get_session, ProjectError};

/// The search settings of chat `session_id`; Balanced until changed.
pub async fn settings(pool: &SqlitePool, session_id: &str) -> Result<SearchSettings, ProjectError> {
    let session = get_session(pool, session_id).await?;
    if session.kind != SessionKind::Chat {
        return Err(ProjectError::NotAChat);
    }
    let Some((mode, sources, domains)) = db::search_settings::get(pool, session_id).await? else {
        return Ok(SearchSettings::default());
    };
    Ok(SearchSettings {
        mode: mode.parse::<SearchMode>().unwrap_or_default(),
        sources: serde_json::from_str(&sources).unwrap_or_default(),
        domains: serde_json::from_str(&domains).unwrap_or_default(),
    })
}

/// The most sites one chat may restrict its searches to.
pub const MAX_DOMAINS: usize = 20;

/// `input` as a site name such as `example.org`: lower case, without a
/// scheme, `www.`, path or port. `None` when it isn't one.
pub fn site(input: &str) -> Option<String> {
    let mut site = input.trim().to_ascii_lowercase();
    for scheme in ["https://", "http://"] {
        if let Some(rest) = site.strip_prefix(scheme) {
            site = rest.to_owned();
        }
    }
    let site = site
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or_default()
        .trim_start_matches("www.")
        .trim_end_matches('.')
        .to_owned();
    let labels_ok = site.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    });
    (site.contains('.') && site.len() <= 253 && labels_ok).then_some(site)
}

/// `settings` with its sites written as [`site`] gives them, each once,
/// and each source once; `Err` names the first entry that isn't a site.
pub fn tidy(settings: &SearchSettings) -> Result<SearchSettings, String> {
    let mut domains: Vec<String> = Vec::new();
    for entry in settings.domains.iter().filter(|d| !d.trim().is_empty()) {
        let site = site(entry).ok_or_else(|| entry.trim().to_owned())?;
        if !domains.contains(&site) {
            domains.push(site);
        }
    }
    let sources = SearchSource::ALL
        .into_iter()
        .filter(|s| settings.sources.contains(s))
        .collect();
    Ok(SearchSettings {
        mode: settings.mode,
        sources,
        domains,
    })
}

/// Saves chat `session_id`'s search settings.
pub async fn save(
    pool: &SqlitePool,
    session_id: &str,
    settings: &SearchSettings,
) -> Result<SearchSettings, ProjectError> {
    let session = get_session(pool, session_id).await?;
    if session.kind != SessionKind::Chat {
        return Err(ProjectError::NotAChat);
    }
    let sources: Vec<&str> = settings.sources.iter().map(|s| s.as_str()).collect();
    db::search_settings::save(
        pool,
        session_id,
        settings.mode.as_str(),
        &serde_json::to_string(&sources).unwrap_or_else(|_| "[]".into()),
        &serde_json::to_string(&settings.domains).unwrap_or_else(|_| "[]".into()),
    )
    .await?;
    Ok(settings.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_chat_starts_balanced_and_keeps_its_mode() {
        let pool = db::connect(":memory:").await.unwrap();
        let root = std::env::temp_dir().join(format!("ig-search-{}", std::process::id()));
        let chat = db::create_chat_session(&pool, &root, "Chat", 1, None)
            .await
            .unwrap();
        assert_eq!(
            settings(&pool, &chat.id).await.unwrap().mode,
            SearchMode::Balanced
        );
        let quality = SearchSettings {
            mode: SearchMode::Quality,
            sources: vec![SearchSource::Academic],
            domains: vec!["arxiv.org".into()],
        };
        save(&pool, &chat.id, &quality).await.unwrap();
        assert_eq!(settings(&pool, &chat.id).await.unwrap(), quality);
    }

    #[tokio::test]
    async fn a_project_session_has_no_search_mode() {
        let pool = db::connect(":memory:").await.unwrap();
        let project = db::upsert_project(&pool, "/tmp/p", "p", 1).await.unwrap();
        let session = db::create_session_with(&pool, &project.id, "Plan", 1, None)
            .await
            .unwrap();
        assert!(matches!(
            settings(&pool, &session.id).await,
            Err(ProjectError::NotAChat)
        ));
    }

    #[test]
    fn sites_are_written_one_way() {
        assert_eq!(
            site(" HTTPS://www.Example.org/path?q=1").as_deref(),
            Some("example.org")
        );
        assert_eq!(site("docs.rs:443").as_deref(), Some("docs.rs"));
        for bad in ["", "localhost", "exa mple.org", "-a.org", "a..org", "*.org"] {
            assert_eq!(site(bad), None, "{bad}");
        }
    }

    #[test]
    fn tidy_drops_repeats_and_names_a_bad_site() {
        let tidy_one = tidy(&SearchSettings {
            mode: SearchMode::Speed,
            sources: vec![SearchSource::Academic, SearchSource::Web, SearchSource::Web],
            domains: vec!["arxiv.org".into(), "https://arxiv.org/".into(), " ".into()],
        })
        .unwrap();
        assert_eq!(
            tidy_one.sources,
            [SearchSource::Web, SearchSource::Academic]
        );
        assert_eq!(tidy_one.domains, ["arxiv.org"]);
        let bad = SearchSettings {
            domains: vec!["not a site".into()],
            ..Default::default()
        };
        assert_eq!(tidy(&bad), Err("not a site".into()));
    }
}
