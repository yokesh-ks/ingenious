//! The server's own details, shown on the Settings Server page (PRD §6.2
//! Settings), so a user reporting a problem can say what they run.

use std::{path::Path, sync::Arc};

use api_types::ServerInfo;
use axum::{routing::get, Json, Router};

/// This server's version and the folder its data lives in, which is the
/// folder holding the database at `db_path`.
pub fn info(db_path: &str) -> ServerInfo {
    let db = std::path::absolute(db_path).unwrap_or_else(|_| db_path.into());
    let data_dir = db.parent().map(Path::to_path_buf).unwrap_or_default();
    ServerInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: data_dir.display().to_string(),
    }
}

/// `GET /api/server`, and `GET /api/protocol`: the protocol version and
/// capabilities the UI negotiates against (ADR 0025). Neither needs a
/// session, agent or provider, so both answer whatever state the rest of
/// the server is in.
pub fn router<S: Clone + Send + Sync + 'static>(info: ServerInfo) -> Router<S> {
    let info = Arc::new(info);
    Router::new()
        .route(
            "/api/server",
            get(move || {
                let info = info.clone();
                async move { Json(ServerInfo::clone(&info)) }
            }),
        )
        .route(
            protocol::PROTOCOL_PATH,
            get(|| async { Json(protocol::HostInfo::current()) }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_folder_is_the_databases_folder_as_an_absolute_path() {
        let found = info("some/where/ingenious.db");

        assert_eq!(found.version, env!("CARGO_PKG_VERSION"));
        let dir = Path::new(&found.data_dir);
        assert!(dir.is_absolute(), "{}", found.data_dir);
        assert!(dir.ends_with("some/where"), "{}", found.data_dir);
        let bare = info("ingenious.db");
        assert_eq!(
            bare.data_dir,
            std::env::current_dir().unwrap().display().to_string()
        );
    }

    #[tokio::test]
    async fn the_protocol_is_served_and_a_ui_from_this_tree_agrees_with_it() {
        let app: Router = router(info("/data/ingenious/ingenious.db"));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let host: protocol::HostInfo =
            reqwest::get(format!("http://{addr}{}", protocol::PROTOCOL_PATH))
                .await
                .unwrap()
                .json()
                .await
                .unwrap();

        let agreed = protocol::negotiate(&host).unwrap();
        assert_eq!(agreed.version, protocol::PROTOCOL_VERSION);
    }

    #[tokio::test]
    async fn the_details_are_served_without_any_agent() {
        let expected = info("/data/ingenious/ingenious.db");
        let app: Router = router(expected.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let response = reqwest::get(format!("http://{addr}/api/server"))
            .await
            .unwrap();

        assert_eq!(response.status(), 200);
        let served: ServerInfo = response.json().await.unwrap();
        assert_eq!(served, expected);
    }
}
