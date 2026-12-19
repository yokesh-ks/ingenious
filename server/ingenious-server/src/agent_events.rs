//! The agent event stream (#602): a session's run as typed, versioned
//! Server-Sent Events, for agent-ui and its bridges. The protocol is in
//! `docs/protocol/agent-events.md`; the types are in `api_types`.

use std::{collections::VecDeque, sync::Arc, time::Duration};

use api_types::{AgentEventMapper, SessionEnvelope};
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, FromRequestParts, Path, Query, State},
    http::{header, request::Parts, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use futures_util::stream;
use serde::Deserialize;
use services::{log::SessionLog, projects::ProjectError};
use tokio::sync::broadcast::{self, error::RecvError};

use crate::{projects::ApiFailure, state::AppState};

/// A comment line sent when nothing else has been, so proxies keep the
/// connection open.
const KEEP_ALIVE: Duration = Duration::from_secs(15);

/// The largest message body taken, room for a screenshot or two (#582).
const MAX_MESSAGE_BYTES: usize = 8 * 1024 * 1024;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/sessions/{id}/agent-events",
            get(agent_events).options(preflight),
        )
        .route(
            "/sessions/{id}/agent-events/approvals/{call_id}",
            post(answer_approval).options(preflight),
        )
        .route(
            "/sessions/{id}/agent-events/messages",
            post(send_message)
                .options(preflight)
                .layer(DefaultBodyLimit::max(MAX_MESSAGE_BYTES)),
        )
}

/// Whether `path` is one of this module's routes, under `/api`.
pub(crate) fn is_agent_events(path: &str) -> bool {
    path.strip_prefix("/api/sessions/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(_, rest)| {
            rest == "agent-events"
                || rest == "agent-events/messages"
                || rest.starts_with("agent-events/approvals/")
        })
}

/// The `Origin` of a request a page on another site sent, when it did.
/// The host's own pages, the desktop app and origins the user allowed are
/// not other sites.
fn foreign_origin(headers: &HeaderMap) -> Option<HeaderValue> {
    let origin = headers.get(header::ORIGIN)?;
    let text = origin.to_str().ok()?;
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok());
    if crate::csrf::same_origin(text, host) || crate::csrf::allowed(text) {
        None
    } else {
        Some(origin.clone())
    }
}

/// A page on another origin that may read these routes (#658), so a
/// bridge on any web page can show a run. This machine trusts itself
/// without a token, so a page here could otherwise read every session and
/// answer approvals; another origin needs a paired device's token that
/// may chat, from this machine too. Requests without an `Origin`, and
/// from the host's own pages, are unchanged.
#[derive(Debug, Default)]
pub(crate) struct CrossOrigin(Option<HeaderValue>);

impl CrossOrigin {
    /// Lets the page that asked read `response`.
    pub(crate) fn expose(self, mut response: Response) -> Response {
        if let Some(origin) = self.0 {
            let headers = response.headers_mut();
            headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
            headers.insert(header::VARY, HeaderValue::from_static("origin"));
        }
        response
    }
}

impl FromRequestParts<Arc<AppState>> for CrossOrigin {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Response> {
        let Some(origin) = foreign_origin(&parts.headers) else {
            return Ok(Self(None));
        };
        let token = crate::pairing::token_of(&parts.headers, &parts.uri);
        let paired = match token {
            Some(token) => crate::pairing::may_chat(state, &token).await,
            None => false,
        };
        if paired {
            Ok(Self(Some(origin)))
        } else {
            Err(ApiFailure::new(
                StatusCode::UNAUTHORIZED,
                "another site needs a paired device's token that may chat",
            )
            .code("token_required")
            .into_response())
        }
    }
}

/// Answers a browser's preflight. It carries no token, so it shows
/// nothing: the request it asks about is checked when it comes.
pub(crate) async fn preflight(headers: HeaderMap) -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Some(origin) = foreign_origin(&headers) {
        let out = response.headers_mut();
        out.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        out.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, POST"),
        );
        out.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("authorization, content-type, last-event-id"),
        );
        out.insert(
            header::ACCESS_CONTROL_MAX_AGE,
            HeaderValue::from_static("600"),
        );
        out.insert(header::VARY, HeaderValue::from_static("origin"));
    }
    response
}

/// The body of an approval answer.
#[derive(Debug, Deserialize)]
struct Answer {
    decision: api_types::ApprovalDecision,
}

/// Answers the approval the agent waits on for `call_id` (#658), the way
/// the app's socket does, so a client of the stream alone can answer one.
/// 204 when it was waiting; 404 `approval_not_found` otherwise. The answer
/// shows on the stream as `approval_resolved`.
async fn answer_approval(
    State(state): State<Arc<AppState>>,
    cross: CrossOrigin,
    Path((id, call_id)): Path<(String, String)>,
    Json(answer): Json<Answer>,
) -> Response {
    cross.expose(answer_to(&state, &id, &call_id, answer.decision).into_response())
}

fn answer_to(
    state: &AppState,
    id: &str,
    call_id: &str,
    decision: api_types::ApprovalDecision,
) -> Result<StatusCode, ApiFailure> {
    if state.agent.answer_approval_to(id, call_id, decision, None) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            "no approval is waiting for that call",
        )
        .code("approval_not_found"))
    }
}

/// The body of a message sent to a session.
#[derive(Debug, Deserialize)]
struct Message {
    text: String,
    /// False sends a quick answer, with no tools offered (PRD §6.2 Chats).
    #[serde(default = "offer_tools")]
    tools: bool,
    /// Images sent with the message, such as a captured screenshot (#582).
    #[serde(default)]
    images: Vec<api_types::ImageAttachment>,
}

fn offer_tools() -> bool {
    true
}

/// Sends the user's message to a session (#581), the way the app's socket
/// does, so a client of the stream alone, such as the browser extension,
/// can chat. 202 once the session has it; the run shows on the stream.
async fn send_message(
    State(state): State<Arc<AppState>>,
    cross: CrossOrigin,
    Path(id): Path<String>,
    Json(message): Json<Message>,
) -> Response {
    cross.expose(send_to(&state, id, message).await.into_response())
}

async fn send_to(state: &AppState, id: String, message: Message) -> Result<StatusCode, ApiFailure> {
    if message.text.trim().is_empty() && message.images.is_empty() {
        return Err(
            ApiFailure::new(StatusCode::BAD_REQUEST, "the message is empty").code("empty_message"),
        );
    }
    known_session(state, &id).await?;
    crate::routes::handle_message(
        state,
        api_types::ClientMessage::SendMessage {
            session_id: id,
            text: message.text,
            tools: message.tools,
            skill: None,
            images: message.images,
        },
    )
    .await;
    Ok(StatusCode::ACCEPTED)
}

/// 404 `session_not_found` unless the session exists.
async fn known_session(state: &AppState, id: &str) -> Result<(), ApiFailure> {
    let known = db::get_session(&state.db, id)
        .await
        .map_err(ProjectError::from)?
        .is_some();
    if known {
        Ok(())
    } else {
        Err(ApiFailure::new(StatusCode::NOT_FOUND, "session not found").code("session_not_found"))
    }
}

#[derive(Debug, Default, Deserialize)]
struct StreamQuery {
    /// Resume after this sequence number; `Last-Event-ID` does the same.
    after: Option<u64>,
}

/// Where to resume: the query wins over the header a reconnecting browser
/// sends.
fn resume_after(query: &StreamQuery, headers: &HeaderMap) -> u64 {
    query
        .after
        .or_else(|| {
            headers
                .get("last-event-id")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse().ok())
        })
        .unwrap_or(0)
}

async fn agent_events(
    State(state): State<Arc<AppState>>,
    cross: CrossOrigin,
    Path(id): Path<String>,
    Query(query): Query<StreamQuery>,
    headers: HeaderMap,
) -> Response {
    cross.expose(match stream_of(state, id, query, headers).await {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    })
}

async fn stream_of(
    state: Arc<AppState>,
    id: String,
    query: StreamQuery,
    headers: HeaderMap,
) -> Result<Response, ApiFailure> {
    known_session(&state, &id).await?;
    let after = resume_after(&query, &headers);
    // Subscribing before reading the log means nothing published in
    // between is missed; the stream drops what the log already gave.
    let live = state.events.subscribe();
    crate::routes::ensure_open(&state, &id).await;
    let log = state.events.log().cloned();
    let mut stream = AgentStream {
        session_id: id,
        live,
        log,
        mapper: AgentEventMapper::default(),
        last: after,
        pending: VecDeque::new(),
    };
    stream.replay().await;
    let body = stream::unfold(stream, |mut s| async move {
        let chunk = s.next_chunk().await?;
        Some((Ok::<_, std::convert::Infallible>(chunk), s))
    });
    let mut response = Body::from_stream(body).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert("x-accel-buffering", HeaderValue::from_static("no"));
    Ok(response)
}

/// One client's place in one session's events.
struct AgentStream {
    session_id: String,
    live: broadcast::Receiver<SessionEnvelope>,
    log: Option<Arc<SessionLog>>,
    mapper: AgentEventMapper,
    /// The last sequence number this client has seen.
    last: u64,
    /// Chunks read from the log, waiting to be sent.
    pending: VecDeque<String>,
}

impl AgentStream {
    /// Queues every logged event after `last`.
    async fn replay(&mut self) {
        let Some(log) = self.log.clone() else {
            return;
        };
        let id = self.session_id.clone();
        let after = self.last;
        let events = tokio::task::spawn_blocking(move || log.events_after(&id, after))
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();
        for envelope in events {
            if let Some(chunk) = self.take(&envelope) {
                self.pending.push_back(chunk);
            }
        }
    }

    /// The wire form of `envelope` if this client should get it.
    fn take(&mut self, envelope: &SessionEnvelope) -> Option<String> {
        if envelope.event.session_id() != self.session_id || envelope.seq <= self.last {
            return None;
        }
        self.last = envelope.seq;
        self.mapper.map(envelope).map(|e| e.to_sse())
    }

    /// The next bytes to send, or `None` once the host shuts down.
    async fn next_chunk(&mut self) -> Option<String> {
        loop {
            if let Some(chunk) = self.pending.pop_front() {
                return Some(chunk);
            }
            match tokio::time::timeout(KEEP_ALIVE, self.live.recv()).await {
                Err(_) => return Some(": keep-alive\n\n".to_string()),
                Ok(Ok(envelope)) => {
                    if let Some(chunk) = self.take(&envelope) {
                        return Some(chunk);
                    }
                }
                // Fell behind the channel: the log has what was missed.
                Ok(Err(RecvError::Lagged(_))) => self.replay().await,
                Ok(Err(RecvError::Closed)) => return None,
            }
        }
    }
}

/// The first event of a stream, for tests.
#[cfg(test)]
fn parse(chunk: &str) -> Option<api_types::AgentEventEnvelope> {
    let data = chunk.lines().find_map(|l| l.strip_prefix("data: "))?;
    serde_json::from_str(data).ok()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use agent::Agent;
    use api_types::{AgentEvent, AgentEventEnvelope, SessionEvent, TurnEndReason};
    use futures_util::StreamExt;
    use services::EventService;

    use super::*;

    async fn state() -> (Arc<AppState>, String) {
        crate::test_support::chat_data_dir();
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ig-agent-events-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("repo/.git")).unwrap();
        let log = Arc::new(SessionLog::open(dir.join("log")).unwrap());
        let events = EventService::with_log(log);
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let project =
            services::projects::open_project(&state.db, dir.join("repo").to_str().unwrap())
                .await
                .unwrap();
        let (session, _) = services::projects::create_session(&state.db, &project.id, None)
            .await
            .unwrap();
        (state, session.id)
    }

    fn user(id: &str, text: &str) -> SessionEvent {
        SessionEvent::UserMessage {
            session_id: id.into(),
            text: text.into(),
            source: Default::default(),
            images: vec![],
        }
    }

    fn started(id: &str) -> SessionEvent {
        SessionEvent::TurnStarted {
            session_id: id.into(),
            turn: 1,
            quick_answer: false,
            agent: None,
            search_mode: None,
        }
    }

    fn ended(id: &str) -> SessionEvent {
        SessionEvent::TurnEnded {
            session_id: id.into(),
            turn: 1,
            reason: TurnEndReason::Completed,
        }
    }

    async fn open(
        state: &Arc<AppState>,
        id: &str,
        query: StreamQuery,
        headers: HeaderMap,
    ) -> Response {
        let response = agent_events(
            State(state.clone()),
            CrossOrigin::default(),
            Path(id.to_string()),
            Query(query),
            headers,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        response
    }

    /// The next `n` events of a stream, skipping keep-alives.
    async fn read(response: Response, n: usize) -> Vec<AgentEventEnvelope> {
        let mut body = response.into_body().into_data_stream();
        let mut out = Vec::new();
        while out.len() < n {
            let chunk = tokio::time::timeout(Duration::from_secs(5), body.next())
                .await
                .expect("an event in time")
                .expect("the stream stays open")
                .unwrap();
            if let Some(event) = parse(std::str::from_utf8(&chunk).unwrap()) {
                out.push(event);
            }
        }
        out
    }

    #[tokio::test]
    async fn the_stream_replays_the_log_then_goes_live() {
        let (state, id) = state().await;
        state.events.publish(user(&id, "fix it"));
        state.events.publish(started(&id));
        let response = open(&state, &id, StreamQuery::default(), HeaderMap::new()).await;
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/event-stream"
        );
        state.events.publish(user("someone-else", "not this one"));
        state.events.publish(ended(&id));
        let events = read(response, 2).await;
        assert_eq!(
            events[0].event,
            AgentEvent::RunStarted {
                turn: 1,
                message: Some("fix it".into())
            }
        );
        assert_eq!(events[0].v, api_types::AGENT_EVENTS_VERSION);
        assert_eq!(events[0].session_id, id);
        assert!(matches!(events[1].event, AgentEvent::RunFinished { .. }));
        assert!(events[1].seq > events[0].seq);
    }

    #[tokio::test]
    async fn a_client_resumes_after_the_last_event_it_saw() {
        let (state, id) = state().await;
        state.events.publish(user(&id, "fix it"));
        let first = state.events.publish(started(&id));
        state.events.publish(ended(&id));
        let mut headers = HeaderMap::new();
        headers.insert("last-event-id", first.to_string().parse().unwrap());
        let events = read(open(&state, &id, StreamQuery::default(), headers).await, 1).await;
        assert!(matches!(events[0].event, AgentEvent::RunFinished { .. }));

        let query = StreamQuery { after: Some(first) };
        let events = read(open(&state, &id, query, HeaderMap::new()).await, 1).await;
        assert!(events[0].seq > first);
    }

    #[tokio::test]
    async fn an_unknown_session_is_not_found() {
        let (state, _) = state().await;
        let refused = agent_events(
            State(state),
            CrossOrigin::default(),
            Path("nope".into()),
            Query(StreamQuery::default()),
            HeaderMap::new(),
        )
        .await;
        assert_eq!(refused.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn answering_an_approval_nothing_waits_on_is_not_found() {
        let (state, id) = state().await;
        let app = router().with_state(state);
        let request = |body: &str| {
            axum::http::Request::post(format!("/sessions/{id}/agent-events/approvals/c1"))
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        use tower::ServiceExt;
        let response = app
            .clone()
            .oneshot(request(r#"{"decision":"approve"}"#))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        assert!(String::from_utf8_lossy(&body).contains("approval_not_found"));
        let response = app
            .oneshot(request(r#"{"decision":"maybe"}"#))
            .await
            .unwrap();
        assert!(response.status().is_client_error());
    }

    /// A request to `app` from a page at `origin`, as a browser sends it.
    fn from_page(method: &str, uri: &str, origin: Option<&str>) -> axum::http::Request<Body> {
        let mut request = axum::http::Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, "127.0.0.1:4317");
        if let Some(origin) = origin {
            request = request.header(header::ORIGIN, origin);
        }
        request.body(Body::empty()).unwrap()
    }

    async fn paired(state: &AppState, capabilities: &str) -> String {
        let token = crate::pairing::random_hex(32);
        let hash = crate::pairing::token_hash(&token);
        db::devices::add_device(&state.db, "d1", "Laptop", "web", &hash, 1)
            .await
            .unwrap();
        db::devices::set_capabilities(&state.db, "d1", capabilities)
            .await
            .unwrap();
        token
    }

    fn allowed_origin(response: &Response) -> Option<&str> {
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|v| v.to_str().ok())
    }

    #[tokio::test]
    async fn another_site_needs_a_paired_token_that_may_chat() {
        use tower::ServiceExt;
        let (state, id) = state().await;
        let app = router().with_state(state.clone());
        let page = Some("https://docs.example.com");
        let stream = format!("/sessions/{id}/agent-events");

        let refused = app
            .clone()
            .oneshot(from_page("GET", &stream, page))
            .await
            .unwrap();
        assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(allowed_origin(&refused), None);

        let token = paired(&state, "workbench_view").await;
        let with = format!("{stream}?access_token={token}");
        let refused = app
            .clone()
            .oneshot(from_page("GET", &with, page))
            .await
            .unwrap();
        assert_eq!(
            refused.status(),
            StatusCode::UNAUTHORIZED,
            "no chat, no stream"
        );

        db::devices::set_capabilities(&state.db, "d1", "chat")
            .await
            .unwrap();
        let read = app
            .clone()
            .oneshot(from_page("GET", &with, page))
            .await
            .unwrap();
        assert_eq!(read.status(), StatusCode::OK);
        assert_eq!(allowed_origin(&read), page);

        let mut answer = from_page(
            "POST",
            &format!("/sessions/{id}/agent-events/approvals/c1"),
            page,
        );
        answer.headers_mut().insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer not-a-device"),
        );
        answer.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        *answer.body_mut() = Body::from(r#"{"decision":"approve"}"#);
        let refused = app.oneshot(answer).await.unwrap();
        assert_eq!(
            refused.status(),
            StatusCode::UNAUTHORIZED,
            "no forged answers"
        );
        assert_eq!(allowed_origin(&refused), None);
    }

    #[tokio::test]
    async fn the_hosts_own_pages_and_tools_need_no_token() {
        use tower::ServiceExt;
        let (state, id) = state().await;
        let app = router().with_state(state);
        let stream = format!("/sessions/{id}/agent-events");
        for origin in [None, Some("http://127.0.0.1:4317")] {
            let read = app
                .clone()
                .oneshot(from_page("GET", &stream, origin))
                .await
                .unwrap();
            assert_eq!(read.status(), StatusCode::OK);
            assert_eq!(allowed_origin(&read), None);
        }
    }

    #[tokio::test]
    async fn a_preflight_shows_nothing_but_what_may_be_asked() {
        use tower::ServiceExt;
        let (state, id) = state().await;
        let app = router().with_state(state);
        let path = format!("/sessions/{id}/agent-events/approvals/c1");
        let page = Some("https://docs.example.com");
        let answer = app
            .clone()
            .oneshot(from_page("OPTIONS", &path, page))
            .await
            .unwrap();
        assert_eq!(answer.status(), StatusCode::NO_CONTENT);
        assert_eq!(allowed_origin(&answer), page);
        let allowed = answer.headers()[header::ACCESS_CONTROL_ALLOW_HEADERS]
            .to_str()
            .unwrap();
        assert!(allowed.contains("authorization") && allowed.contains("last-event-id"));
        let own = app
            .oneshot(from_page("OPTIONS", &path, None))
            .await
            .unwrap();
        assert_eq!(allowed_origin(&own), None);
    }

    fn post_json(
        uri: &str,
        body: &str,
        origin: Option<&str>,
        token: Option<&str>,
    ) -> axum::http::Request<Body> {
        let mut request = from_page("POST", uri, origin);
        let headers = request.headers_mut();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        if let Some(token) = token {
            headers.insert(
                header::AUTHORIZATION,
                HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
            );
        }
        *request.body_mut() = Body::from(body.to_string());
        request
    }

    #[tokio::test]
    async fn a_message_sent_over_http_starts_the_run_on_the_stream() {
        use tower::ServiceExt;
        let (state, id) = state().await;
        let app = router().with_state(state.clone());
        let stream = open(&state, &id, StreamQuery::default(), HeaderMap::new()).await;
        let uri = format!("/sessions/{id}/agent-events/messages");
        let sent = app
            .clone()
            .oneshot(post_json(
                &uri,
                r#"{"text":"Summarise this page"}"#,
                None,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(sent.status(), StatusCode::ACCEPTED);
        let first = &read(stream, 1).await[0];
        assert!(
            matches!(
                first.event,
                AgentEvent::RunStarted { .. } | AgentEvent::Error { .. }
            ),
            "the run, or why it couldn't start, shows on the stream: {first:?}"
        );

        let empty = app
            .clone()
            .oneshot(post_json(&uri, r#"{"text":"  "}"#, None, None))
            .await
            .unwrap();
        assert_eq!(empty.status(), StatusCode::BAD_REQUEST);
        let image_only = app
            .clone()
            .oneshot(post_json(
                &uri,
                r#"{"text":"","images":[{"name":"shot.png","media_type":"image/png","data":"iVBORw0KGgo="}]}"#,
                None,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(
            image_only.status(),
            StatusCode::ACCEPTED,
            "a screenshot alone is a message"
        );
        let unknown = app
            .oneshot(post_json(
                "/sessions/nope/agent-events/messages",
                r#"{"text":"hi"}"#,
                None,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn another_site_sends_a_message_only_with_a_token_that_may_chat() {
        use tower::ServiceExt;
        let (state, id) = state().await;
        let app = router().with_state(state.clone());
        let uri = format!("/sessions/{id}/agent-events/messages");
        let extension = Some("chrome-extension://abcdefghijklmnopabcdefghijklmnop");
        let refused = app
            .clone()
            .oneshot(post_json(&uri, r#"{"text":"hi"}"#, extension, None))
            .await
            .unwrap();
        assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
        let token = paired(&state, "chat").await;
        let sent = app
            .oneshot(post_json(&uri, r#"{"text":"hi"}"#, extension, Some(&token)))
            .await
            .unwrap();
        assert_eq!(sent.status(), StatusCode::ACCEPTED);
        assert_eq!(allowed_origin(&sent), extension);
    }

    #[test]
    fn only_the_agent_event_routes_are_named() {
        assert!(is_agent_events("/api/sessions/s1/agent-events"));
        assert!(is_agent_events(
            "/api/sessions/s1/agent-events/approvals/c1"
        ));
        assert!(is_agent_events("/api/sessions/s1/agent-events/messages"));
        assert!(!is_agent_events("/api/sessions/s1/messages"));
        assert!(!is_agent_events("/api/sessions/s1/agent-events-x"));
        assert!(!is_agent_events("/api/settings"));
    }
}
