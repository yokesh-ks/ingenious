//! Installed packages and the permissions the user grants them (PRD 2.0
//! §4.1, §5 Policy): the list with each permission's answer, and the
//! answer itself, which can be taken back.

use std::sync::Arc;

use api_types::{GrantRequest, InstalledPackage, PackageList};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use services::{
    packages::{self, installed_dir, PackageError},
    projects::now_ms,
};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/packages", get(list)).route(
        "/packages/{id}/permissions/{permission}",
        post(answer).delete(revoke),
    )
}

impl From<PackageError> for ApiFailure {
    fn from(err: PackageError) -> Self {
        let status = match &err {
            PackageError::NotInstalled(_) => StatusCode::NOT_FOUND,
            PackageError::NotAsked { .. } => StatusCode::BAD_REQUEST,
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
    Ok(Json(
        packages::answer(
            &state.db,
            &installed_dir(),
            &id,
            &permission,
            body.granted,
            now_ms(),
        )
        .await?,
    ))
}

async fn revoke(
    State(state): State<Arc<AppState>>,
    Path((id, permission)): Path<(String, String)>,
) -> ApiResult<InstalledPackage> {
    Ok(Json(
        packages::revoke(&state.db, &installed_dir(), &id, &permission).await?,
    ))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{json, Value};

    use crate::schedules::tests::{send, state_with};

    async fn serve() -> String {
        let state = state_with(std::sync::Arc::new(crate::schedules::tests::Done)).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = axum::Router::new()
            .nest("/api", super::router())
            .with_state(state);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}/api")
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
}
