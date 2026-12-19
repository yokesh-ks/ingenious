//! The Discover feed (PRD 2.0 §7, issue #470): news for the topics the user
//! follows, found through their own SearXNG instance. Topics and the items
//! last found for them are kept in this machine's database; an item can
//! start a chat about it.

use std::sync::Arc;
use std::time::Duration;

use agent::searxng;
use api_types::{
    AddDiscoverTopic, CreateSessionRequest, DiscoverChat, DiscoverFeed, DiscoverItem,
    DiscoverTopic, Session,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};

use crate::{projects::ApiFailure, state::AppState};

type ApiResult<T> = Result<Json<T>, ApiFailure>;

/// The most items kept for one topic.
const PER_TOPIC: usize = 10;
/// The longest topic name.
const MAX_NAME: usize = 80;
/// The most topics followed at once.
const MAX_TOPICS: usize = 30;
/// How old a topic's items get before the background job fetches it again.
const STALE_MS: i64 = 6 * 60 * 60 * 1000;
/// How often the background job looks for stale topics.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/discover", get(feed))
        .route("/discover/topics", post(add_topic))
        .route("/discover/topics/{id}", delete(remove_topic))
        .route("/discover/refresh", post(refresh))
        .route("/discover/items/{id}/chat", post(chat_about))
}

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn now() -> i64 {
    services::projects::now_ms() as i64
}

async fn read_feed(state: &AppState) -> Result<DiscoverFeed, ApiFailure> {
    let topics = db::discover::topics(&state.db)
        .await
        .map_err(internal)?
        .into_iter()
        .map(|(id, name, _, fetched_at)| DiscoverTopic {
            id,
            name,
            fetched_at,
        })
        .collect();
    let items = db::discover::items(&state.db)
        .await
        .map_err(internal)?
        .into_iter()
        .map(item)
        .collect();
    Ok(DiscoverFeed { topics, items })
}

fn item(row: db::discover::ItemRow) -> DiscoverItem {
    DiscoverItem {
        id: row.id,
        topic_id: row.topic_id,
        title: row.title,
        url: row.url,
        snippet: row.snippet,
        engine: row.engine,
        thumbnail: row.thumbnail,
    }
}

/// `GET /api/discover`.
async fn feed(State(state): State<Arc<AppState>>) -> ApiResult<DiscoverFeed> {
    Ok(Json(read_feed(&state).await?))
}

/// `POST /api/discover/topics`: follows a topic and, when an instance is
/// set, fetches its items at once.
async fn add_topic(
    State(state): State<Arc<AppState>>,
    Json(body): Json<AddDiscoverTopic>,
) -> ApiResult<DiscoverFeed> {
    let name = body.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("a topic needs a name of 1 to {MAX_NAME} characters"),
        )
        .code("discover_topic_invalid"));
    }
    let count = db::discover::topics(&state.db)
        .await
        .map_err(internal)?
        .len();
    if count >= MAX_TOPICS {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("at most {MAX_TOPICS} topics can be followed"),
        )
        .code("discover_topics_too_many"));
    }
    let Some(id) = db::discover::add_topic(&state.db, &name, now())
        .await
        .map_err(internal)?
    else {
        return Err(
            ApiFailure::new(StatusCode::CONFLICT, "that topic is already followed")
                .code("discover_topic_exists"),
        );
    };
    let config = crate::search_engines::saved(&state).await;
    if config.url.is_some() {
        // The topic is kept even when its first fetch fails; refreshing
        // later tries again.
        if let Err(why) = fetch(&state, &config, &id, &name).await {
            tracing::warn!(%why, "discover: first fetch of a topic failed");
        }
    }
    Ok(Json(read_feed(&state).await?))
}

/// `DELETE /api/discover/topics/{id}`: stops following a topic and forgets
/// its items.
async fn remove_topic(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<DiscoverFeed> {
    if !db::discover::remove_topic(&state.db, &id)
        .await
        .map_err(internal)?
    {
        return Err(ApiFailure::new(StatusCode::NOT_FOUND, "no such topic")
            .code("discover_topic_not_found"));
    }
    Ok(Json(read_feed(&state).await?))
}

/// Fetches one topic's news and keeps it in place of what was there.
async fn fetch(
    state: &AppState,
    config: &searxng::Config,
    topic_id: &str,
    name: &str,
) -> Result<(), String> {
    let query = searxng::Query {
        text: name.to_owned(),
        categories: vec!["news".to_owned()],
        domains: Vec::new(),
        page: 1,
    };
    let found = searxng::search_upto(config, &query, PER_TOPIC).await?;
    let items: Vec<_> = found
        .hits
        .iter()
        .map(|hit| db::discover::NewItem {
            title: &hit.title,
            url: &hit.url,
            snippet: &hit.snippet,
            engine: &hit.engine,
            thumbnail: hit.thumbnail.as_deref().or(hit.image.as_deref()),
        })
        .collect();
    db::discover::replace_items(&state.db, topic_id, &items, now())
        .await
        .map_err(|e| e.to_string())
}

/// Fetches every topic whose items are older than `stale_ms`; the first
/// failure, if any, comes back once the others have been tried.
async fn fetch_all(state: &AppState, stale_ms: i64) -> Result<(), ApiFailure> {
    let config = crate::search_engines::saved(state).await;
    if config.url.is_none() {
        return Err(crate::search_engines::not_set());
    }
    let cutoff = now() - stale_ms;
    let mut failed = None;
    for (id, name, _, fetched_at) in db::discover::topics(&state.db).await.map_err(internal)? {
        if fetched_at.is_some_and(|at| at > cutoff) {
            continue;
        }
        if let Err(why) = fetch(state, &config, &id, &name).await {
            failed.get_or_insert(why);
        }
    }
    match failed {
        None => Ok(()),
        Some(why) => {
            Err(ApiFailure::new(StatusCode::BAD_GATEWAY, why).code("search_instance_unreachable"))
        }
    }
}

/// `POST /api/discover/refresh`: fetches every topic now.
async fn refresh(State(state): State<Arc<AppState>>) -> ApiResult<DiscoverFeed> {
    fetch_all(&state, i64::MIN / 2).await?;
    Ok(Json(read_feed(&state).await?))
}

/// The first message of a chat about `item`.
fn opening(prompt: &str, item: &db::discover::ItemRow) -> String {
    let prompt = match prompt.trim() {
        "" => "Tell me more about this.",
        text => text,
    };
    let mut text = format!("{prompt}\n\n{}\n{}", item.title, item.url);
    if !item.snippet.trim().is_empty() {
        text.push_str(&format!("\n\n{}", item.snippet.trim()));
    }
    text
}

/// `POST /api/discover/items/{id}/chat`: starts a new chat whose first
/// message asks about the item.
async fn chat_about(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    body: Option<Json<DiscoverChat>>,
) -> ApiResult<Session> {
    let Some(found) = db::discover::item(&state.db, &id).await.map_err(internal)? else {
        return Err(
            ApiFailure::new(StatusCode::NOT_FOUND, "no such item").code("discover_item_not_found")
        );
    };
    let prompt = body.map(|Json(body)| body.prompt).unwrap_or_default();
    let Json(session) = crate::projects::create_chat(
        State(state.clone()),
        Some(Json(CreateSessionRequest::default())),
    )
    .await?;
    crate::routes::ensure_open(&state, &session.id).await;
    crate::routes::handle_message(
        &state,
        api_types::ClientMessage::SendMessage {
            session_id: session.id.clone(),
            text: opening(&prompt, &found),
            tools: true,
            skill: None,
            images: Vec::new(),
        },
    )
    .await;
    Ok(Json(session))
}

/// Keeps followed topics fresh: once an hour, fetches those not fetched in
/// the last six hours. Does nothing while no instance is set.
pub fn spawn(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(CHECK_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if crate::search_engines::saved(&state).await.url.is_none() {
                continue;
            }
            if let Err(failure) = fetch_all(&state, STALE_MS).await {
                tracing::warn!(?failure, "discover: refreshing topics failed");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::response::IntoResponse;
    use serde_json::json;
    use services::EventService;

    /// A model that remembers what it was asked and never answers.
    #[derive(Default)]
    struct Listener(std::sync::Mutex<Vec<String>>);

    impl agent::model::ModelClient for Listener {
        fn stream(
            &self,
            request: agent::model::ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<agent::model::ModelEvent, agent::model::ModelError>>
        {
            self.0.lock().unwrap().push(format!("{request:?}"));
            tokio::sync::mpsc::channel(1).1
        }
    }

    struct OneModel(Arc<Listener>);

    impl agent::providers::ModelProvider for OneModel {
        fn id(&self) -> &str {
            "stub"
        }
        fn name(&self) -> &str {
            "Stub"
        }
        fn models(&self) -> Vec<agent::providers::ModelInfo> {
            vec![agent::providers::ModelInfo {
                id: "stub".into(),
                name: "Stub".into(),
                efforts: Vec::new(),
                details: Default::default(),
            }]
        }
        fn client(&self, _: &str) -> Arc<dyn agent::model::ModelClient> {
            self.0.clone()
        }
    }

    async fn state() -> Arc<AppState> {
        with_model(Arc::default()).await
    }

    async fn with_model(listener: Arc<Listener>) -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let mut providers = agent::providers::Providers::new();
        providers.register(Arc::new(OneModel(listener)));
        Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(providers, events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        })
    }

    /// A SearXNG instance that answers news searches with two stories
    /// named after the query, and anything else with nothing.
    async fn instance() -> String {
        let app = Router::new().route(
            "/search",
            get(
                |axum::extract::RawQuery(query): axum::extract::RawQuery| async move {
                    let query = query.unwrap_or_default();
                    if !query.contains("categories=news") {
                        return Json(json!({ "results": [] }));
                    }
                    let topic = if query.contains("Rust") { "Rust" } else { "Other" };
                    Json(json!({ "results": [
                        { "url": format!("https://news.example/{topic}/1"), "title": format!("{topic} one"),
                          "content": "First story", "engine": "news", "thumbnail": "https://img.example/1.jpg" },
                        { "url": format!("https://news.example/{topic}/2"), "title": format!("{topic} two"),
                          "content": "", "engine": "news" }
                    ]}))
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    async fn use_instance(state: &Arc<AppState>, url: String) {
        let config = searxng::Config {
            url: Some(url),
            ..Default::default()
        };
        db::set_setting(
            &state.db,
            "searxng",
            &serde_json::to_string(&json!({ "url": config.url })).unwrap(),
        )
        .await
        .unwrap();
        state.agent.set_searxng(config);
    }

    fn named(name: &str) -> Json<AddDiscoverTopic> {
        Json(AddDiscoverTopic { name: name.into() })
    }

    #[tokio::test]
    async fn followed_topics_list_their_news_and_survive_without_an_instance() {
        let state = state().await;
        let Json(feed) = add_topic(State(state.clone()), named("  Rust   lang "))
            .await
            .unwrap();
        assert_eq!(feed.topics.len(), 1);
        assert_eq!(feed.topics[0].name, "Rust lang");
        assert!(feed.items.is_empty());
        let refused = refresh(State(state.clone())).await.err().unwrap();
        assert_eq!(refused.into_response().status(), StatusCode::CONFLICT);

        use_instance(&state, instance().await).await;
        let Json(feed) = refresh(State(state.clone())).await.unwrap();
        let titles: Vec<_> = feed.items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["Rust one", "Rust two"]);
        assert_eq!(
            feed.items[0].thumbnail.as_deref(),
            Some("https://img.example/1.jpg")
        );
        assert!(feed.topics[0].fetched_at.is_some());

        let Json(feed) = add_topic(State(state.clone()), named("Gardens"))
            .await
            .unwrap();
        assert_eq!(feed.items.len(), 4, "a new topic is fetched at once");
        let again = add_topic(State(state.clone()), named("gardens"))
            .await
            .err()
            .unwrap();
        assert_eq!(again.into_response().status(), StatusCode::CONFLICT);
        let blank = add_topic(State(state.clone()), named("   "))
            .await
            .err()
            .unwrap();
        assert_eq!(blank.into_response().status(), StatusCode::BAD_REQUEST);

        let gardens = feed
            .topics
            .iter()
            .find(|t| t.name == "Gardens")
            .unwrap()
            .id
            .clone();
        let Json(feed) = remove_topic(State(state.clone()), Path(gardens.clone()))
            .await
            .unwrap();
        assert_eq!(feed.items.len(), 2);
        let gone = remove_topic(State(state), Path(gardens))
            .await
            .err()
            .unwrap();
        assert_eq!(gone.into_response().status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn an_item_starts_a_chat_about_it() {
        let listener = Arc::<Listener>::default();
        let state = with_model(listener.clone()).await;
        use_instance(&state, instance().await).await;
        let Json(feed) = add_topic(State(state.clone()), named("Rust"))
            .await
            .unwrap();
        let first = feed.items[0].clone();
        let Json(session) = chat_about(
            State(state.clone()),
            Path(first.id.clone()),
            Some(Json(DiscoverChat {
                prompt: "Explain this story.".into(),
            })),
        )
        .await
        .unwrap();
        assert_eq!(session.kind, api_types::SessionKind::Chat);
        assert!(db::get_session(&state.db, &session.id)
            .await
            .unwrap()
            .is_some());
        let missing = chat_about(State(state), Path("nope".into()), None)
            .await
            .err()
            .unwrap();
        assert_eq!(missing.into_response().status(), StatusCode::NOT_FOUND);

        let row = db::discover::ItemRow {
            id: first.id,
            topic_id: first.topic_id,
            title: first.title,
            url: first.url,
            snippet: first.snippet,
            engine: first.engine,
            thumbnail: None,
        };
        assert_eq!(
            opening("", &row),
            "Tell me more about this.\n\nRust one\nhttps://news.example/Rust/1\n\nFirst story"
        );
    }
}
