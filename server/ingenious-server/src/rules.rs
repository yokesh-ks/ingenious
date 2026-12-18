//! Settings → Rules & Memory (PRD 2.0 §15): reads and writes the user's
//! global rules, personal preferences and each repository's own
//! `AGENTS.md`, their switches, and the memory controls. Sessions read the
//! files as they open, so a change applies from the next session.

use std::{path::Path as FsPath, sync::Arc};

use agent::user_rules::{UserRules, MAX_IMPACT_THRESHOLD, MAX_RETENTION_DAYS};
use api_types::{
    ImpactSettings, MemoryEntry, MemorySettings, ProjectRules, RuleText, RulesSettings,
    SaveMemoryEntry, SaveRule,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
    Json, Router,
};
use services::agent_memory::{self, MemoryError};

use crate::{projects::ApiFailure, state::AppState};

/// The most text one instructions file may hold.
const MAX_BYTES: usize = 256 * 1024;

/// How many recent repositories the page lists.
const PROJECTS_SHOWN: i64 = 50;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/settings/rules", get(read))
        .route("/api/settings/rules/global", put(save_global))
        .route("/api/settings/rules/preferences", put(save_preferences))
        .route("/api/settings/rules/projects/{id}", put(save_project))
        .route("/api/settings/memory", put(save_memory))
        .route("/api/settings/impact", put(save_impact))
        .route(
            "/api/settings/memory/entries",
            get(list_entries).post(add_entry),
        )
        .route(
            "/api/settings/memory/entries/{id}",
            put(edit_entry).delete(delete_entry),
        )
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

fn failure(err: impl std::fmt::Display) -> ApiFailure {
    tracing::error!(error = %err, "rules and memory");
    ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, err.to_string())
}

/// The folder sessions read the user's rules from; the app-data folder when
/// the agent was built without one.
pub(crate) fn rules(state: &AppState) -> UserRules {
    state
        .agent
        .user_rules()
        .cloned()
        .unwrap_or_else(|| UserRules::new(utils::data_dir()))
}

fn checked(text: &str) -> Result<(), ApiFailure> {
    if text.len() > MAX_BYTES {
        return Err(ApiFailure::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("instructions may hold at most {} KB", MAX_BYTES / 1024),
        ));
    }
    Ok(())
}

fn project_file(root: &str) -> std::path::PathBuf {
    FsPath::new(root).join(agent::instructions::FILE_NAME)
}

async fn settings(state: &AppState) -> ApiResult<RulesSettings> {
    let rules = rules(state);
    let config = rules.config();
    let rows = db::recent_projects(&state.db, PROJECTS_SHOWN)
        .await
        .map_err(failure)?;
    let projects = rows
        .into_iter()
        .map(|row| {
            let file = project_file(&row.path);
            ProjectRules {
                text: std::fs::read_to_string(&file).unwrap_or_default(),
                enabled: rules.project_enabled(FsPath::new(&row.path)),
                path: file.to_string_lossy().into_owned(),
                project_id: row.id,
                name: row.name,
            }
        })
        .collect();
    Ok(Json(RulesSettings {
        global: RuleText {
            text: rules.global(),
            enabled: config.global_enabled,
            path: rules.global_path().to_string_lossy().into_owned(),
        },
        preferences: RuleText {
            text: rules.preferences(),
            enabled: config.preferences_enabled,
            path: rules.preferences_path().to_string_lossy().into_owned(),
        },
        projects,
        memory: MemorySettings {
            nudges: config.memory_nudges,
            retention_days: config.memory_retention_days,
        },
        impact: ImpactSettings {
            threshold: config.impact_threshold,
        },
    }))
}

/// `GET /api/settings/rules`.
async fn read(State(state): State<Arc<AppState>>) -> ApiResult<RulesSettings> {
    settings(&state).await
}

/// `PUT /api/settings/rules/global`.
async fn save_global(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveRule>,
) -> ApiResult<RulesSettings> {
    checked(&body.text)?;
    let rules = rules(&state);
    rules.set_global(&body.text).map_err(failure)?;
    let mut config = rules.config();
    config.global_enabled = body.enabled;
    rules.save_config(&config).map_err(failure)?;
    settings(&state).await
}

/// `PUT /api/settings/rules/preferences`.
async fn save_preferences(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveRule>,
) -> ApiResult<RulesSettings> {
    checked(&body.text)?;
    let rules = rules(&state);
    rules.set_preferences(&body.text).map_err(failure)?;
    let mut config = rules.config();
    config.preferences_enabled = body.enabled;
    rules.save_config(&config).map_err(failure)?;
    settings(&state).await
}

/// `PUT /api/settings/rules/projects/{id}`: writes the repository's own
/// `AGENTS.md`, unless it has none and the text is empty, and switches it.
async fn save_project(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveRule>,
) -> ApiResult<RulesSettings> {
    checked(&body.text)?;
    let project = db::get_project(&state.db, &id)
        .await
        .map_err(failure)?
        .ok_or_else(|| ApiFailure::new(StatusCode::NOT_FOUND, format!("no project {id}")))?;
    let file = project_file(&project.path);
    let current = std::fs::read_to_string(&file).ok();
    if current.as_deref() != Some(body.text.as_str())
        && (current.is_some() || !body.text.is_empty())
    {
        std::fs::write(&file, &body.text).map_err(failure)?;
    }
    rules(&state)
        .set_project_enabled(FsPath::new(&project.path), body.enabled)
        .map_err(failure)?;
    settings(&state).await
}

/// `PUT /api/settings/memory`.
async fn save_memory(
    State(state): State<Arc<AppState>>,
    Json(body): Json<MemorySettings>,
) -> ApiResult<RulesSettings> {
    if !(1..=MAX_RETENTION_DAYS).contains(&body.retention_days) {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("memory is kept for 1 to {MAX_RETENTION_DAYS} days"),
        ));
    }
    let rules = rules(&state);
    let mut config = rules.config();
    config.memory_nudges = body.nudges;
    config.memory_retention_days = body.retention_days;
    rules.save_config(&config).map_err(failure)?;
    settings(&state).await
}

/// `PUT /api/settings/impact`.
async fn save_impact(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ImpactSettings>,
) -> ApiResult<RulesSettings> {
    if body.threshold > MAX_IMPACT_THRESHOLD {
        return Err(
            ApiFailure::new(StatusCode::BAD_REQUEST, "the impact threshold is too high")
                .code("impact_threshold_too_high")
                .param("limit", MAX_IMPACT_THRESHOLD.to_string()),
        );
    }
    let rules = rules(&state);
    let mut config = rules.config();
    config.impact_threshold = body.threshold;
    rules.save_config(&config).map_err(failure)?;
    settings(&state).await
}

impl From<MemoryError> for ApiFailure {
    fn from(err: MemoryError) -> Self {
        match err {
            MemoryError::NotFound => ApiFailure::new(StatusCode::NOT_FOUND, err.to_string()),
            MemoryError::Empty => {
                ApiFailure::new(StatusCode::BAD_REQUEST, err.to_string()).code("memory_empty")
            }
            MemoryError::TooLong => ApiFailure::new(StatusCode::PAYLOAD_TOO_LARGE, err.to_string())
                .code("memory_too_long")
                .param("limit", agent_memory::MAX_TEXT.to_string()),
            MemoryError::Db(e) => failure(e),
        }
    }
}

/// `GET /api/settings/memory/entries`: what the agent keeps (#508), newest
/// first, after dropping what is past the retention.
async fn list_entries(State(state): State<Arc<AppState>>) -> ApiResult<Vec<MemoryEntry>> {
    let days = rules(&state).config().memory_retention_days;
    let now = services::projects::now_ms();
    Ok(Json(agent_memory::list(&state.db, days, now).await?))
}

/// `POST /api/settings/memory/entries`: an entry the user adds.
async fn add_entry(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveMemoryEntry>,
) -> ApiResult<MemoryEntry> {
    let now = services::projects::now_ms();
    Ok(Json(
        agent_memory::save(&state.db, &body.text, None, now).await?,
    ))
}

async fn edit_entry(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveMemoryEntry>,
) -> ApiResult<MemoryEntry> {
    let now = services::projects::now_ms();
    Ok(Json(
        agent_memory::update(&state.db, &id, &body.text, now).await?,
    ))
}

async fn delete_entry(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    agent_memory::delete(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedules::tests::Done;
    use agent::Agent;
    use serde_json::{json, Value};
    use services::EventService;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp() -> std::path::PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ingenious-rules-api-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    async fn serve(rules_dir: &FsPath) -> (Arc<AppState>, String) {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(Done), events.clone()).with_user_rules(rules_dir),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = router().with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (state, format!("http://{addr}/api/settings"))
    }

    async fn put(url: String, body: Value) -> (u16, Value) {
        let res = reqwest::Client::new()
            .put(url)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = res.status().as_u16();
        (status, res.json().await.unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn rules_are_written_to_their_files_and_switched() {
        let dir = temp();
        let repo = temp();
        let (state, base) = serve(&dir).await;
        let id = db::upsert_project(&state.db, repo.to_str().unwrap(), "Shop", 1)
            .await
            .unwrap()
            .id;

        let page: Value = reqwest::get(format!("{base}/rules"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(page["global"]["text"], "");
        assert_eq!(page["global"]["enabled"], true);
        assert_eq!(page["projects"][0]["name"], "Shop");
        assert_eq!(page["memory"]["retention_days"], 90);

        let (ok, page) = put(
            format!("{base}/rules/global"),
            json!({"text": "Use British spelling.", "enabled": false}),
        )
        .await;
        assert_eq!(ok, 200);
        assert_eq!(page["global"]["enabled"], false);
        assert_eq!(
            std::fs::read_to_string(dir.join("AGENTS.md")).unwrap(),
            "Use British spelling."
        );

        let (_, page) = put(
            format!("{base}/rules/preferences"),
            json!({"text": "Small commits.", "enabled": true}),
        )
        .await;
        assert_eq!(page["preferences"]["text"], "Small commits.");

        // An empty text does not create a file the repository never had.
        let (_, page) = put(
            format!("{base}/rules/projects/{id}"),
            json!({"text": "", "enabled": false}),
        )
        .await;
        assert!(!repo.join("AGENTS.md").exists());
        assert_eq!(page["projects"][0]["enabled"], false);
        let (_, _) = put(
            format!("{base}/rules/projects/{id}"),
            json!({"text": "Run the tests.", "enabled": true}),
        )
        .await;
        assert_eq!(
            std::fs::read_to_string(repo.join("AGENTS.md")).unwrap(),
            "Run the tests."
        );
        let (missing, _) = put(
            format!("{base}/rules/projects/nope"),
            json!({"text": "", "enabled": true}),
        )
        .await;
        assert_eq!(missing, 404);

        let (bad, _) = put(
            format!("{base}/memory"),
            json!({"nudges": false, "retention_days": 0}),
        )
        .await;
        assert_eq!(bad, 400);
        let (_, page) = put(
            format!("{base}/memory"),
            json!({"nudges": false, "retention_days": 30}),
        )
        .await;
        assert_eq!(
            page["memory"],
            json!({"nudges": false, "retention_days": 30})
        );
        assert_eq!(page["impact"]["threshold"], 10);
        let (high, _) = put(format!("{base}/impact"), json!({"threshold": 10_001})).await;
        assert_eq!(high, 400);
        let (_, page) = put(format!("{base}/impact"), json!({"threshold": 0})).await;
        assert_eq!(page["impact"], json!({"threshold": 0}));
        assert_eq!(rules(&state).config().impact_threshold, 0);

        let (big, _) = put(
            format!("{base}/rules/global"),
            json!({"text": "x".repeat(MAX_BYTES + 1), "enabled": true}),
        )
        .await;
        assert_eq!(big, 413);
    }

    #[tokio::test]
    async fn memory_entries_are_listed_edited_and_deleted() {
        let dir = temp();
        let (state, base) = serve(&dir).await;
        let client = reqwest::Client::new();
        let entries = format!("{base}/memory/entries");
        agent_memory::save(
            &state.db,
            "Prefers pnpm",
            Some("s1"),
            services::projects::now_ms(),
        )
        .await
        .unwrap();
        let added: Value = client
            .post(&entries)
            .json(&json!({"text": "Uses tabs"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(added["session_id"], Value::Null);
        let id = added["id"].as_str().unwrap().to_string();

        let list: Vec<Value> = reqwest::get(&entries).await.unwrap().json().await.unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0]["text"], "Uses tabs");
        assert_eq!(list[1]["session_id"], "s1");

        let (ok, edited) = put(format!("{entries}/{id}"), json!({"text": "Uses spaces"})).await;
        assert_eq!(ok, 200);
        assert_eq!(edited["text"], "Uses spaces");
        let (empty, refused) = put(format!("{entries}/{id}"), json!({"text": " "})).await;
        assert_eq!(empty, 400);
        assert_eq!(refused["code"], "memory_empty");
        let (missing, _) = put(format!("{entries}/nope"), json!({"text": "a"})).await;
        assert_eq!(missing, 404);

        let gone = client
            .delete(format!("{entries}/{id}"))
            .send()
            .await
            .unwrap();
        assert_eq!(gone.status(), 204);
        let list: Vec<Value> = reqwest::get(&entries).await.unwrap().json().await.unwrap();
        assert_eq!(list.len(), 1);
    }
}
