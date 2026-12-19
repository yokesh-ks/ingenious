//! The one handle views use to reach a host. It does not know whether the
//! host runs in this process's machine or on a paired one: it only has a
//! base URL and a socket.

use futures::{channel::mpsc, future::LocalBoxFuture, stream::StreamExt};
use protocol::{
    HANDSHAKE_PATH, Handshake, HandshakeReply, HostInfo, Mismatch, Negotiated, PROTOCOL_PATH,
    SOCKET_PATH, SocketMessage, types::ClientMessage,
};
use serde::{Serialize, de::DeserializeOwned};

use crate::connection::{self, Backoff, Client, Connector, Event, LinkError};

/// Why a call to the host failed.
#[derive(Debug)]
pub enum HostError {
    /// The request did not reach the host, or its answer did not decode.
    Http(String),
    /// The host answered with an error status.
    Status(u16, String),
    /// The host speaks a protocol version this UI cannot.
    Mismatch(Mismatch),
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Http(e) => write!(f, "could not reach the host: {e}"),
            Self::Status(code, body) => write!(f, "the host answered {code}: {body}"),
            Self::Mismatch(m) => m.fmt(f),
        }
    }
}

impl std::error::Error for HostError {}

impl HostError {
    /// The host's error body, when it answered with one: its English text,
    /// and the code and values a UI shows in the user's language.
    pub fn api_error(&self) -> Option<protocol::types::ApiError> {
        match self {
            Self::Status(_, body) => serde_json::from_str(body).ok(),
            _ => None,
        }
    }
}

impl From<reqwest::Error> for HostError {
    fn from(e: reqwest::Error) -> Self {
        Self::Http(e.to_string())
    }
}

/// What the host's socket tells the UI.
#[derive(Clone, Debug)]
pub enum HostEvent {
    /// The socket opened; see [`Event::Connected`].
    Connected { resumed: bool },
    /// The socket closed; the connection retries by itself.
    Disconnected,
    /// A message from the host.
    Message(Box<SocketMessage>),
    /// A message this UI does not understand, kept so a newer host does
    /// not break an older UI.
    Unknown(String),
}

impl From<Event> for HostEvent {
    fn from(event: Event) -> Self {
        match event {
            Event::Connected { resumed } => Self::Connected { resumed },
            Event::Disconnected => Self::Disconnected,
            Event::Message(text) => match serde_json::from_str(&text) {
                Ok(message) => Self::Message(Box::new(message)),
                Err(_) => Self::Unknown(text),
            },
        }
    }
}

/// The socket address for a host at `base` (`http://h:3000` becomes
/// `ws://h:3000/ws`).
pub fn socket_url(base: &str) -> String {
    ws_url(base, SOCKET_PATH)
}

/// The socket address for a paired device: the host checks its `token`
/// on the address, since a browser cannot set headers on a WebSocket.
pub fn socket_url_as(base: &str, token: Option<&str>) -> String {
    let url = socket_url(base);
    match token {
        Some(token) => format!("{url}?access_token={}", urlencoding_min(token)),
        None => url,
    }
}

/// Escapes what a query value cannot hold as it is. Tokens are hex, so
/// this is only a guard.
fn urlencoding_min(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// The WebSocket address of `path` on the host at `base`.
pub fn ws_url(base: &str, path: &str) -> String {
    let base = base.trim_end_matches('/');
    let rest = if let Some(rest) = base.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = base.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        base.to_owned()
    };
    format!("{rest}{path}")
}

/// A connection to one host. Cheap to clone.
#[derive(Clone)]
pub struct Host {
    base: String,
    http: reqwest::Client,
    socket: Client,
    /// A paired device's token, sent with every request as
    /// `Authorization: Bearer`; none on this machine.
    token: Option<String>,
}

impl Host {
    /// Connect to the host at `base` with `connector`'s sockets. Returns
    /// the host, its events and the driver the caller spawns.
    pub fn connect<C: Connector>(
        connector: C,
        base: impl Into<String>,
        backoff: Backoff,
    ) -> (
        Self,
        mpsc::UnboundedReceiver<HostEvent>,
        LocalBoxFuture<'static, ()>,
    ) {
        Self::connect_as(connector, base, None, backoff)
    }

    /// Like [`Host::connect`], as the paired device `token` names when one
    /// is given: every request and the socket carry it.
    pub fn connect_as<C: Connector>(
        connector: C,
        base: impl Into<String>,
        token: Option<String>,
        backoff: Backoff,
    ) -> (
        Self,
        mpsc::UnboundedReceiver<HostEvent>,
        LocalBoxFuture<'static, ()>,
    ) {
        let base = base.into().trim_end_matches('/').to_owned();
        let (socket, raw, driver) =
            connection::connect(connector, socket_url_as(&base, token.as_deref()), backoff);
        let (events, rx) = mpsc::unbounded();
        let forward = async move {
            let mut raw = raw;
            while let Some(event) = raw.next().await {
                if events.unbounded_send(HostEvent::from(event)).is_err() {
                    break;
                }
            }
        };
        let driver = Box::pin(async move {
            futures::join!(driver, forward);
        });
        (
            Self {
                base,
                http: reqwest::Client::new(),
                socket,
                token,
            },
            rx,
            driver,
        )
    }

    /// The same host, sending a paired device's `token` with every request.
    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let request = self.http.request(method, format!("{}{path}", self.base));
        match &self.token {
            Some(token) => request.bearer_auth(token),
            None => request,
        }
    }

    /// The host's base URL.
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Opens a socket to `path` on this host that keeps binary frames,
    /// such as a terminal's (`/api/sessions/{id}/terminal?tab=…`).
    pub fn open_frames(
        &self,
        path: &str,
    ) -> LocalBoxFuture<
        'static,
        Result<(crate::connection::Outgoing, crate::frames::FrameIncoming), LinkError>,
    > {
        crate::frames::open(&ws_url(&self.base, path))
    }

    /// Shake hands with the host: agree on a version and learn which remote
    /// capabilities it grants. A host from before the handshake is asked
    /// only for its protocol, and grants nothing.
    pub async fn negotiate(&self) -> Result<Negotiated, HostError> {
        match self
            .post::<_, HandshakeReply>(HANDSHAKE_PATH, &Handshake::current())
            .await
        {
            Ok(reply) => {
                let mut agreed = protocol::negotiate(&reply.host).map_err(HostError::Mismatch)?;
                agreed.granted = reply.granted;
                Ok(agreed)
            }
            Err(HostError::Status(404 | 405, _)) => {
                let info: HostInfo = self.get(PROTOCOL_PATH).await?;
                protocol::negotiate(&info).map_err(HostError::Mismatch)
            }
            Err(e) => Err(e),
        }
    }

    /// Sends `method` to `path` with a local API `key` in place of the
    /// device token, and hands back the status and body whatever the
    /// status (Issue #480: the Local API playground shows an error answer
    /// as the answer).
    pub async fn try_with_key(
        &self,
        method: &str,
        path: &str,
        key: &str,
        body: Option<String>,
    ) -> Result<(u16, String), HostError> {
        let method = reqwest::Method::from_bytes(method.as_bytes())
            .map_err(|e| HostError::Http(e.to_string()))?;
        let mut request = self
            .http
            .request(method, format!("{}{path}", self.base))
            .bearer_auth(key);
        if let Some(body) = body {
            request = request
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body);
        }
        let response = request.send().await?;
        let status = response.status().as_u16();
        let text = response.text().await?;
        Ok((status, text))
    }

    /// `GET` a JSON resource at `path` (for example `/api/sessions`).
    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, HostError> {
        let response = self.request(reqwest::Method::GET, path).send().await?;
        Self::decode(response).await
    }

    /// `POST` `body` as JSON to `path` and decode the JSON answer.
    pub async fn post<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, HostError> {
        let response = self
            .request(reqwest::Method::POST, path)
            .json(body)
            .send()
            .await?;
        Self::decode(response).await
    }

    /// `PUT` `body` as JSON to `path` and decode the JSON answer.
    pub async fn put<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, HostError> {
        let response = self
            .request(reqwest::Method::PUT, path)
            .json(body)
            .send()
            .await?;
        Self::decode(response).await
    }

    /// `PUT` raw `bytes` to `path`, as a file upload, and decode the JSON
    /// answer.
    pub async fn put_bytes<T: DeserializeOwned>(
        &self,
        path: &str,
        bytes: Vec<u8>,
    ) -> Result<T, HostError> {
        let response = self
            .request(reqwest::Method::PUT, path)
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(bytes)
            .send()
            .await?;
        Self::decode(response).await
    }

    /// `PATCH` `body` as JSON to `path` and decode the JSON answer.
    pub async fn patch<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, HostError> {
        let response = self
            .request(reqwest::Method::PATCH, path)
            .json(body)
            .send()
            .await?;
        Self::decode(response).await
    }

    /// POSTs with no body to an action that answers with none, such as
    /// marking an inbox event read.
    pub async fn post_empty(&self, path: &str) -> Result<(), HostError> {
        let response = self.request(reqwest::Method::POST, path).send().await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(HostError::Status(status.as_u16(), body));
        }
        Ok(())
    }

    /// POSTs with no body to an action that answers with JSON, such as
    /// testing a provider's key.
    pub async fn post_for<T: DeserializeOwned>(&self, path: &str) -> Result<T, HostError> {
        let response = self.request(reqwest::Method::POST, path).send().await?;
        Self::decode(response).await
    }

    /// `DELETE` the resource at `path`, reading the JSON it answers with.
    pub async fn delete_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, HostError> {
        let response = self.request(reqwest::Method::DELETE, path).send().await?;
        Self::decode(response).await
    }

    /// `DELETE` the resource at `path`, ignoring any answer body.
    pub async fn delete(&self, path: &str) -> Result<(), HostError> {
        let response = self.request(reqwest::Method::DELETE, path).send().await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(HostError::Status(status.as_u16(), body));
        }
        Ok(())
    }

    async fn decode<T: DeserializeOwned>(response: reqwest::Response) -> Result<T, HostError> {
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(HostError::Status(status.as_u16(), body));
        }
        Ok(response.json().await?)
    }

    /// Send `message` on the socket now, or once it reconnects.
    pub fn send(&self, message: &ClientMessage) {
        if let Ok(text) = serde_json::to_string(message) {
            self.socket.send(text);
        }
    }

    /// Send `message` now and after every reconnect until
    /// [`Host::unsubscribe`] with the same `key`.
    pub fn subscribe(&self, key: impl Into<String>, message: &ClientMessage) {
        if let Ok(text) = serde_json::to_string(message) {
            self.socket.subscribe(key, text);
        }
    }

    /// Stop re-sending the subscription `key`.
    pub fn unsubscribe(&self, key: impl Into<String>) {
        self.socket.unsubscribe(key);
    }

    /// Close the socket for good.
    pub fn close(&self) {
        self.socket.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_body_is_read_with_its_code() {
        let coded = HostError::Status(
            404,
            r#"{"error":"no skill x","code":"skill_not_found","params":{"id":"x"}}"#.into(),
        );
        let body = coded.api_error().unwrap();
        assert_eq!(body.code.as_deref(), Some("skill_not_found"));
        assert_eq!(body.params["id"], "x");
        let plain = HostError::Status(500, r#"{"error":"boom"}"#.into());
        assert_eq!(plain.api_error().unwrap().code, None);
        assert!(
            HostError::Status(502, "Bad Gateway".into())
                .api_error()
                .is_none()
        );
        assert!(HostError::Http("down".into()).api_error().is_none());
    }

    #[test]
    fn socket_url_follows_the_scheme() {
        assert_eq!(
            socket_url("http://localhost:3000"),
            "ws://localhost:3000/ws"
        );
        assert_eq!(socket_url("https://h.example/"), "wss://h.example/ws");
        assert_eq!(
            ws_url("http://h:1", "/api/sessions/s/terminal"),
            "ws://h:1/api/sessions/s/terminal"
        );
    }

    #[test]
    fn a_paired_device_names_its_token_on_the_socket_address() {
        assert_eq!(socket_url_as("http://h:1", None), "ws://h:1/ws");
        assert_eq!(
            socket_url_as("https://h", Some("ab12")),
            "wss://h/ws?access_token=ab12"
        );
        assert_eq!(
            socket_url_as("http://h", Some("a b")),
            "ws://h/ws?access_token=a%20b"
        );
    }

    #[test]
    fn unknown_messages_are_kept_not_dropped() {
        let event = HostEvent::from(Event::Message(r#"{"type":"from_the_future"}"#.into()));
        assert!(matches!(event, HostEvent::Unknown(t) if t.contains("from_the_future")));
    }
}
