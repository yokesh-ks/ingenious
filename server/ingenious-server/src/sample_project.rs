//! The sample project (PRD 2.0 §19, #613): a small repository a new user
//! can make from the first-run checklist to try chat and a work session.
//!
//! - `GET /api/onboarding/sample-project` is the sample project, or `null`
//! - `POST /api/onboarding/sample-project` with `{ "parent" }` makes it in
//!   a new `ingenious-sample` folder there and opens it as a project
//! - `DELETE /api/onboarding/sample-project/{id}` forgets it and deletes
//!   its folder, only when the folder is marked as the sample

use std::path::{Path, PathBuf};
use std::sync::Arc;

use api_types::{CreateSampleProject, Project};
use axum::{
    extract::{Path as UrlPath, State},
    http::StatusCode,
    routing::{delete, get},
    Json, Router,
};

use crate::{projects::ApiFailure, state::AppState};

/// The file that marks a folder as the sample project.
pub const MARKER: &str = ".ingenious-sample";
/// The folder name the sample project gets, numbered when taken.
pub const FOLDER: &str = "ingenious-sample";

/// The sample project's files, as `(path, contents)`.
const FILES: [(&str, &str); 5] = [
    ("README.md", include_str!("../sample/README.md")),
    ("todo.py", include_str!("../sample/todo.py")),
    ("test_todo.py", include_str!("../sample/test_todo.py")),
    (".gitignore", include_str!("../sample/gitignore")),
    (
        MARKER,
        "This folder is the Ingenious sample project. Ingenious may delete it when asked.\n",
    ),
];

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/onboarding/sample-project", get(current).post(create))
        .route("/onboarding/sample-project/{id}", delete(remove))
}

fn bad_request(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text.into())
}

/// True when `dir` is marked as the sample project.
pub fn is_sample(dir: &Path) -> bool {
    dir.join(MARKER).is_file()
}

/// A free folder for the sample in `parent`: `ingenious-sample`, then
/// `ingenious-sample-2` and on.
fn free_folder(parent: &Path) -> Option<PathBuf> {
    (1..=50)
        .map(|n| {
            if n == 1 {
                parent.join(FOLDER)
            } else {
                parent.join(format!("{FOLDER}-{n}"))
            }
        })
        .find(|path| !path.exists())
}

/// Writes the sample's files into `dir` and makes it a repository with one
/// commit, so sessions can branch from it.
pub fn write_sample(dir: &Path) -> Result<(), String> {
    std::fs::create_dir(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    for (path, text) in FILES {
        std::fs::write(dir.join(path), text).map_err(|e| format!("cannot write {path}: {e}"))?;
    }
    git::init(dir)?;
    let git = |args: &[&str]| -> Result<(), String> {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            // The sample's first commit is the app's, whatever identity the
            // user has set up.
            .args([
                "-c",
                "user.name=Ingenious",
                "-c",
                "user.email=sample@ingenious.invalid",
            ])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    };
    git(&["add", "--all"])?;
    git(&[
        "commit",
        "--quiet",
        "-m",
        "Start the Ingenious sample project",
    ])
}

async fn current(State(state): State<Arc<AppState>>) -> Result<Json<Option<Project>>, ApiFailure> {
    let projects = services::projects::all_projects(&state.db).await?;
    Ok(Json(
        projects
            .into_iter()
            .find(|p| !p.missing && is_sample(Path::new(&p.path))),
    ))
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateSampleProject>,
) -> Result<(StatusCode, Json<Project>), ApiFailure> {
    let parent = PathBuf::from(body.parent.trim());
    if !parent.is_absolute() {
        return Err(bad_request("choose a folder by its full path"));
    }
    if !parent.is_dir() {
        return Err(bad_request(format!("{} is not a folder", parent.display())));
    }
    let dir = free_folder(&parent)
        .ok_or_else(|| bad_request("that folder already has too many sample projects"))?;
    let made = dir.clone();
    tokio::task::spawn_blocking(move || write_sample(&made))
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
        .map_err(|why| {
            // Leave nothing half made behind.
            if is_sample(&dir) {
                let _ = std::fs::remove_dir_all(&dir);
            }
            ApiFailure::internal(format!("the sample project could not be made: {why}"))
        })?;
    let project = services::projects::open_project(&state.db, &dir.to_string_lossy()).await?;
    Ok((StatusCode::CREATED, Json(project)))
}

async fn remove(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<StatusCode, ApiFailure> {
    let project = services::projects::get_project(&state.db, &id).await?;
    let dir = PathBuf::from(&project.path);
    if !project.missing && !is_sample(&dir) {
        return Err(bad_request(
            "only the sample project can be deleted from here; this folder is not marked as one",
        ));
    }
    services::projects::delete_project(&state.db, &id).await?;
    if is_sample(&dir) {
        tokio::task::spawn_blocking(move || std::fs::remove_dir_all(&dir))
            .await
            .map_err(|e| ApiFailure::internal(e.to_string()))?
            .map_err(|e| ApiFailure::internal(format!("the folder could not be deleted: {e}")))?;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{body::Body, http::Request};
    use serde_json::{json, Value};
    use services::EventService;
    use tower::ServiceExt;

    async fn call(
        app: &Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
            .unwrap();
        let res = app.clone().oneshot(request).await.unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn the_sample_is_made_in_a_chosen_folder_found_and_deleted() {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());
        let parent = std::env::temp_dir().join(format!("ig-sample-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(&parent).unwrap();

        let (_, none) = call(&app, "GET", "/api/onboarding/sample-project", None).await;
        assert!(none.is_null());
        let (status, _) = call(
            &app,
            "POST",
            "/api/onboarding/sample-project",
            Some(json!({ "parent": "relative/path" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        let body = json!({ "parent": parent.to_string_lossy() });
        let (status, made) = call(
            &app,
            "POST",
            "/api/onboarding/sample-project",
            Some(body.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        let dir = parent.join(FOLDER);
        assert_eq!(made["name"], FOLDER);
        assert!(dir.join("todo.py").is_file() && dir.join(".gitignore").is_file());
        assert!(git::is_commit(&dir, "HEAD"));
        assert!(
            git::changes(&dir).unwrap().is_empty(),
            "every file is committed"
        );
        let (_, found) = call(&app, "GET", "/api/onboarding/sample-project", None).await;
        assert_eq!(found["id"], made["id"]);

        // A second one gets the next folder name.
        let (_, second) = call(&app, "POST", "/api/onboarding/sample-project", Some(body)).await;
        assert_eq!(second["name"], format!("{FOLDER}-2"));

        // An ordinary project is never deleted from here.
        let plain = parent.join("plain");
        std::fs::create_dir_all(&plain).unwrap();
        git::init(&plain).unwrap();
        let other = services::projects::open_project(&state.db, &plain.to_string_lossy())
            .await
            .unwrap();
        let (status, _) = call(
            &app,
            "DELETE",
            &format!("/api/onboarding/sample-project/{}", other.id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(plain.is_dir());

        let id = made["id"].as_str().unwrap();
        let (status, _) = call(
            &app,
            "DELETE",
            &format!("/api/onboarding/sample-project/{id}"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(!dir.exists());
        assert!(services::projects::get_project(&state.db, id)
            .await
            .is_err());
        std::fs::remove_dir_all(parent).ok();
    }
}
