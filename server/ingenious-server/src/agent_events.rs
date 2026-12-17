//! The agent event stream (#602): a session's run as typed, versioned
//! Server-Sent Events, for agent-ui and its bridges. The protocol is in
//! `docs/protocol/agent-events.md`; the types are in `api_types`.

use std::{collections::VecDeque, sync::Arc, time::Duration};

use api_types::{AgentEventMapper, SessionEnvelope};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use futures_util::stream;
use serde::Deserialize;
use services::{log::SessionLog, projects::ProjectError};
use tokio::sync::broadcast::{self, error::RecvError};

use crate::{projects::ApiFailure, state::AppState};

/// A comment line sent when nothing else has been, so proxies keep the
/// connection open.
const KEEP_ALIVE: Duration = Duration::from_secs(15);

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/sessions/{id}/agent-events", get(agent_events))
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
    Path(id): Path<String>,
    Query(query): Query<StreamQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiFailure> {
    let known = db::get_session(&state.db, &id)
        .await
        .map_err(ProjectError::from)?
        .is_some();
    if !known {
        return Err(
            ApiFailure::new(StatusCode::NOT_FOUND, "session not found").code("session_not_found")
        );
    }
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
        agent_events(
            State(state.clone()),
            Path(id.to_string()),
            Query(query),
            headers,
        )
        .await
        .map_err(|_| "refused")
        .unwrap()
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
            Path("nope".into()),
            Query(StreamQuery::default()),
            HeaderMap::new(),
        )
        .await
        .unwrap_err();
        assert_eq!(refused.into_response().status(), StatusCode::NOT_FOUND);
    }
}
