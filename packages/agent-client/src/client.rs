//! Connecting to a session's agent events and staying connected: the
//! stream resumes after the last event it delivered, backs off between
//! attempts and stops only on an answer that retrying can't change.

use std::{collections::VecDeque, time::Duration};

use api_types::{AGENT_APPROVAL_PATH, AGENT_EVENTS_PATH, AgentEventEnvelope, ApprovalDecision};
use futures::{
    FutureExt, StreamExt,
    future::{Either, LocalBoxFuture, select},
    stream::LocalBoxStream,
};

use crate::{
    decode::{DecodeError, Decoded, decode},
    sse::SseParser,
};

/// The body of an open stream.
pub type ByteStream = LocalBoxStream<'static, Result<Vec<u8>, ClientError>>;

/// Why a connection failed or ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientError {
    /// The host answered with this status. 401, 403 and 404 end the
    /// stream; any other is retried.
    Status(u16),
    /// The host speaks another major version of the protocol.
    Version(String),
    /// The network failed or the body broke off.
    Network(String),
    /// Nothing arrived, not even a keep-alive, for [`Options::idle`].
    Idle,
}

impl ClientError {
    /// Whether reconnecting can't help.
    pub fn is_final(&self) -> bool {
        matches!(
            self,
            ClientError::Status(401 | 403 | 404) | ClientError::Version(_)
        )
    }
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::Status(404) => write!(f, "the host has no such session"),
            ClientError::Status(401 | 403) => write!(f, "the host refused this device"),
            ClientError::Status(code) => write!(f, "the host answered {code}"),
            ClientError::Version(v) => write!(f, "{}", DecodeError::Version(v.clone())),
            ClientError::Network(why) => write!(f, "connection failed: {why}"),
            ClientError::Idle => write!(f, "the host went quiet"),
        }
    }
}

impl std::error::Error for ClientError {}

/// What the stream tells its reader.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientEvent {
    /// The stream is open (again).
    Connected,
    Event(AgentEventEnvelope),
    /// An event type from a newer host; skipped.
    Ignored {
        kind: String,
    },
    /// The connection dropped; the client retries after `retry_in`.
    Disconnected {
        error: ClientError,
        retry_in: Duration,
    },
    /// The stream ended for good.
    Stopped(ClientError),
}

/// How a target opens an HTTP event stream and waits. [`HttpConnector`]
/// is the real one; tests use their own.
pub trait Connector {
    /// Opens `url`, sending `token` as a bearer token.
    fn open(
        &self,
        url: String,
        token: Option<String>,
    ) -> LocalBoxFuture<'static, Result<ByteStream, ClientError>>;
    fn sleep(&self, delay: Duration) -> LocalBoxFuture<'static, ()>;
}

/// Waits between reconnects: `first`, doubling up to `max`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    pub first: Duration,
    pub max: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self {
            first: Duration::from_millis(500),
            max: Duration::from_secs(30),
        }
    }
}

impl Backoff {
    /// The wait before attempt `n` (0 for the first retry).
    pub fn delay(&self, n: u32) -> Duration {
        self.first
            .saturating_mul(2u32.saturating_pow(n.min(16)))
            .min(self.max)
    }
}

/// Where to connect and how.
#[derive(Debug, Clone)]
pub struct Options {
    /// The host's address, like `http://127.0.0.1:3001`.
    pub base_url: String,
    pub session_id: String,
    /// A pairing token, for a host on another device.
    pub token: Option<String>,
    /// Resume after this sequence number; 0 replays the whole session.
    pub after: u64,
    pub backoff: Backoff,
    /// How long to wait for anything, keep-alives included, before
    /// reconnecting. The host sends a keep-alive every 15 seconds.
    pub idle: Duration,
}

impl Options {
    pub fn new(base_url: impl Into<String>, session_id: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            session_id: session_id.into(),
            token: None,
            after: 0,
            backoff: Backoff::default(),
            idle: Duration::from_secs(45),
        }
    }

    /// The stream's address, resuming after `after`.
    /// Where to answer the approval for `call_id`.
    pub fn approval_url(&self, call_id: &str) -> String {
        let path = AGENT_APPROVAL_PATH
            .replace("{id}", &encode(&self.session_id))
            .replace("{call_id}", &encode(call_id));
        format!("{}{path}", self.base_url.trim_end_matches('/'))
    }

    pub fn url(&self, after: u64) -> String {
        let path = AGENT_EVENTS_PATH.replace("{id}", &encode(&self.session_id));
        format!(
            "{}{path}?after={after}",
            self.base_url.trim_end_matches('/')
        )
    }
}

/// Percent-encodes everything but unreserved characters.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

struct State<C> {
    connector: C,
    options: Options,
    last: u64,
    attempt: u32,
    body: Option<ByteStream>,
    parser: SseParser,
    queue: VecDeque<ClientEvent>,
    wait: Option<Duration>,
    stopped: bool,
}

impl<C: Connector> State<C> {
    fn drop_connection(&mut self, error: ClientError) {
        self.body = None;
        if error.is_final() {
            self.queue.push_back(ClientEvent::Stopped(error));
            self.stopped = true;
            return;
        }
        let retry_in = self.options.backoff.delay(self.attempt);
        self.attempt = self.attempt.saturating_add(1);
        self.wait = Some(retry_in);
        self.queue
            .push_back(ClientEvent::Disconnected { error, retry_in });
    }

    fn take(&mut self, bytes: &[u8]) {
        for frame in self.parser.feed(bytes) {
            match decode(&frame) {
                Ok(Decoded::Event(event)) => {
                    if event.seq > self.last {
                        self.last = event.seq;
                        self.queue.push_back(ClientEvent::Event(event));
                    }
                }
                Ok(Decoded::Unknown { seq, kind }) => {
                    if let Some(seq) = seq {
                        self.last = self.last.max(seq);
                    }
                    self.queue.push_back(ClientEvent::Ignored { kind });
                }
                Err(DecodeError::Version(v)) => {
                    self.drop_connection(ClientError::Version(v));
                    return;
                }
                // One bad frame isn't worth the connection.
                Err(DecodeError::Malformed(_)) => {}
            }
        }
    }

    async fn step(&mut self) {
        if let Some(delay) = self.wait.take() {
            self.connector.sleep(delay).await;
        }
        let Some(body) = self.body.as_mut() else {
            let url = self.options.url(self.last);
            match self.connector.open(url, self.options.token.clone()).await {
                Ok(body) => {
                    self.body = Some(body);
                    self.parser = SseParser::new();
                    self.queue.push_back(ClientEvent::Connected);
                }
                Err(error) => self.drop_connection(error),
            }
            return;
        };
        let idle = self.connector.sleep(self.options.idle);
        match select(body.next(), idle).await {
            Either::Left((Some(Ok(bytes)), _)) => {
                // Data means the connection works; start backing off anew.
                self.attempt = 0;
                self.take(&bytes);
            }
            Either::Left((Some(Err(error)), _)) => self.drop_connection(error),
            Either::Left((None, _)) => {
                self.drop_connection(ClientError::Network("the host closed the stream".into()))
            }
            Either::Right(_) => self.drop_connection(ClientError::Idle),
        }
    }
}

/// A session's agent events, reconnecting until the host refuses for good.
/// Read it with [`StreamExt::next`]; drop it to disconnect.
pub fn events<C: Connector + 'static>(
    connector: C,
    options: Options,
) -> LocalBoxStream<'static, ClientEvent> {
    let state = State {
        connector,
        last: options.after,
        options,
        attempt: 0,
        body: None,
        parser: SseParser::new(),
        queue: VecDeque::new(),
        wait: None,
        stopped: false,
    };
    futures::stream::unfold(state, |mut state| async move {
        loop {
            if let Some(event) = state.queue.pop_front() {
                return Some((event, state));
            }
            if state.stopped {
                return None;
            }
            state.step().await;
        }
    })
    .boxed_local()
}

/// Connects over HTTP with `reqwest`, on the desktop and in the browser.
#[derive(Debug, Clone, Default)]
pub struct HttpConnector {
    client: reqwest::Client,
}

impl HttpConnector {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

impl HttpConnector {
    /// Answers the approval the agent waits on for `call_id`; the answer
    /// then arrives on the stream as `approval_resolved`.
    pub async fn answer_approval(
        &self,
        options: &Options,
        call_id: &str,
        decision: ApprovalDecision,
    ) -> Result<(), ClientError> {
        let body = serde_json::json!({ "decision": decision }).to_string();
        let mut request = self
            .client
            .post(options.approval_url(call_id))
            .header("content-type", "application/json")
            .body(body);
        if let Some(token) = &options.token {
            request = request.bearer_auth(token);
        }
        let response = request
            .send()
            .await
            .map_err(|e| ClientError::Network(e.to_string()))?;
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(ClientError::Status(status.as_u16()))
        }
    }
}

impl Connector for HttpConnector {
    fn open(
        &self,
        url: String,
        token: Option<String>,
    ) -> LocalBoxFuture<'static, Result<ByteStream, ClientError>> {
        let mut request = self.client.get(url).header("accept", "text/event-stream");
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        async move {
            let response = request
                .send()
                .await
                .map_err(|e| ClientError::Network(e.to_string()))?;
            let status = response.status();
            if !status.is_success() {
                return Err(ClientError::Status(status.as_u16()));
            }
            let body = response.bytes_stream().map(|chunk| {
                chunk
                    .map(|bytes| bytes.to_vec())
                    .map_err(|e| ClientError::Network(e.to_string()))
            });
            Ok(body.boxed_local())
        }
        .boxed_local()
    }

    fn sleep(&self, delay: Duration) -> LocalBoxFuture<'static, ()> {
        #[cfg(not(target_arch = "wasm32"))]
        return tokio::time::sleep(delay).boxed_local();
        #[cfg(target_arch = "wasm32")]
        return gloo_timers::future::sleep(delay).boxed_local();
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use api_types::{AGENT_EVENTS_VERSION, AgentEvent};

    use super::*;

    /// One open's answer: the body's chunks, or a refusal.
    type Answer = Result<Vec<Result<String, ClientError>>, ClientError>;

    /// A scripted host: each open takes the next answer.
    #[derive(Clone, Default)]
    struct Script {
        answers: Rc<RefCell<VecDeque<Answer>>>,
        urls: Rc<RefCell<Vec<String>>>,
        sleeps: Rc<RefCell<Vec<Duration>>>,
    }

    impl Connector for Script {
        fn open(
            &self,
            url: String,
            _token: Option<String>,
        ) -> LocalBoxFuture<'static, Result<ByteStream, ClientError>> {
            self.urls.borrow_mut().push(url);
            let answer = self
                .answers
                .borrow_mut()
                .pop_front()
                .unwrap_or(Err(ClientError::Status(404)));
            async move {
                let chunks = answer?;
                let body = futures::stream::iter(
                    chunks
                        .into_iter()
                        .map(|c| c.map(String::into_bytes))
                        .collect::<Vec<_>>(),
                );
                Ok(body.boxed_local())
            }
            .boxed_local()
        }

        fn sleep(&self, delay: Duration) -> LocalBoxFuture<'static, ()> {
            // Only reconnect waits are recorded; an idle timer never fires.
            if delay < Duration::from_secs(40) {
                self.sleeps.borrow_mut().push(delay);
                futures::future::ready(()).boxed_local()
            } else {
                futures::future::pending().boxed_local()
            }
        }
    }

    fn wire(seq: u64, text: &str) -> String {
        AgentEventEnvelope {
            v: AGENT_EVENTS_VERSION.into(),
            session_id: "s 1".into(),
            seq,
            ts: 0,
            event: AgentEvent::TextDelta { text: text.into() },
        }
        .to_sse()
    }

    fn text(event: &ClientEvent) -> Option<&str> {
        match event {
            ClientEvent::Event(e) => match &e.event {
                AgentEvent::TextDelta { text } => Some(text),
                _ => None,
            },
            _ => None,
        }
    }

    #[test]
    fn it_reconnects_after_the_last_event_and_skips_repeats() {
        let script = Script::default();
        {
            let mut answers = script.answers.borrow_mut();
            // Split mid-frame, then the connection breaks.
            let first = wire(1, "a") + &wire(2, "b");
            let (head, tail) = first.split_at(20);
            answers.push_back(Ok(vec![
                Ok(head.into()),
                Ok(tail.into()),
                Err(ClientError::Network("reset".into())),
            ]));
            answers.push_back(Err(ClientError::Status(502)));
            // The host repeats event 2, then sends 3 and closes.
            answers.push_back(Ok(vec![Ok(wire(2, "b") + &wire(3, "c"))]));
        }
        let mut options = Options::new("http://host:1/", "s 1");
        options.after = 0;
        let got: Vec<ClientEvent> =
            futures::executor::block_on(events(script.clone(), options).take(10).collect());
        let texts: Vec<&str> = got.iter().filter_map(text).collect();
        assert_eq!(texts, ["a", "b", "c"]);
        assert_eq!(
            *script.urls.borrow(),
            [
                "http://host:1/api/sessions/s%201/agent-events?after=0",
                "http://host:1/api/sessions/s%201/agent-events?after=2",
                "http://host:1/api/sessions/s%201/agent-events?after=2",
                "http://host:1/api/sessions/s%201/agent-events?after=3",
            ]
        );
        // Data resets the backoff; the 502 doubled it.
        assert_eq!(
            script.sleeps.borrow()[..3],
            [
                Duration::from_millis(500),
                Duration::from_millis(1000),
                Duration::from_millis(500)
            ]
        );
        assert!(matches!(
            got.last(),
            Some(ClientEvent::Stopped(ClientError::Status(404)))
        ));
    }

    #[test]
    fn a_newer_major_version_stops_the_stream() {
        let script = Script::default();
        script.answers.borrow_mut().push_back(Ok(vec![Ok(
            "id: 1\ndata: {\"v\":\"2.0\",\"type\":\"text_delta\"}\n\n".into(),
        )]));
        let got: Vec<ClientEvent> =
            futures::executor::block_on(events(script, Options::new("http://h", "s")).collect());
        assert_eq!(
            got,
            [
                ClientEvent::Connected,
                ClientEvent::Stopped(ClientError::Version("2.0".into()))
            ]
        );
    }

    #[test]
    fn backoff_doubles_up_to_its_cap() {
        let b = Backoff::default();
        assert_eq!(b.delay(0), Duration::from_millis(500));
        assert_eq!(b.delay(3), Duration::from_secs(4));
        assert_eq!(b.delay(40), Duration::from_secs(30));
    }
}
