//! Where answer widgets get their data (PRD 2.0 §7, #469): weather from
//! Open-Meteo once turned on, and stock prices from Alpha Vantage with the
//! user's key, kept with the other secrets.

use std::sync::Arc;

use api_types::{SaveWidgetSettings, WidgetSettings};
use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use serde::{Deserialize, Serialize};

use crate::{projects::ApiFailure, state::AppState};

const SETTING: &str = "widgets";
const STOCK_KEY: &str = "widgets:alpha-vantage-key";
/// The longest key taken.
const MAX_KEY: usize = 200;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/settings/widgets", get(read).put(save))
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    weather: bool,
}

async fn saved(state: &AppState) -> Saved {
    match db::get_setting(&state.db, SETTING).await {
        Ok(Some(text)) => serde_json::from_str(&text).unwrap_or_default(),
        _ => Saved::default(),
    }
}

async fn stock_key(state: &AppState) -> Option<String> {
    let store = state.settings.secrets.as_ref()?;
    store.get(STOCK_KEY).await.unwrap_or_else(|err| {
        tracing::warn!(%err, "ignoring the stored stock price key");
        None
    })
}

/// Puts the saved settings in force; run at start and after a change.
pub async fn load(state: &AppState) {
    state.agent.set_widgets(agent::widgets::Config {
        weather: saved(state).await.weather,
        stock_key: stock_key(state).await,
        ..Default::default()
    });
}

async fn current(state: &AppState) -> WidgetSettings {
    WidgetSettings {
        weather: saved(state).await.weather,
        stock_key_hint: stock_key(state)
            .await
            .map(|key| services::secrets::hint(&key)),
    }
}

/// `GET /api/settings/widgets`.
async fn read(State(state): State<Arc<AppState>>) -> Json<WidgetSettings> {
    Json(current(&state).await)
}

/// `PUT /api/settings/widgets`.
async fn save(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveWidgetSettings>,
) -> Result<Json<WidgetSettings>, ApiFailure> {
    if let Some(key) = body.stock_api_key.as_deref().map(str::trim) {
        let store = state.settings.secrets.as_ref().ok_or_else(|| {
            ApiFailure::new(
                StatusCode::CONFLICT,
                "keys cannot be saved here: the secret store is not open",
            )
        })?;
        if key.is_empty() {
            store
                .remove(STOCK_KEY)
                .await
                .map_err(ApiFailure::internal)?;
        } else {
            if key.len() > MAX_KEY || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(ApiFailure::new(
                    StatusCode::BAD_REQUEST,
                    "an Alpha Vantage key is letters and digits only",
                )
                .code("widget_key_invalid"));
            }
            store
                .set(STOCK_KEY, key)
                .await
                .map_err(ApiFailure::internal)?;
        }
    }
    let json = serde_json::to_string(&Saved {
        weather: body.weather,
    })
    .map_err(|e| ApiFailure::internal(e.to_string()))?;
    db::set_setting(&state.db, SETTING, &json)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    load(&state).await;
    Ok(Json(current(&state).await))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use serde_json::json;
    use services::{secrets::SecretStore, EventService};

    #[tokio::test]
    async fn the_settings_keep_the_key_secret_and_reach_the_agent() {
        crate::test_support::chat_data_dir();
        let dir = std::env::temp_dir().join(format!("ig-widgets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(":memory:").await.unwrap();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool.clone(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: crate::settings::Settings {
                secrets: Some(SecretStore::open(pool.clone(), &dir.join("secret.key")).unwrap()),
                ..Default::default()
            },
        });
        let Json(first) = read(State(state.clone())).await;
        assert_eq!(first, WidgetSettings::default());

        let Json(saved) = save(
            State(state.clone()),
            Json(SaveWidgetSettings {
                weather: true,
                stock_api_key: Some(" DEMOKEY1234 ".into()),
            }),
        )
        .await
        .unwrap();
        assert!(saved.weather);
        assert_eq!(saved.stock_key_hint.as_deref(), Some("…1234"));
        let raw = serde_json::to_value(&saved).unwrap();
        assert!(!raw.to_string().contains("DEMOKEY"), "{raw}");

        // The agent now answers from the providers: the stock key is set.
        let out = agent::widgets::run(
            &agent::widgets::Config {
                weather: true,
                stock_key: stock_key(&state).await,
                ..Default::default()
            },
            &json!({"kind": "calculator", "expression": "1+1"}),
        )
        .await;
        assert_eq!(out.output, "1+1 = 2");
        assert_eq!(stock_key(&state).await.as_deref(), Some("DEMOKEY1234"));

        // No key in the body keeps it; an empty one removes it.
        let Json(kept) = save(
            State(state.clone()),
            Json(SaveWidgetSettings {
                weather: false,
                stock_api_key: None,
            }),
        )
        .await
        .unwrap();
        assert!(!kept.weather);
        assert!(kept.stock_key_hint.is_some());
        let bad = save(
            State(state.clone()),
            Json(SaveWidgetSettings {
                weather: false,
                stock_api_key: Some("not a key!".into()),
            }),
        )
        .await
        .unwrap_err();
        assert_eq!(bad.code, Some("widget_key_invalid"));
        let Json(removed) = save(
            State(state.clone()),
            Json(SaveWidgetSettings {
                weather: false,
                stock_api_key: Some(String::new()),
            }),
        )
        .await
        .unwrap();
        assert_eq!(removed.stock_key_hint, None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
