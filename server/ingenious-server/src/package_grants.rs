//! Installed packages and the permissions the user grants them (PRD 2.0
//! §4.1, §5 Policy, §15 Settings → Extensions): the list with each
//! permission's answer, the answer itself, which can be taken back, the
//! switch that turns a package on or off, and uninstalling. Each change
//! reloads the plugins, so a plugin package (#525) starts or stops at once.

use std::sync::Arc;

use api_types::{EnableRequest, GrantRequest, InstalledPackage, PackageList};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post, put},
    Json, Router,
};
use services::{
    packages::{self, installed_dir, PackageError},
    projects::now_ms,
};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/packages", get(list))
        .route("/packages/{id}", delete(uninstall))
        .route("/packages/{id}/enabled", put(enable))
        .route(
            "/packages/{id}/permissions/{permission}",
            post(answer).delete(revoke),
        )
}

impl From<PackageError> for ApiFailure {
    fn from(err: PackageError) -> Self {
        let status = match &err {
            PackageError::NotInstalled(_) => StatusCode::NOT_FOUND,
            PackageError::NotAsked { .. } => StatusCode::BAD_REQUEST,
            PackageError::Needed { .. } => StatusCode::CONFLICT,
            PackageError::Read(_) | PackageError::Db(_) => {
                tracing::error!(error = %err, "package grants");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiFailure::new(status, err.to_string())
    }
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<PackageList> {
    Ok(Json(packages::list(&state.db, &installed_dir()).await?))
}

async fn answer(
    State(state): State<Arc<AppState>>,
    Path((id, permission)): Path<(String, String)>,
    Json(body): Json<GrantRequest>,
) -> ApiResult<InstalledPackage> {
    let answered = packages::answer(
        &state.db,
        &installed_dir(),
        &id,
        &permission,
        body.granted,
        now_ms(),
    )
    .await?;
    crate::extensions::load_plugins(&state).await;
    Ok(Json(answered))
}

async fn revoke(
    State(state): State<Arc<AppState>>,
    Path((id, permission)): Path<(String, String)>,
) -> ApiResult<InstalledPackage> {
    let revoked = packages::revoke(&state.db, &installed_dir(), &id, &permission).await?;
    crate::extensions::load_plugins(&state).await;
    Ok(Json(revoked))
}

async fn enable(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<EnableRequest>,
) -> ApiResult<InstalledPackage> {
    let package =
        packages::set_enabled(&state.db, &installed_dir(), &id, body.enabled, now_ms()).await?;
    crate::extensions::load_plugins(&state).await;
    Ok(Json(package))
}

async fn uninstall(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<PackageList> {
    let list = packages::uninstall(&state.db, &installed_dir(), &id).await?;
    crate::extensions::load_plugins(&state).await;
    Ok(Json(list))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{json, Value};

    use crate::schedules::tests::{send, state_with};

    async fn serve() -> String {
        serve_with().await.0
    }

    async fn serve_with() -> (String, sqlx::SqlitePool) {
        let state = state_with(std::sync::Arc::new(crate::schedules::tests::Done)).await;
        let db = state.db.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = axum::Router::new()
            .nest("/api", super::router())
            .with_state(state);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api"), db)
    }

    /// Installs a package asking for `network` and `fs.read`, as a folder
    /// with its manifest.
    fn install(id: &str) {
        let dir = services::packages::installed_dir().join(id);
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = json!({
            "name": "@ingenious/fetcher",
            "id": id,
            "version": "1.0.0",
            "description": "Fetches pages",
            "author": "Ingenious",
            "license": "Apache-2.0",
            "capabilities": ["tool"],
            "permissions": ["network", "fs.read"],
            "dependencies": {},
            "entrypoints": { "main": "src/lib.rs" },
            "compatibility": { "ingenious": ">=2.0.0, <3.0.0" },
            "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
        });
        std::fs::write(dir.join("ingenious.package.json"), manifest.to_string()).unwrap();
    }

    fn states(package: &Value) -> Vec<(String, String)> {
        package["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p["name"].as_str().unwrap().to_owned(),
                    p["state"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn a_package_loads_only_once_every_permission_is_granted() {
        crate::test_support::chat_data_dir();
        let id = "dev.test.grants";
        install(id);
        let api = serve().await;
        let get = |url: String| async move { send(reqwest::Method::GET, &url, Value::Null).await };

        let (status, list) = get(format!("{api}/packages")).await;
        assert_eq!(status, StatusCode::OK, "{list}");
        let package = list["packages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap()
            .clone();
        assert_eq!(package["loaded"], false);
        assert_eq!(
            states(&package),
            vec![
                ("network".into(), "asked".into()),
                ("fs.read".into(), "asked".into())
            ]
        );

        let url = |perm: &str| format!("{api}/packages/{id}/permissions/{perm}");
        let (_, package) = send(
            reqwest::Method::POST,
            &url("network"),
            json!({ "granted": true }),
        )
        .await;
        assert_eq!(package["loaded"], false);
        // A denial keeps the package unloaded.
        let (_, package) = send(
            reqwest::Method::POST,
            &url("fs.read"),
            json!({ "granted": false }),
        )
        .await;
        assert_eq!(package["loaded"], false);
        assert_eq!(states(&package)[1].1, "denied");
        let (_, package) = send(
            reqwest::Method::POST,
            &url("fs.read"),
            json!({ "granted": true }),
        )
        .await;
        assert_eq!(package["loaded"], true);

        // Taking a grant back makes it ask again.
        let (status, package) = send(reqwest::Method::DELETE, &url("network"), Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(package["loaded"], false);
        assert_eq!(states(&package)[0].1, "asked");

        let (status, body) = send(
            reqwest::Method::POST,
            &url("shell"),
            json!({ "granted": true }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().contains("does not ask for"));
        let (status, _) = send(
            reqwest::Method::POST,
            &format!("{api}/packages/dev.test.none/permissions/network"),
            json!({ "granted": true }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    /// Records `id` in the lockfile, as `ingenious install` does.
    fn lock(id: &str) {
        let path = services::packages::installed_dir().join(packages::LOCK_FILE);
        let mut locked = std::fs::read_to_string(&path)
            .map(|text| packages::Lockfile::parse(&text).unwrap())
            .unwrap_or_default();
        locked.packages.retain(|p| p.id != id);
        locked.packages.push(packages::LockedPackage {
            id: id.to_owned(),
            version: semver::Version::new(1, 0, 0),
            integrity: "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=".into(),
        });
        std::fs::write(&path, locked.to_text()).unwrap();
    }

    #[tokio::test]
    async fn a_package_can_be_switched_off_and_uninstalled() {
        crate::test_support::chat_data_dir();
        let id = "dev.test.switch";
        install(id);
        lock(id);
        let (api, db) = serve_with().await;
        for perm in ["network", "fs.read"] {
            send(
                reqwest::Method::POST,
                &format!("{api}/packages/{id}/permissions/{perm}"),
                json!({ "granted": true }),
            )
            .await;
        }
        let loadable = |db: &sqlx::SqlitePool| {
            let db = db.clone();
            async move {
                services::packages::loadable(&db, &services::packages::installed_dir())
                    .await
                    .unwrap()
                    .into_iter()
                    .any(|p| p.id == "dev.test.switch")
            }
        };
        assert!(loadable(&db).await);

        // Switching it off stops it loading at once and keeps its answers.
        let (status, package) = send(
            reqwest::Method::PUT,
            &format!("{api}/packages/{id}/enabled"),
            json!({ "enabled": false }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{package}");
        assert_eq!(package["enabled"], false);
        assert_eq!(package["loaded"], false);
        assert_eq!(states(&package)[0].1, "granted");
        assert!(!loadable(&db).await);
        let (_, package) = send(
            reqwest::Method::PUT,
            &format!("{api}/packages/{id}/enabled"),
            json!({ "enabled": true }),
        )
        .await;
        assert_eq!(package["loaded"], true);
        assert!(loadable(&db).await);

        // Uninstalling removes the folder and forgets the answers.
        let (status, list) = send(
            reqwest::Method::DELETE,
            &format!("{api}/packages/{id}"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{list}");
        assert!(!list["packages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == id));
        assert!(!services::packages::installed_dir().join(id).exists());
        install(id);
        let (_, list) = send(
            reqwest::Method::GET,
            &format!("{api}/packages"),
            Value::Null,
        )
        .await;
        let package = list["packages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap()
            .clone();
        assert_eq!(states(&package)[0].1, "asked");
        std::fs::remove_dir_all(services::packages::installed_dir().join(id)).unwrap();

        let (status, _) = send(
            reqwest::Method::DELETE,
            &format!("{api}/packages/dev.test.none"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
