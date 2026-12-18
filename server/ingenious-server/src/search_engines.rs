//! Settings → Search (PRD 2.0 §7, issue #468): the user's own SearXNG
//! instance, which `web_search` sends every search to, and which of its
//! engines those searches use.

use std::collections::BTreeSet;
use std::sync::Arc;

use agent::searxng;
use api_types::{SaveSearchInstance, SearchEngines, SetSearchEngine};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::{projects::ApiFailure, state::AppState};

const SETTING: &str = "searxng";

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/settings/search", get(read).put(save_instance))
        .route("/settings/search/engines/{name}", put(set_engine))
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    enabled: BTreeSet<String>,
    #[serde(default)]
    disabled: BTreeSet<String>,
}

impl Saved {
    fn config(self) -> searxng::Config {
        searxng::Config {
            url: self.url,
            enabled: self.enabled,
            disabled: self.disabled,
        }
    }

    fn from_config(config: &searxng::Config) -> Self {
        Self {
            url: config.url.clone(),
            enabled: config.enabled.clone(),
            disabled: config.disabled.clone(),
        }
    }
}

async fn saved(state: &AppState) -> searxng::Config {
    match db::get_setting(&state.db, SETTING).await {
        Ok(Some(text)) => serde_json::from_str::<Saved>(&text)
            .unwrap_or_default()
            .config(),
        _ => searxng::Config::default(),
    }
}

async fn store(state: &AppState, config: &searxng::Config) -> Result<(), ApiFailure> {
    let json = serde_json::to_string(&Saved::from_config(config))
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    db::set_setting(&state.db, SETTING, &json)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    state.agent.set_searxng(config.clone());
    Ok(())
}

/// Puts the saved instance in force; run at start.
pub async fn load(state: &AppState) {
    state.agent.set_searxng(saved(state).await);
}

/// The instance's engines as the user has them, or why they can't be read.
async fn listed(config: &searxng::Config) -> SearchEngines {
    let Some(url) = config.url.clone() else {
        return SearchEngines::default();
    };
    match searxng::instance_config(&url).await {
        Ok(answer) => SearchEngines {
            engines: searxng::engines(&answer, config),
            url: Some(url),
            problem: None,
        },
        Err(problem) => SearchEngines {
            url: Some(url),
            engines: Vec::new(),
            problem: Some(problem),
        },
    }
}

/// `GET /api/settings/search`.
async fn read(State(state): State<Arc<AppState>>) -> Json<SearchEngines> {
    Json(listed(&saved(&state).await).await)
}

/// `PUT /api/settings/search`: sets the instance, or removes it when empty.
/// Changing the instance forgets the engine choices made for the last one.
async fn save_instance(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveSearchInstance>,
) -> Result<Json<SearchEngines>, ApiFailure> {
    let mut config = saved(&state).await;
    let url = if body.url.trim().is_empty() {
        None
    } else {
        Some(searxng::check_url(&body.url).map_err(|why| {
            ApiFailure::new(StatusCode::BAD_REQUEST, why).code("search_url_invalid")
        })?)
    };
    if url != config.url {
        config = searxng::Config {
            url,
            ..Default::default()
        };
    }
    store(&state, &config).await?;
    Ok(Json(listed(&config).await))
}

/// `PUT /api/settings/search/engines/{name}`: turns one engine on or off for
/// the searches that follow.
async fn set_engine(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Json(body): Json<SetSearchEngine>,
) -> Result<Json<SearchEngines>, ApiFailure> {
    let mut config = saved(&state).await;
    let Some(url) = config.url.clone() else {
        return Err(
            ApiFailure::new(StatusCode::CONFLICT, "no SearXNG instance is set")
                .code("search_not_set"),
        );
    };
    let answer = searxng::instance_config(&url).await.map_err(|why| {
        ApiFailure::new(StatusCode::BAD_GATEWAY, why).code("search_instance_unreachable")
    })?;
    let default = answer["engines"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|engine| engine["name"].as_str() == Some(name.as_str()))
        .map(|engine| engine["enabled"].as_bool().unwrap_or(true))
        .ok_or_else(|| {
            ApiFailure::new(
                StatusCode::NOT_FOUND,
                format!("the instance has no engine called {name}"),
            )
        })?;
    searxng::choose(&mut config, &name, body.enabled, default);
    store(&state, &config).await?;
    Ok(Json(SearchEngines {
        engines: searxng::engines(&answer, &config),
        url: Some(url),
        problem: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::response::IntoResponse;
    use serde_json::json;
    use services::EventService;

    async fn instance() -> String {
        let app = Router::new()
            .route(
                "/config",
                get(|| async {
                    Json(json!({ "engines": [
                        { "name": "google", "shortcut": "go", "categories": ["general"], "enabled": true },
                        { "name": "arxiv", "shortcut": "arx", "categories": ["science"], "enabled": false }
                    ]}))
                }),
            )
            .route(
                "/search",
                get(|axum::extract::RawQuery(query): axum::extract::RawQuery| async move {
                    Json(json!({
                        "results": [{ "url": "https://example.org/a", "title": query.unwrap_or_default() }],
                        "suggestions": []
                    }))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn the_instance_lists_engines_and_a_choice_changes_the_next_search() {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let Json(none) = read(State(state.clone())).await;
        assert_eq!(none, SearchEngines::default());
        let refused = set_engine(
            State(state.clone()),
            Path("google".into()),
            Json(SetSearchEngine { enabled: false }),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(refused.into_response().status(), StatusCode::CONFLICT);
        let bad = save_instance(
            State(state.clone()),
            Json(SaveSearchInstance {
                url: "ftp://x".into(),
            }),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(bad.into_response().status(), StatusCode::BAD_REQUEST);

        let url = instance().await;
        let Json(listed) = save_instance(
            State(state.clone()),
            Json(SaveSearchInstance {
                url: format!("{url}/"),
            }),
        )
        .await
        .unwrap();
        assert_eq!(listed.url.as_deref(), Some(url.as_str()));
        assert_eq!(listed.engines.len(), 2);
        assert!(listed.problem.is_none());

        let Json(after) = set_engine(
            State(state.clone()),
            Path("google".into()),
            Json(SetSearchEngine { enabled: false }),
        )
        .await
        .unwrap();
        let google = after.engines.iter().find(|e| e.name == "google").unwrap();
        assert!(!google.enabled && google.changed);
        let config = state.agent.searxng();
        assert!(config.disabled.contains("google"));
        let found = searxng::search(
            &config,
            &searxng::Query {
                text: "dioxus".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(found.hits[0].title.contains("disabled_engines=google"));

        let reloaded = Arc::new(AppState {
            db: state.db.clone(),
            agent: Agent::with_providers(Default::default(), state.events.clone()),
            events: state.events.clone(),
            terminals: Default::default(),
            settings: Default::default(),
        });
        load(&reloaded).await;
        assert_eq!(reloaded.agent.searxng(), config);

        let Json(gone) = save_instance(
            State(state.clone()),
            Json(SaveSearchInstance { url: " ".into() }),
        )
        .await
        .unwrap();
        assert_eq!(gone, SearchEngines::default());
        assert_eq!(state.agent.searxng(), searxng::Config::default());
    }

    #[tokio::test]
    async fn an_unreachable_instance_is_reported() {
        let config = searxng::Config {
            url: Some("http://127.0.0.1:9".into()),
            ..Default::default()
        };
        let listed = listed(&config).await;
        assert!(listed.engines.is_empty());
        assert!(listed.problem.is_some());
    }
}
