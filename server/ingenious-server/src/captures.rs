//! Captures from the browser extension (#582): a page, a selection or a
//! screenshot saved as an artifact, or put in the Activity Inbox. A
//! capture sent to a chat goes there as a message instead, through the
//! agent event API.
//!
//! Every capture is kept as an artifact page that notes where it came
//! from, owned by a new chat named after it, since an artifact always
//! belongs to a session. A capture for the inbox also adds an inbox event
//! that opens that chat.

use std::sync::Arc;

use api_types::{ImageAttachment, InboxKind};
use axum::{
    extract::{DefaultBodyLimit, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use services::artifacts;

use crate::{
    agent_events::{preflight, CrossOrigin},
    artifacts::{blocking, db_failure},
    projects::ApiFailure,
    state::AppState,
};

/// The largest capture taken: an artifact's limit and room for its JSON.
const MAX_BODY_BYTES: usize = artifacts::MAX_BYTES + 64 * 1024;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route(
        "/captures",
        post(capture)
            .options(preflight)
            .layer(DefaultBodyLimit::max(MAX_BODY_BYTES)),
    )
}

/// What was captured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureKind {
    Page,
    Selection,
    Screenshot,
}

/// Where a capture goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureTarget {
    Artifact,
    Inbox,
}

/// The body of `POST /api/captures`.
#[derive(Debug, Deserialize)]
pub struct CaptureRequest {
    pub kind: CaptureKind,
    pub target: CaptureTarget,
    /// The page's title.
    pub title: String,
    /// The address of the page it came from.
    pub url: String,
    /// The page's or the selection's text.
    #[serde(default)]
    pub text: Option<String>,
    /// The screenshot.
    #[serde(default)]
    pub image: Option<ImageAttachment>,
}

/// What `POST /api/captures` made.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Captured {
    pub artifact_id: String,
    /// The artifact page's path on the host, such as `/a/abc`.
    pub artifact_url: String,
    pub session_id: String,
    /// The inbox event, for a capture sent to the inbox.
    pub inbox_event_id: Option<String>,
}

async fn capture(
    State(state): State<Arc<AppState>>,
    cross: CrossOrigin,
    Json(request): Json<CaptureRequest>,
) -> Response {
    cross.expose(save(&state, request).await.into_response())
}

fn invalid(why: &str) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, why).code("invalid_capture")
}

/// The capture's title, the page's title or its address.
fn title_of(request: &CaptureRequest) -> String {
    let title = request.title.trim();
    let base = if title.is_empty() {
        request.url.trim()
    } else {
        title
    };
    let what = match request.kind {
        CaptureKind::Page => "Page",
        CaptureKind::Selection => "Selection",
        CaptureKind::Screenshot => "Screenshot",
    };
    format!("{what}: {base}")
}

/// Checks a request has what its kind needs.
fn check(request: &CaptureRequest) -> Result<(), ApiFailure> {
    if request.url.trim().is_empty() {
        return Err(invalid("a capture needs the address it came from"));
    }
    match request.kind {
        CaptureKind::Page | CaptureKind::Selection => {
            if request.text.as_deref().is_none_or(|t| t.trim().is_empty()) {
                return Err(invalid("this capture has no text"));
            }
        }
        CaptureKind::Screenshot => {
            let Some(image) = &request.image else {
                return Err(invalid("a screenshot capture needs its image"));
            };
            if !matches!(
                image.media_type.as_str(),
                "image/png" | "image/jpeg" | "image/webp"
            ) {
                return Err(invalid("a screenshot is a PNG, JPEG or WebP image"));
            }
            let base64 = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=');
            if image.data.is_empty() || !image.data.bytes().all(base64) {
                return Err(invalid("the screenshot isn't base64"));
            }
        }
    }
    Ok(())
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// The source line: a link for a web or file address, plain text for
/// anything else, so a capture can't carry a script address.
fn source(url: &str) -> String {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("file://")
    {
        format!(
            "<a href=\"{}\" rel=\"noreferrer\">{}</a>",
            escape(url),
            escape(url)
        )
    } else {
        escape(url)
    }
}

/// The artifact page for a capture.
pub fn page(request: &CaptureRequest, title: &str) -> String {
    let body = match (&request.kind, &request.image, &request.text) {
        (CaptureKind::Screenshot, Some(image), _) => format!(
            "<img src=\"data:{};base64,{}\" alt=\"{}\">",
            escape(&image.media_type),
            image.data,
            escape(title)
        ),
        (CaptureKind::Selection, _, Some(text)) => {
            format!("<blockquote>{}</blockquote>", escape(text.trim()))
        }
        (_, _, Some(text)) => format!("<div class=\"text\">{}</div>", escape(text.trim())),
        _ => String::new(),
    };
    format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{title}</title>\
         <style>body{{font:16px/1.5 system-ui,sans-serif;max-width:46rem;margin:2rem auto;padding:0 1rem}}\
         .source{{color:#666;font-size:14px;overflow-wrap:anywhere}}\
         .text,blockquote{{white-space:pre-wrap}}blockquote{{border-left:3px solid #ccc;margin:0;padding-left:1rem}}\
         img{{max-width:100%;border:1px solid #ddd}}</style></head>\n\
         <body><h1>{title}</h1><p class=\"source\">Captured from {source}</p>\n{body}\n</body></html>\n",
        title = escape(title),
        source = source(&request.url),
    )
}

async fn save(
    state: &Arc<AppState>,
    request: CaptureRequest,
) -> Result<Json<Captured>, ApiFailure> {
    check(&request)?;
    let title = title_of(&request);
    let html = page(&request, &title);
    if html.len() > artifacts::MAX_BYTES {
        return Err(invalid("this capture is too big to keep"));
    }
    let Json(session) = crate::projects::create_chat(State(state.clone()), None).await?;
    let now = services::projects::now_ms() as i64;
    db::touch_session(&state.db, &session.id, Some(&title), now)
        .await
        .map_err(db_failure)?;
    let session_id = session.id.clone();
    let page_title = title.clone();
    let stored = blocking(move || {
        artifacts::publish(
            &artifacts::default_root(),
            artifacts::Publish {
                session_id: &session_id,
                id: None,
                base: None,
                title: &page_title,
                html: &html,
                kind: Some("doc"),
            },
            now,
        )
    })
    .await??;
    artifacts::index(&state.db, &stored)
        .await
        .map_err(db_failure)?;
    let inbox_event_id = match request.target {
        CaptureTarget::Artifact => None,
        CaptureTarget::Inbox => {
            let link = format!("/chats/{}", session.id);
            let about = services::inbox::About {
                link: Some(&link),
                session_id: Some(&session.id),
                call_id: None,
            };
            let event = services::inbox::add(&state.db, InboxKind::Capture, &title, about, now)
                .await
                .map_err(db_failure)?;
            Some(event.id)
        }
    };
    Ok(Json(Captured {
        artifact_url: artifacts::url(&stored.id),
        artifact_id: stored.id,
        session_id: session.id,
        inbox_event_id,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(kind: CaptureKind) -> CaptureRequest {
        CaptureRequest {
            kind,
            target: CaptureTarget::Artifact,
            title: "Docs <b>".into(),
            url: "https://example.com/a?b=1&c=2".into(),
            text: Some("Hello <script>alert(1)</script>".into()),
            image: None,
        }
    }

    #[test]
    fn a_page_notes_its_source_and_escapes_what_it_holds() {
        let r = request(CaptureKind::Page);
        let title = title_of(&r);
        assert_eq!(title, "Page: Docs <b>");
        let html = page(&r, &title);
        assert!(
            html.contains("<title>Page: Docs &lt;b&gt;</title>"),
            "{html}"
        );
        assert!(html.contains(
            "Captured from <a href=\"https://example.com/a?b=1&amp;c=2\" rel=\"noreferrer\">"
        ));
        assert!(html.contains("Hello &lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn a_selection_is_quoted_and_a_screenshot_is_an_image() {
        let html = page(&request(CaptureKind::Selection), "Selection: x");
        assert!(html.contains("<blockquote>Hello &lt;script&gt;"));
        let mut shot = request(CaptureKind::Screenshot);
        shot.image = Some(ImageAttachment {
            name: "shot.png".into(),
            media_type: "image/png".into(),
            data: "iVBORw0KGgo=".into(),
        });
        assert!(check(&shot).is_ok());
        assert!(page(&shot, "Screenshot: x")
            .contains("<img src=\"data:image/png;base64,iVBORw0KGgo=\""));
    }

    #[test]
    fn a_source_that_isnt_a_web_address_is_not_a_link() {
        let mut r = request(CaptureKind::Page);
        r.url = "javascript:alert(1)".into();
        let html = page(&r, "Page: x");
        assert!(html.contains("Captured from javascript:alert(1)"));
        assert!(!html.contains("href=\"javascript"));
    }

    #[test]
    fn a_capture_without_what_its_kind_needs_is_refused() {
        let mut r = request(CaptureKind::Page);
        r.text = Some("  ".into());
        assert!(check(&r).is_err());
        let mut r = request(CaptureKind::Screenshot);
        assert!(check(&r).is_err());
        r.image = Some(ImageAttachment {
            name: "x".into(),
            media_type: "image/svg+xml".into(),
            data: "PHN2Zz4=".into(),
        });
        assert!(check(&r).is_err());
        r.image = Some(ImageAttachment {
            name: "x".into(),
            media_type: "image/png".into(),
            data: "\"><script>".into(),
        });
        assert!(check(&r).is_err());
        let mut r = request(CaptureKind::Page);
        r.url = " ".into();
        assert!(check(&r).is_err());
    }

    struct NoModel;
    impl agent::model::ModelClient for NoModel {
        fn stream(
            &self,
            _: agent::model::ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<agent::model::ModelEvent, agent::model::ModelError>>
        {
            tokio::sync::mpsc::channel(1).1
        }
    }

    async fn state() -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let events = services::EventService::new();
        Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: agent::Agent::new(Arc::new(NoModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        })
    }

    #[tokio::test]
    async fn a_capture_for_the_inbox_keeps_an_artifact_and_adds_an_event() {
        let state = state().await;
        let mut r = request(CaptureKind::Selection);
        r.target = CaptureTarget::Inbox;
        let Json(made) = save(&state, r).await.unwrap();
        let (stored, html) =
            artifacts::read(&artifacts::default_root(), &made.artifact_id).unwrap();
        assert_eq!(stored.title, "Selection: Docs <b>");
        assert!(html.contains("Captured from <a href=\"https://example.com/a?b=1&amp;c=2\""));
        assert_eq!(made.artifact_url, format!("/a/{}", made.artifact_id));
        let events = services::inbox::list(&state.db).await.unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(Some(&events[0].id), made.inbox_event_id.as_ref());
        assert_eq!(events[0].kind, InboxKind::Capture);
        assert_eq!(events[0].title, "Selection: Docs <b>");
        assert_eq!(
            events[0].link.as_deref(),
            Some(format!("/chats/{}", made.session_id).as_str())
        );
        let chat = db::get_session(&state.db, &made.session_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(chat.title, "Selection: Docs <b>");
    }

    #[tokio::test]
    async fn a_capture_for_an_artifact_adds_no_inbox_event() {
        let state = state().await;
        let Json(made) = save(&state, request(CaptureKind::Page)).await.unwrap();
        assert!(made.inbox_event_id.is_none());
        assert!(services::inbox::list(&state.db).await.unwrap().is_empty());
        let listed = crate::artifacts::tests_list(state.clone()).await;
        assert!(listed
            .0
            .iter()
            .any(|a| a.id == made.artifact_id && a.session_id == made.session_id));
    }
}
