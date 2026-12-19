//! HTTP API for the read-only viewers in a session's workbench (PRD 2.0
//! §8.4, issue #512): `.env` files with hidden values, SQLite and Postgres
//! tables, and the running containers. None of these routes writes.

use std::path::PathBuf;
use std::sync::Arc;

use api_types::{
    ContainerStatus, DbRows, DbTable, EnvFile, EnvValue, InspectTargets, PostgresRequest,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use services::inspect::{self, InspectError};

use crate::projects::{folder_root, ApiFailure, SESSION};
use crate::state::AppState;

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/sessions/{id}/inspect", get(targets))
        .route("/sessions/{id}/inspect/env", get(env_file))
        .route("/sessions/{id}/inspect/env/value", get(env_value))
        .route("/sessions/{id}/inspect/sqlite", get(sqlite_tables))
        .route("/sessions/{id}/inspect/sqlite/rows", get(sqlite_rows))
        .route("/sessions/{id}/inspect/postgres", post(postgres))
        .route("/sessions/{id}/inspect/containers", get(containers))
}

impl From<InspectError> for ApiFailure {
    fn from(err: InspectError) -> Self {
        let message = err.to_string();
        match err {
            InspectError::Invalid(_) => ApiFailure::new(StatusCode::BAD_REQUEST, message),
            InspectError::NotFound => {
                ApiFailure::new(StatusCode::NOT_FOUND, message).code("inspect_not_found")
            }
            InspectError::PsqlMissing => {
                ApiFailure::new(StatusCode::SERVICE_UNAVAILABLE, message).code("psql_missing")
            }
            InspectError::Postgres(_) | InspectError::Database(_) => {
                ApiFailure::new(StatusCode::BAD_GATEWAY, message)
            }
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct FileQuery {
    pub file: String,
}

#[derive(Debug, Deserialize)]
pub struct ValueQuery {
    pub file: String,
    pub key: String,
}

#[derive(Debug, Deserialize)]
pub struct RowsQuery {
    pub file: String,
    pub table: String,
    #[serde(default)]
    pub offset: u32,
}

async fn root(state: &AppState, id: &str) -> Result<PathBuf, ApiFailure> {
    Ok(PathBuf::from(folder_root::<SESSION>(state, id).await?))
}

async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, InspectError> + Send + 'static,
) -> Result<T, ApiFailure> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
        .map_err(ApiFailure::from)
}

/// `GET /sessions/{id}/inspect`: the `.env` files and SQLite databases in
/// the session's folder.
async fn targets(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<InspectTargets> {
    let root = root(&state, &id).await?;
    blocking(move || Ok(inspect::targets(&root)))
        .await
        .map(Json)
}

/// `GET …/inspect/env?file=`: a `.env` file's keys, values hidden.
async fn env_file(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> ApiResult<EnvFile> {
    let root = root(&state, &id).await?;
    blocking(move || inspect::env_file(&root, &query.file))
        .await
        .map(Json)
}

/// `GET …/inspect/env/value?file=&key=`: one value, shown on request.
async fn env_value(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<ValueQuery>,
) -> ApiResult<EnvValue> {
    let root = root(&state, &id).await?;
    blocking(move || inspect::env_value(&root, &query.file, &query.key))
        .await
        .map(Json)
}

/// `GET …/inspect/sqlite?file=`: a SQLite database's tables and views.
async fn sqlite_tables(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> ApiResult<Vec<DbTable>> {
    let root = root(&state, &id).await?;
    Ok(Json(inspect::sqlite_tables(&root, &query.file).await?))
}

/// `GET …/inspect/sqlite/rows?file=&table=&offset=`: a page of rows.
async fn sqlite_rows(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<RowsQuery>,
) -> ApiResult<DbRows> {
    let root = root(&state, &id).await?;
    Ok(Json(
        inspect::sqlite_rows(&root, &query.file, &query.table, query.offset).await?,
    ))
}

#[derive(Debug, serde::Serialize)]
#[serde(untagged)]
enum PostgresAnswer {
    Tables(Vec<DbTable>),
    Rows(DbRows),
}

/// `POST …/inspect/postgres`: with no table, the database's tables; with
/// one, a page of its rows. The connection is read-only.
async fn postgres(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<PostgresRequest>,
) -> Result<Json<PostgresAnswer>, ApiFailure> {
    root(&state, &id).await?;
    let answer = match request.table.as_deref() {
        None => PostgresAnswer::Tables(inspect::postgres_tables(&request.url).await?),
        Some(table) => {
            PostgresAnswer::Rows(inspect::postgres_rows(&request.url, table, request.offset).await?)
        }
    };
    Ok(Json(answer))
}

/// `GET …/inspect/containers`: the running containers, when Docker answers.
async fn containers(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<ContainerStatus> {
    root(&state, &id).await?;
    Ok(Json(inspect::containers().await))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::response::IntoResponse;
    use services::EventService;

    #[tokio::test]
    async fn a_sessions_env_files_are_listed_hidden_and_revealed() {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let dir = std::env::temp_dir().join(format!("ig-inspect-route-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".env"), "TOKEN=abc123\n").unwrap();
        let project = db::upsert_project(&state.db, &dir.to_string_lossy(), "p", 1)
            .await
            .unwrap();
        let session = db::create_session_with(&state.db, &project.id, "Look", 1, None)
            .await
            .unwrap();

        let Json(found) = targets(State(state.clone()), Path(session.id.clone()))
            .await
            .unwrap();
        assert_eq!(found.env_files, [".env"]);
        let Json(file) = env_file(
            State(state.clone()),
            Path(session.id.clone()),
            Query(FileQuery {
                file: ".env".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(
            (file.entries[0].key.as_str(), file.entries[0].length),
            ("TOKEN", 6)
        );
        let Json(value) = env_value(
            State(state.clone()),
            Path(session.id.clone()),
            Query(ValueQuery {
                file: ".env".into(),
                key: "TOKEN".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(value.value, "abc123");

        let outside = env_file(
            State(state.clone()),
            Path(session.id.clone()),
            Query(FileQuery {
                file: "../etc/.env".into(),
            }),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(outside.into_response().status(), StatusCode::NOT_FOUND);
        let bad_url = postgres(
            State(state.clone()),
            Path(session.id.clone()),
            Json(PostgresRequest {
                url: "mysql://nope".into(),
                table: None,
                offset: 0,
            }),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(bad_url.into_response().status(), StatusCode::BAD_REQUEST);
        let missing = targets(State(state), Path("missing".into()))
            .await
            .err()
            .unwrap();
        assert_eq!(missing.into_response().status(), StatusCode::NOT_FOUND);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
