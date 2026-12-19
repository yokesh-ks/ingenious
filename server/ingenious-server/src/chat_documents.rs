//! Documents attached to a chat (issue #472): a PDF's text is read page by
//! page and a text file's as a whole, split into passages the agent's
//! `document_search` tool searches.

use std::sync::Arc;

use api_types::ChatDocument;
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    routing::{get, put},
    Json, Router,
};
use services::chat_documents::{self, DocumentError};

use crate::{projects::ApiFailure, state::AppState};

/// The largest document a chat takes.
pub const MAX_DOCUMENT_BYTES: usize = 50 * 1024 * 1024;

type ApiResult<T> = Result<Json<T>, ApiFailure>;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/sessions/{id}/documents", get(list))
        .route(
            "/sessions/{id}/documents/{name}",
            put(add)
                .delete(remove)
                .layer(DefaultBodyLimit::max(MAX_DOCUMENT_BYTES)),
        )
}

impl From<DocumentError> for ApiFailure {
    fn from(err: DocumentError) -> Self {
        match err {
            DocumentError::Project(err) => err.into(),
            DocumentError::Db(err) => {
                tracing::error!(error = %err, "database error");
                ApiFailure::internal(err.to_string())
            }
            DocumentError::NotAChat | DocumentError::BadName => {
                ApiFailure::new(StatusCode::BAD_REQUEST, err.to_string())
            }
            DocumentError::NoText(ref name) => {
                let name = name.clone();
                ApiFailure::new(StatusCode::UNPROCESSABLE_ENTITY, err.to_string())
                    .code("no_text")
                    .param("name", name)
            }
            DocumentError::NotFound(_) => ApiFailure::new(StatusCode::NOT_FOUND, err.to_string()),
        }
    }
}

/// Files read as plain text, by extension.
const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "csv", "tsv", "json", "html", "htm", "xml", "rst", "log", "yaml",
    "yml",
];

/// A file's text: page by page for a PDF, whole for a text file. The bool
/// is true when the text has pages.
pub fn texts(name: &str, bytes: Vec<u8>) -> Result<(Vec<String>, bool), ApiFailure> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "pdf" {
        let pages = crate::pdf_text::page_texts(Arc::new(bytes)).map_err(|_| {
            ApiFailure::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("{name} is not a PDF that can be read"),
            )
            .code("pdf_unreadable")
        })?;
        return Ok((pages, true));
    }
    if TEXT_EXTENSIONS.contains(&ext.as_str()) {
        let text = String::from_utf8(bytes).map_err(|_| {
            ApiFailure::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("{name} is not UTF-8 text"),
            )
        })?;
        return Ok((vec![text], false));
    }
    Err(ApiFailure::new(
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        format!("{name} is not a PDF or a text file"),
    )
    .code("document_type")
    .param("name", name))
}

/// `GET /api/sessions/{id}/documents`: the chat's documents.
async fn list(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<ChatDocument>> {
    Ok(Json(chat_documents::list(&state.db, &id).await?))
}

/// `PUT /api/sessions/{id}/documents/{name}`: attaches the body as
/// document `name`, replacing one of the same name.
async fn add(
    State(state): State<Arc<AppState>>,
    Path((id, name)): Path<(String, String)>,
    body: Bytes,
) -> ApiResult<ChatDocument> {
    let shown = name.clone();
    let (pages, paged) = tokio::task::spawn_blocking(move || texts(&shown, body.to_vec()))
        .await
        .map_err(|err| ApiFailure::internal(err.to_string()))??;
    Ok(Json(
        chat_documents::add(&state.db, &id, &name, &pages, paged).await?,
    ))
}

/// `DELETE /api/sessions/{id}/documents/{name}`.
async fn remove(
    State(state): State<Arc<AppState>>,
    Path((id, name)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    chat_documents::remove(&state.db, &id, &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::response::IntoResponse;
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
    async fn a_pdf_is_attached_page_by_page_and_can_be_removed() {
        let state = state().await;
        let root = std::env::temp_dir().join(format!("ig-documents-chat-{}", std::process::id()));
        let chat = db::create_chat_session(&state.db, &root, "Chat", 1, None)
            .await
            .unwrap();
        let pdf = crate::pdf_text::tests::text_pdf(&[&["Welcome"], &["Refunds take 14 days."]]);
        let Json(doc) = add(
            State(state.clone()),
            Path((chat.id.clone(), "policy.pdf".into())),
            Bytes::from(pdf),
        )
        .await
        .unwrap();
        assert_eq!(
            (doc.name.as_str(), doc.pages, doc.passages),
            ("policy.pdf", 2, 2)
        );
        let found = chat_documents::search(&state.db, &chat.id, "refunds", 1_000)
            .await
            .unwrap();
        assert!(found.contains("[policy.pdf, p. 2]"), "{found}");

        let Json(listed) = list(State(state.clone()), Path(chat.id.clone()))
            .await
            .unwrap();
        assert_eq!(listed, vec![doc]);
        let gone = remove(
            State(state.clone()),
            Path((chat.id.clone(), "policy.pdf".into())),
        )
        .await
        .unwrap();
        assert_eq!(gone, StatusCode::NO_CONTENT);
        let again = remove(State(state), Path((chat.id, "policy.pdf".into())))
            .await
            .unwrap_err();
        assert_eq!(again.into_response().status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn other_files_are_refused() {
        let state = state().await;
        let root = std::env::temp_dir().join(format!("ig-documents-other-{}", std::process::id()));
        let chat = db::create_chat_session(&state.db, &root, "Chat", 1, None)
            .await
            .unwrap();
        let refused = add(
            State(state.clone()),
            Path((chat.id.clone(), "photo.png".into())),
            Bytes::from_static(b"\x89PNG"),
        )
        .await
        .unwrap_err();
        assert_eq!(
            refused.into_response().status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
        let (pages, paged) = texts("notes.md", b"# Notes".to_vec()).unwrap();
        assert_eq!((pages, paged), (vec!["# Notes".to_string()], false));
    }
}
