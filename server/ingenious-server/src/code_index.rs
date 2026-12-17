//! HTTP API for a repository's code index (PRD 2.0 §8.4, #509): what it
//! holds, symbol lookup and the files that import a file. Each read brings
//! the index up to date first.

use std::sync::Arc;

use api_types::{CodeDependent, CodeIndexStatus, CodeSymbol};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use services::code_index::{self, IndexError};

use crate::projects::{folder_root, ApiFailure};
use crate::state::AppState;

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/projects/{id}/code-index", get(status))
        .route("/projects/{id}/code-index/symbols", get(symbols))
        .route("/projects/{id}/code-index/dependents", get(dependents))
}

fn failure(err: IndexError) -> ApiFailure {
    ApiFailure::internal(err.to_string())
}

fn count(n: impl TryInto<u32>) -> u32 {
    n.try_into().unwrap_or(u32::MAX)
}

/// Brings the project's index up to date.
async fn refresh(state: &AppState, id: &str) -> Result<code_index::Refreshed, ApiFailure> {
    let root = folder_root::<false>(state, id).await?;
    code_index::refresh(&state.db, id, std::path::Path::new(&root))
        .await
        .map_err(failure)
}

async fn status(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<CodeIndexStatus> {
    let done = refresh(&state, &id).await?;
    let (files, symbols, imports) = db::code_index::counts(&state.db, &id)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(CodeIndexStatus {
        files: count(files),
        symbols: count(symbols),
        imports: count(imports),
        changed: count(done.changed),
        removed: count(done.removed),
    }))
}

#[derive(Deserialize)]
struct SymbolQuery {
    q: String,
    limit: Option<i64>,
}

async fn symbols(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<SymbolQuery>,
) -> ApiResult<Vec<CodeSymbol>> {
    if query.q.trim().is_empty() {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "give a symbol name to look up",
        ));
    }
    refresh(&state, &id).await?;
    let limit = query.limit.unwrap_or(50).clamp(1, 500);
    let found = code_index::symbols(&state.db, &id, &query.q, limit)
        .await
        .map_err(failure)?;
    Ok(Json(
        found
            .into_iter()
            .map(|(row, language)| CodeSymbol {
                name: row.name,
                kind: row.kind,
                path: row.path,
                line: count(row.line),
                language,
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
struct DependentsQuery {
    path: String,
}

async fn dependents(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<DependentsQuery>,
) -> ApiResult<Vec<CodeDependent>> {
    refresh(&state, &id).await?;
    let path = query.path.trim().trim_start_matches("./");
    let rows = db::code_index::dependents(&state.db, &id, path)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(
        rows.into_iter()
            .map(|row| CodeDependent {
                path: row.path,
                line: count(row.line),
                target: row.target,
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use services::EventService;

    async fn state() -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        })
    }

    #[tokio::test]
    async fn symbols_and_dependents_are_answered_and_follow_changes() {
        let state = state().await;
        let dir = std::env::temp_dir().join(format!(
            "ig-code-index-{}-{}",
            std::process::id(),
            services::projects::now_ms()
        ));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        assert!(std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&dir)
            .status()
            .unwrap()
            .success());
        std::fs::write(dir.join("src/lib.rs"), "mod store;\npub fn start() {}\n").unwrap();
        std::fs::write(
            dir.join("src/store.rs"),
            "use crate::start;\npub struct Store;\n",
        )
        .unwrap();
        let project = services::projects::open_project(&state.db, dir.to_str().unwrap())
            .await
            .unwrap();
        let id = project.id.clone();

        let Json(first) = status(State(state.clone()), Path(id.clone()))
            .await
            .unwrap();
        assert_eq!((first.files, first.changed), (2, 2));
        let Json(found) = symbols(
            State(state.clone()),
            Path(id.clone()),
            Query(SymbolQuery {
                q: "Sto".into(),
                limit: None,
            }),
        )
        .await
        .unwrap();
        // Store, then the module store, whose case differs.
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].path.as_str(), found[0].line), ("src/store.rs", 2));
        assert_eq!(
            (found[1].name.as_str(), found[1].kind.as_str()),
            ("store", "module")
        );
        let Json(users) = dependents(
            State(state.clone()),
            Path(id.clone()),
            Query(DependentsQuery {
                path: "src/lib.rs".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(users.len(), 1);
        assert_eq!(users[0].path, "src/store.rs");

        // A changed file is read again; the others are not.
        std::fs::write(
            dir.join("src/store.rs"),
            "pub struct Store;\npub fn reset() {}\n",
        )
        .unwrap();
        let Json(again) = status(State(state.clone()), Path(id.clone()))
            .await
            .unwrap();
        assert_eq!((again.changed, again.removed), (1, 0));
        let Json(users) = dependents(
            State(state.clone()),
            Path(id.clone()),
            Query(DependentsQuery {
                path: "src/lib.rs".into(),
            }),
        )
        .await
        .unwrap();
        assert!(users.is_empty());
        std::fs::remove_file(dir.join("src/store.rs")).unwrap();
        let Json(after) = status(State(state.clone()), Path(id.clone()))
            .await
            .unwrap();
        assert_eq!((after.files, after.removed), (1, 1));

        let blank = symbols(
            State(state),
            Path(id),
            Query(SymbolQuery {
                q: " ".into(),
                limit: None,
            }),
        )
        .await;
        assert!(blank.is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
