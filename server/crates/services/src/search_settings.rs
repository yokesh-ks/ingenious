//! A chat's search settings (PRD 2.0 §7, issue #465): how many pages one
//! answer may fetch and how many tokens they may add.

use api_types::{SearchMode, SearchSettings, SessionKind};
use sqlx::SqlitePool;

use crate::projects::{get_session, ProjectError};

/// The search settings of chat `session_id`; Balanced until changed.
pub async fn settings(pool: &SqlitePool, session_id: &str) -> Result<SearchSettings, ProjectError> {
    let session = get_session(pool, session_id).await?;
    if session.kind != SessionKind::Chat {
        return Err(ProjectError::NotAChat);
    }
    let mode = db::search_settings::mode(pool, session_id)
        .await?
        .and_then(|mode| mode.parse::<SearchMode>().ok())
        .unwrap_or_default();
    Ok(SearchSettings { mode })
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
    db::search_settings::set_mode(pool, session_id, settings.mode.as_str()).await?;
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
}
