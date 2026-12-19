//! Interface preferences every connected surface shares (PRD 2.0 §5.2
//! FR2): the chosen language for now. The host keeps them, so a newly
//! paired device starts with them, and hands each change to every open
//! socket, so the other surfaces follow at once.

use std::sync::OnceLock;

use api_types::InterfacePreferences;
use db::DbError;
use sqlx::SqlitePool;
use tokio::sync::broadcast;

const SETTING: &str = "interface";

fn feed() -> &'static broadcast::Sender<InterfacePreferences> {
    static FEED: OnceLock<broadcast::Sender<InterfacePreferences>> = OnceLock::new();
    FEED.get_or_init(|| broadcast::channel(16).0)
}

/// Changes as they are saved.
pub fn subscribe() -> broadcast::Receiver<InterfacePreferences> {
    feed().subscribe()
}

/// Why a change was not saved.
#[derive(Debug, thiserror::Error)]
pub enum InterfaceError {
    #[error("{0:?} is not a language code")]
    BadLanguage(String),
    #[error(transparent)]
    Db(#[from] DbError),
}

/// Whether `code` is shaped like a BCP 47 language tag: letters, digits
/// and hyphens, starting with a 2 or 3 letter language.
pub fn is_language_code(code: &str) -> bool {
    let mut parts = code.split('-');
    let language = parts.next().unwrap_or("");
    (2..=3).contains(&language.len())
        && language.chars().all(|c| c.is_ascii_alphabetic())
        && parts.all(|part| {
            (1..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_alphanumeric())
        })
}

/// The saved preferences; empty when none are saved or they cannot be read.
pub async fn preferences(pool: &SqlitePool) -> Result<InterfacePreferences, DbError> {
    Ok(db::get_setting(pool, SETTING)
        .await?
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default())
}

/// Save `preferences` and tell every open socket.
pub async fn set_preferences(
    pool: &SqlitePool,
    preferences: InterfacePreferences,
) -> Result<InterfacePreferences, InterfaceError> {
    if let Some(language) = &preferences.language {
        if !is_language_code(language) {
            return Err(InterfaceError::BadLanguage(language.clone()));
        }
    }
    let json = serde_json::to_string(&preferences).expect("preferences serialize");
    db::set_setting(pool, SETTING, &json).await?;
    let _ = feed().send(preferences.clone());
    Ok(preferences)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes_are_checked_for_shape() {
        for good in ["en", "ta", "zh-Hans", "pt-BR", "es-419"] {
            assert!(is_language_code(good), "{good}");
        }
        for bad in ["", "e", "english", "en_US", "en-", "../x"] {
            assert!(!is_language_code(bad), "{bad}");
        }
    }

    #[tokio::test]
    async fn saved_preferences_read_back_and_reach_open_sockets() {
        let pool = db::connect(":memory:").await.unwrap();
        assert_eq!(
            preferences(&pool).await.unwrap(),
            InterfacePreferences::default()
        );
        let mut rx = subscribe();
        let chosen = InterfacePreferences {
            language: Some("ta".into()),
        };
        set_preferences(&pool, chosen.clone()).await.unwrap();
        assert_eq!(preferences(&pool).await.unwrap(), chosen);
        assert_eq!(rx.recv().await.unwrap(), chosen);
        let bad = InterfacePreferences {
            language: Some("Tamil".into()),
        };
        assert!(matches!(
            set_preferences(&pool, bad).await,
            Err(InterfaceError::BadLanguage(_))
        ));
        assert_eq!(preferences(&pool).await.unwrap(), chosen);
    }
}
