//! The preview proxy (PRD §6.2 Workspace panel, §7 Security): shows a web
//! app a session's commands started, at `/preview/{session}/{port}/`.
//!
//! It is part of the Ingenious server, which listens on `localhost` only,
//! and it connects only to `127.0.0.1`, on a port a program one of the
//! session's commands started listens on; any other port is refused. HTTP
//! requests and WebSocket connections (for hot reload) are both passed on.
//!
//! A path under the server, rather than a local port of its own per app,
//! keeps every preview on `localhost` behind the one listener and keeps
//! each app's paths apart. Each response is sandboxed (`Content-Security-
//! Policy: sandbox`), so the app's pages never share the Ingenious page's
//! origin, even when opened in a tab of their own.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use axum::{
    body::{Body, Bytes},
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        FromRequestParts, Path, Request, State,
    },
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::any,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::{self, client::IntoClientRequest};

use crate::state::AppState;

/// The most of a request body passed on.
const MAX_BODY_BYTES: usize = 50 * 1024 * 1024;
/// How long a port found to be the session's is trusted before it is
/// looked up again.
const ALLOWED_FOR: Duration = Duration::from_secs(10);
/// What a previewed page may do: run scripts and forms, open windows and
/// download, but never as the Ingenious page's origin.
const SANDBOX: &str = "sandbox allow-scripts allow-forms allow-popups \
    allow-popups-to-escape-sandbox allow-modals allow-downloads";

/// Headers that belong to one connection, never passed on.
const HOP_BY_HOP: [&str; 9] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "host",
];

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/preview/{session}/{port}", any(to_folder))
        .route("/preview/{session}/{port}/", any(proxy_root))
        .route("/preview/{session}/{port}/{*rest}", any(proxy))
}

/// The app's address in the proxy, ending in `/`.
pub fn prefix(session: &str, port: u16) -> String {
    format!("/preview/{session}/{port}/")
}

/// `/preview/s/8000` moves to `/preview/s/8000/`, so the app's relative
/// links resolve under it.
async fn to_folder(Path((session, port)): Path<(String, u16)>) -> Redirect {
    Redirect::permanent(&prefix(&session, port))
}

async fn proxy_root(
    State(state): State<Arc<AppState>>,
    Path((session, port)): Path<(String, u16)>,
    request: Request,
) -> Response {
    serve(&state, session, port, String::new(), request).await
}

async fn proxy(
    State(state): State<Arc<AppState>>,
    Path((session, port, rest)): Path<(String, u16, String)>,
    request: Request,
) -> Response {
    serve(&state, session, port, rest, request).await
}

async fn serve(
    state: &AppState,
    session: String,
    port: u16,
    rest: String,
    request: Request,
) -> Response {
    if !allowed(state, &session, port) {
        return (
            StatusCode::FORBIDDEN,
            format!(
                "Port {port} was not opened by this session's commands, so it is not shown here."
            ),
        )
            .into_response();
    }
    forward(&prefix(&session, port), port, &rest, request).await
}

/// True when `port` is the session's, from a recent look-up or a new one.
fn allowed(state: &AppState, session: &str, port: u16) -> bool {
    static SEEN: OnceLock<Mutex<HashMap<(String, u16), Instant>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Mutex::default);
    let key = (session.to_string(), port);
    if seen
        .lock()
        .unwrap()
        .get(&key)
        .is_some_and(|at| at.elapsed() < ALLOWED_FOR)
    {
        return true;
    }
    let ok = state.agent.preview_allowed(session, port);
    let mut seen = seen.lock().unwrap();
    if ok {
        seen.insert(key, Instant::now());
    } else {
        seen.remove(&key);
    }
    ok
}

/// Passes `request` on to `127.0.0.1:port/rest`, as HTTP or as a
/// WebSocket, and its answer back; `prefix` is where the app is shown.
pub async fn forward(prefix: &str, port: u16, rest: &str, request: Request) -> Response {
    let (mut parts, body) = request.into_parts();
    let query = parts
        .uri
        .query()
        .map(|q| format!("?{q}"))
        .unwrap_or_default();
    let path = format!("/{rest}{query}");
    if is_websocket(&parts.headers) {
        return match WebSocketUpgrade::from_request_parts(&mut parts, &()).await {
            Ok(upgrade) => websocket(upgrade, port, &path, &parts.headers).await,
            Err(rejection) => rejection.into_response(),
        };
    }
    // A preflight from the sandboxed page, whose origin is opaque.
    if parts.method == Method::OPTIONS
        && parts
            .headers
            .contains_key(header::ACCESS_CONTROL_REQUEST_METHOD)
    {
        return preflight(&parts.headers);
    }
    let body = match axum::body::to_bytes(body, MAX_BODY_BYTES).await {
        Ok(body) => body,
        Err(err) => {
            return (StatusCode::PAYLOAD_TOO_LARGE, err.to_string()).into_response();
        }
    };
    http(prefix, port, &path, parts.method, &parts.headers, body).await
}

fn is_websocket(headers: &HeaderMap) -> bool {
    headers
        .get(header::UPGRADE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("websocket"))
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("an HTTP client")
    })
}

async fn http(
    prefix: &str,
    port: u16,
    path: &str,
    method: Method,
    headers: &HeaderMap,
    body: Bytes,
) -> Response {
    let mut request = client().request(method, format!("http://127.0.0.1:{port}{path}"));
    for (name, value) in headers {
        if !HOP_BY_HOP.contains(&name.as_str()) {
            request = request.header(name, value);
        }
    }
    let upstream = match request.body(body).send().await {
        Ok(upstream) => upstream,
        Err(err) => {
            return (
                StatusCode::BAD_GATEWAY,
                format!("Nothing answered on port {port}: {err}"),
            )
                .into_response();
        }
    };
    let mut response = Response::builder().status(upstream.status());
    if let Some(out) = response.headers_mut() {
        for (name, value) in upstream.headers() {
            if HOP_BY_HOP.contains(&name.as_str()) {
                continue;
            }
            if name == header::LOCATION {
                let moved = value
                    .to_str()
                    .map(|v| rewrite_location(v, prefix, port))
                    .ok()
                    .and_then(|v| HeaderValue::from_str(&v).ok());
                out.append(name, moved.unwrap_or_else(|| value.clone()));
            } else {
                out.append(name, value.clone());
            }
        }
        sandbox(out);
    }
    let chunks = futures_util::stream::unfold(upstream, |mut upstream| async move {
        match upstream.chunk().await {
            Ok(Some(chunk)) => Some((Ok::<_, reqwest::Error>(chunk), upstream)),
            Ok(None) => None,
            Err(err) => Some((Err(err), upstream)),
        }
    });
    response
        .body(Body::from_stream(chunks))
        .unwrap_or_else(|err| (StatusCode::BAD_GATEWAY, err.to_string()).into_response())
}

/// Keeps a previewed page off the Ingenious page's origin, and lets it
/// reach its own app from the opaque origin that gives it.
fn sandbox(headers: &mut HeaderMap) {
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(SANDBOX),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("null"),
    );
}

fn preflight(headers: &HeaderMap) -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    let out = response.headers_mut();
    sandbox(out);
    let methods = headers
        .get(header::ACCESS_CONTROL_REQUEST_METHOD)
        .cloned()
        .unwrap_or(HeaderValue::from_static("GET"));
    out.insert(header::ACCESS_CONTROL_ALLOW_METHODS, methods);
    if let Some(asked) = headers.get(header::ACCESS_CONTROL_REQUEST_HEADERS) {
        out.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, asked.clone());
    }
    response
}

/// A redirect inside the app stays in the proxy: its own origin and a path
/// from its root are moved under `prefix`; any other address is left alone.
pub fn rewrite_location(location: &str, prefix: &str, port: u16) -> String {
    for origin in [
        format!("http://127.0.0.1:{port}"),
        format!("http://localhost:{port}"),
        format!("http://[::1]:{port}"),
    ] {
        if let Some(rest) = location.strip_prefix(&origin) {
            if rest.is_empty() || rest.starts_with(['/', '?', '#']) {
                return format!("{prefix}{}", rest.trim_start_matches('/'));
            }
        }
    }
    match location.strip_prefix('/') {
        Some(rest) if !rest.starts_with('/') => format!("{prefix}{rest}"),
        _ => location.to_string(),
    }
}

/// Connects to the app's WebSocket, then joins the browser's to it.
async fn websocket(
    upgrade: WebSocketUpgrade,
    port: u16,
    path: &str,
    headers: &HeaderMap,
) -> Response {
    let Ok(mut request) = format!("ws://127.0.0.1:{port}{path}").into_client_request() else {
        return (StatusCode::BAD_REQUEST, "not a WebSocket address").into_response();
    };
    if let Some(protocols) = headers.get(header::SEC_WEBSOCKET_PROTOCOL) {
        request
            .headers_mut()
            .insert(header::SEC_WEBSOCKET_PROTOCOL, protocols.clone());
    }
    let (app, answer) = match tokio_tungstenite::connect_async(request).await {
        Ok(connected) => connected,
        Err(err) => {
            return (
                StatusCode::BAD_GATEWAY,
                format!("The app on port {port} did not take the WebSocket: {err}"),
            )
                .into_response();
        }
    };
    let protocol = answer
        .headers()
        .get(header::SEC_WEBSOCKET_PROTOCOL)
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let upgrade = match protocol {
        Some(protocol) => upgrade.protocols([protocol]),
        None => upgrade,
    };
    upgrade.on_upgrade(move |browser| join(browser, app))
}

type AppSocket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Passes messages both ways until either side closes.
async fn join(browser: WebSocket, app: AppSocket) {
    let (mut to_browser, mut from_browser) = browser.split();
    let (mut to_app, mut from_app) = app.split();
    let up = async {
        while let Some(Ok(message)) = from_browser.next().await {
            let Some(message) = to_app_message(message) else {
                continue;
            };
            let close = message.is_close();
            if to_app.send(message).await.is_err() || close {
                break;
            }
        }
        let _ = to_app.close().await;
    };
    let down = async {
        while let Some(Ok(message)) = from_app.next().await {
            let Some(message) = to_browser_message(message) else {
                continue;
            };
            let close = matches!(message, Message::Close(_));
            if to_browser.send(message).await.is_err() || close {
                break;
            }
        }
        let _ = to_browser.close().await;
    };
    tokio::select! {
        _ = up => {}
        _ = down => {}
    }
}

/// A browser's message as the app gets it; pings are answered on each
/// side by itself.
fn to_app_message(message: Message) -> Option<tungstenite::Message> {
    Some(match message {
        Message::Text(text) => tungstenite::Message::text(text.as_str()),
        Message::Binary(data) => tungstenite::Message::binary(data),
        Message::Close(frame) => {
            tungstenite::Message::Close(frame.map(|f| tungstenite::protocol::CloseFrame {
                code: f.code.into(),
                reason: f.reason.as_str().into(),
            }))
        }
        Message::Ping(_) | Message::Pong(_) => return None,
    })
}

fn to_browser_message(message: tungstenite::Message) -> Option<Message> {
    Some(match message {
        tungstenite::Message::Text(text) => Message::text(text.as_str()),
        tungstenite::Message::Binary(data) => Message::binary(data),
        tungstenite::Message::Close(frame) => Message::Close(frame.map(|f| CloseFrame {
            code: f.code.into(),
            reason: f.reason.as_str().into(),
        })),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        process::{Child, Command, Stdio},
    };

    use agent::{model::ModelClient, Agent};
    use axum::http::HeaderName;
    use services::EventService;

    fn name(text: &'static str) -> HeaderName {
        HeaderName::from_static(text)
    }

    #[test]
    fn redirects_inside_the_app_stay_in_the_proxy() {
        let p = "/preview/s1/8000/";
        assert_eq!(rewrite_location("/sub/", p, 8000), "/preview/s1/8000/sub/");
        assert_eq!(
            rewrite_location("http://127.0.0.1:8000/a?b=1", p, 8000),
            "/preview/s1/8000/a?b=1"
        );
        assert_eq!(rewrite_location("http://localhost:8000", p, 8000), p);
        assert_eq!(rewrite_location("sub/", p, 8000), "sub/");
        assert_eq!(
            rewrite_location("https://example.com/x", p, 8000),
            "https://example.com/x"
        );
        assert_eq!(
            rewrite_location("//cdn.example/x", p, 8000),
            "//cdn.example/x"
        );
        assert_eq!(
            rewrite_location("http://127.0.0.1:80001/x", p, 8000),
            "http://127.0.0.1:80001/x"
        );
    }

    struct NoModel;
    impl ModelClient for NoModel {
        fn stream(
            &self,
            _: agent::model::ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<agent::model::ModelEvent, agent::model::ModelError>>
        {
            tokio::sync::mpsc::channel(1).1
        }
    }

    async fn start() -> String {
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(NoModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, router().with_state(state))
                .await
                .unwrap();
        });
        format!("http://{addr}")
    }

    /// A web server a session's command started: `python3 -m http.server`
    /// in a folder with an index page and a `sub` folder, with the
    /// session's id in its environment.
    struct App {
        child: Child,
        port: u16,
        dir: std::path::PathBuf,
    }

    impl Drop for App {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn app(session: &str) -> App {
        let dir = std::env::temp_dir().join(format!("ig-preview-{}-{session}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("index.html"), "hello preview").unwrap();
        std::fs::write(dir.join("sub/index.html"), "in sub").unwrap();
        let mut child = Command::new("python3")
            .args(["-u", "-m", "http.server", "0", "--bind", "127.0.0.1"])
            .current_dir(&dir)
            .env(agent::preview::SESSION_ENV, session)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("python3 runs");
        // "Serving HTTP on 127.0.0.1 port 41234 (http://127.0.0.1:41234/) ..."
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let port = line
            .split(" port ")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|p| p.parse().ok())
            .expect("the server's port");
        App { child, port, dir }
    }

    fn no_redirects() -> reqwest::Client {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap()
    }

    #[tokio::test]
    async fn a_port_the_session_opened_is_shown_through_the_server() {
        let base = start().await;
        let app = app("sess-shown");
        let client = no_redirects();

        let page = client
            .get(format!("{base}/preview/sess-shown/{}/", app.port))
            .send()
            .await
            .unwrap();
        assert_eq!(page.status(), 200);
        assert_eq!(
            page.headers()[name("content-security-policy")],
            HeaderValue::from_static(SANDBOX)
        );
        assert_eq!(page.text().await.unwrap(), "hello preview");

        // A folder without its slash redirects inside the proxy.
        let moved = client
            .get(format!("{base}/preview/sess-shown/{}/sub", app.port))
            .send()
            .await
            .unwrap();
        assert_eq!(moved.status(), 301);
        assert_eq!(
            moved.headers()[header::LOCATION],
            format!("/preview/sess-shown/{}/sub/", app.port).as_str()
        );
        let sub = client
            .get(format!("{base}/preview/sess-shown/{}/sub/", app.port))
            .send()
            .await
            .unwrap();
        assert_eq!(sub.text().await.unwrap(), "in sub");

        let bare = client
            .get(format!("{base}/preview/sess-shown/{}", app.port))
            .send()
            .await
            .unwrap();
        assert_eq!(bare.status(), 308);
        assert_eq!(
            bare.headers()[header::LOCATION],
            format!("/preview/sess-shown/{}/", app.port).as_str()
        );
    }

    #[tokio::test]
    async fn a_port_the_session_did_not_open_is_refused() {
        let base = start().await;
        let app = app("sess-owner");
        // Another session's app.
        let other = reqwest::get(format!("{base}/preview/sess-else/{}/", app.port))
            .await
            .unwrap();
        assert_eq!(other.status(), 403);
        assert!(other
            .text()
            .await
            .unwrap()
            .contains("not opened by this session"));
        // A port no session's command opened, such as this test's own.
        let own = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = own.local_addr().unwrap().port();
        let refused = reqwest::get(format!("{base}/preview/sess-owner/{port}/"))
            .await
            .unwrap();
        assert_eq!(refused.status(), 403);
    }

    // The handshake callback's error type is tungstenite's own.
    #[allow(clippy::result_large_err)]
    #[tokio::test]
    async fn a_websocket_is_passed_both_ways() {
        // An echo app, reached through `forward` without the session check.
        let echo = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = echo.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (stream, _) = echo.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_hdr_async(
                stream,
                |req: &tungstenite::handshake::server::Request,
                 mut res: tungstenite::handshake::server::Response| {
                    assert_eq!(req.uri().path(), "/hmr");
                    assert_eq!(req.uri().query(), Some("t=1"));
                    res.headers_mut()
                        .insert("sec-websocket-protocol", "vite-hmr".parse().unwrap());
                    Ok(res)
                },
            )
            .await
            .unwrap();
            while let Some(Ok(msg)) = ws.next().await {
                if msg.is_text() {
                    let reply = format!("echo {}", msg.to_text().unwrap());
                    ws.send(tungstenite::Message::text(reply)).await.unwrap();
                }
            }
        });
        let router = Router::new().route(
            "/w/{*rest}",
            any(
                move |Path(rest): Path<String>, request: Request| async move {
                    forward("/w/", port, &rest, request).await
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        let mut request = format!("ws://{addr}/w/hmr?t=1")
            .into_client_request()
            .unwrap();
        request
            .headers_mut()
            .insert("sec-websocket-protocol", "vite-hmr".parse().unwrap());
        let (mut ws, answer) = tokio_tungstenite::connect_async(request).await.unwrap();
        assert_eq!(answer.headers()["sec-websocket-protocol"], "vite-hmr");
        ws.send(tungstenite::Message::text("reload")).await.unwrap();
        let reply = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(reply.to_text().unwrap(), "echo reload");
    }
}
