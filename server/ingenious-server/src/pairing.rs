//! Pairing another device with this host (PRD 2.0 §15 Settings → Pairing,
//! §5 Security): a one-time code shown as a link and a QR code, the switch
//! that lets other devices on the local network reach the host, and the
//! guard that asks those devices for a paired device's token.

use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket},
    sync::{Arc, Mutex, OnceLock},
};

use api_types::{NetworkAccess, NetworkRequest, PairRequest, PairedDevice, PairingStatus};
use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header::AUTHORIZATION, Method, StatusCode},
    middleware::Next,
    response::Response,
    routing::{get, post, put},
    Extension, Json, Router,
};
use sha2::{Digest, Sha256};
use tokio::task::JoinHandle;

use crate::{projects::ApiFailure, state::AppState};

/// How long a pairing code works.
pub const CODE_TTL_MS: i64 = 10 * 60 * 1000;

/// The saved choice of who can reach the host.
const NETWORK_SETTING: &str = "pairing.network";

/// The path a device posts its code to.
const CLAIM_PATH: &str = "/api/pairing/claim";

struct Code {
    secret: String,
    expires_at: i64,
}

struct Lan {
    addr: SocketAddr,
    task: JoinHandle<()>,
}

/// The pairing code, the network switch and what the LAN listener serves.
pub struct Pairing {
    port: u16,
    ttl_ms: i64,
    code: Mutex<Option<Code>>,
    lan: tokio::sync::Mutex<Option<Lan>>,
    app: OnceLock<Router>,
    lan_ip: fn() -> Option<IpAddr>,
}

impl Pairing {
    pub fn new(port: u16) -> Arc<Self> {
        Self::with(port, CODE_TTL_MS, local_ip)
    }

    fn with(port: u16, ttl_ms: i64, lan_ip: fn() -> Option<IpAddr>) -> Arc<Self> {
        Arc::new(Self {
            port,
            ttl_ms,
            code: Mutex::new(None),
            lan: tokio::sync::Mutex::new(None),
            app: OnceLock::new(),
            lan_ip,
        })
    }

    /// The whole app, which the LAN listener serves when it is on.
    pub fn set_app(&self, app: Router) {
        let _ = self.app.set(app);
    }

    /// The current code, or a new one when there is none or it expired.
    fn current(&self, now: i64) -> (String, i64) {
        let mut code = self.code.lock().unwrap_or_else(|e| e.into_inner());
        match code.as_ref() {
            Some(c) if c.expires_at > now => (c.secret.clone(), c.expires_at),
            _ => self.replace(&mut code, now),
        }
    }

    fn refresh(&self, now: i64) -> (String, i64) {
        let mut code = self.code.lock().unwrap_or_else(|e| e.into_inner());
        self.replace(&mut code, now)
    }

    fn replace(&self, code: &mut Option<Code>, now: i64) -> (String, i64) {
        let secret = random_hex(24);
        let expires_at = now + self.ttl_ms;
        *code = Some(Code {
            secret: secret.clone(),
            expires_at,
        });
        (secret, expires_at)
    }

    /// Uses up `given` when it is the current, unexpired code.
    fn take(&self, given: &str, now: i64) -> bool {
        let mut code = self.code.lock().unwrap_or_else(|e| e.into_inner());
        let ok = code
            .as_ref()
            .is_some_and(|c| c.expires_at > now && same(c.secret.as_bytes(), given.as_bytes()));
        if ok {
            *code = None;
        }
        ok
    }

    /// Opens or closes the listener on the local network address.
    pub async fn set_network(&self, network: NetworkAccess) -> Result<(), String> {
        let mut lan = self.lan.lock().await;
        match network {
            NetworkAccess::Loopback => {
                if let Some(open) = lan.take() {
                    open.task.abort();
                }
                Ok(())
            }
            NetworkAccess::Lan => {
                if lan.is_some() {
                    return Ok(());
                }
                let ip = (self.lan_ip)().ok_or("no local network address found")?;
                let app = self
                    .app
                    .get()
                    .cloned()
                    .ok_or("the server is still starting")?;
                let listener = tokio::net::TcpListener::bind((ip, self.port))
                    .await
                    .map_err(|e| format!("could not listen on {ip}:{}: {e}", self.port))?;
                let addr = listener.local_addr().map_err(|e| e.to_string())?;
                tracing::info!("ingenious server also listening on http://{addr}");
                let task = tokio::spawn(async move {
                    let service = app.into_make_service_with_connect_info::<SocketAddr>();
                    if let Err(e) = axum::serve(listener, service).await {
                        tracing::error!(error = %e, "local network listener stopped");
                    }
                });
                *lan = Some(Lan { addr, task });
                Ok(())
            }
        }
    }

    async fn network(&self) -> (NetworkAccess, Option<SocketAddr>) {
        match self.lan.lock().await.as_ref() {
            Some(open) => (NetworkAccess::Lan, Some(open.addr)),
            None => (NetworkAccess::Loopback, None),
        }
    }
}

/// The address of the network card that would reach the internet, found
/// without sending anything.
fn local_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(("192.0.2.1", 9)).ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

fn random_hex(bytes: usize) -> String {
    use ring::rand::SecureRandom;
    let mut buf = vec![0u8; bytes];
    ring::rand::SystemRandom::new()
        .fill(&mut buf)
        .expect("the system's random source works");
    hex(&buf)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The SHA-256 of a device token, as stored.
fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// Compares two secrets in time that does not depend on where they differ.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/pairing", get(status))
        .route("/api/pairing/refresh", post(refresh))
        .route("/api/pairing/network", put(network))
        .route(CLAIM_PATH, post(claim))
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

fn failure(err: impl std::fmt::Display) -> ApiFailure {
    tracing::error!(error = %err, "pairing");
    ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, err.to_string())
}

async fn describe(
    state: &AppState,
    pairing: &Pairing,
    (secret, expires_at): (String, i64),
) -> ApiResult<PairingStatus> {
    let (network, lan) = pairing.network().await;
    let base = match lan {
        Some(addr) => format!("http://{addr}"),
        None => format!("http://127.0.0.1:{}", pairing.port),
    };
    let mut addresses = vec![format!("http://127.0.0.1:{}", pairing.port)];
    if let Some(addr) = lan {
        addresses.push(format!("http://{addr}"));
    }
    let devices = db::devices::list_devices(&state.db)
        .await
        .map_err(failure)?
        .iter()
        .filter(|d| d.revoked_at.is_none())
        .count() as u32;
    Ok(Json(PairingStatus {
        link: format!("{base}/pair?code={secret}"),
        expires_at,
        network,
        addresses,
        devices,
    }))
}

async fn status(
    State(state): State<Arc<AppState>>,
    Extension(pairing): Extension<Arc<Pairing>>,
) -> ApiResult<PairingStatus> {
    let code = pairing.current(services::projects::now_ms());
    describe(&state, &pairing, code).await
}

async fn refresh(
    State(state): State<Arc<AppState>>,
    Extension(pairing): Extension<Arc<Pairing>>,
) -> ApiResult<PairingStatus> {
    let code = pairing.refresh(services::projects::now_ms());
    describe(&state, &pairing, code).await
}

async fn network(
    State(state): State<Arc<AppState>>,
    Extension(pairing): Extension<Arc<Pairing>>,
    Json(body): Json<NetworkRequest>,
) -> ApiResult<PairingStatus> {
    pairing
        .set_network(body.network)
        .await
        .map_err(|e| ApiFailure::new(StatusCode::CONFLICT, e))?;
    let saved = match body.network {
        NetworkAccess::Loopback => "loopback",
        NetworkAccess::Lan => "lan",
    };
    db::set_setting(&state.db, NETWORK_SETTING, saved)
        .await
        .map_err(failure)?;
    let code = pairing.current(services::projects::now_ms());
    describe(&state, &pairing, code).await
}

async fn claim(
    State(state): State<Arc<AppState>>,
    Extension(pairing): Extension<Arc<Pairing>>,
    Json(body): Json<PairRequest>,
) -> ApiResult<PairedDevice> {
    let now = services::projects::now_ms();
    if !pairing.take(&body.code, now) {
        return Err(ApiFailure::new(
            StatusCode::FORBIDDEN,
            "this pairing code is wrong or has expired; refresh it on the host",
        ));
    }
    let name = body.name.trim();
    let name = if name.is_empty() { "Device" } else { name };
    let device_id = random_hex(16);
    let token = random_hex(32);
    db::devices::add_device(&state.db, &device_id, name, &token_hash(&token), now)
        .await
        .map_err(failure)?;
    Ok(Json(PairedDevice { device_id, token }))
}

/// Opens the local network listener at startup when the user left it on.
pub async fn restore(state: &AppState, pairing: &Pairing) {
    if let Ok(Some(saved)) = db::get_setting(&state.db, NETWORK_SETTING).await {
        if saved == "lan" {
            if let Err(e) = pairing.set_network(NetworkAccess::Lan).await {
                tracing::warn!("could not reopen the local network listener: {e}");
            }
        }
    }
}

/// Whether a request from another device may go through without a token:
/// the app's own files, pairing itself, the protocol handshake and shared
/// sessions, which carry their own secret.
fn open(method: &Method, path: &str) -> bool {
    let guarded = path == "/ws" || path.starts_with("/api/") || path.starts_with("/preview/");
    !guarded
        || (method == Method::POST && path == CLAIM_PATH)
        || path == protocol::PROTOCOL_PATH
        || path.starts_with("/api/shared/")
}

fn bearer(req: &Request) -> Option<String> {
    if let Some(value) = req.headers().get(AUTHORIZATION) {
        return value
            .to_str()
            .ok()
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::to_owned);
    }
    // A browser cannot set headers on a WebSocket or an event stream.
    req.uri()
        .query()?
        .split('&')
        .find_map(|pair| pair.strip_prefix("access_token=").map(str::to_owned))
}

/// Lets this machine through, and asks every other device for a paired
/// device's token.
pub async fn guard(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| *addr);
    allowed(&state, peer, req.method(), req.uri().path(), bearer(&req)).await?;
    Ok(next.run(req).await)
}

async fn allowed(
    state: &AppState,
    peer: Option<SocketAddr>,
    method: &Method,
    path: &str,
    token: Option<String>,
) -> Result<(), StatusCode> {
    let local = peer.is_none_or(|addr| addr.ip().is_loopback());
    if local || open(method, path) {
        return Ok(());
    }
    let token = token.ok_or(StatusCode::UNAUTHORIZED)?;
    let device = db::devices::device_by_token(&state.db, &token_hash(&token))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let _ = db::devices::touch_device(&state.db, &device.id, services::projects::now_ms()).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedules::tests::state_with;
    use crate::schedules::tests::Done;
    use serde_json::{json, Value};

    fn app(state: Arc<AppState>, pairing: Arc<Pairing>) -> Router {
        let inner: Router = router()
            .route("/api/projects", get(|| async { "projects" }))
            .layer(axum::middleware::from_fn_with_state(state.clone(), guard))
            .layer(Extension(pairing.clone()))
            .with_state(state);
        pairing.set_app(inner.clone());
        inner
    }

    async fn serve(app: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let service = app.into_make_service_with_connect_info::<SocketAddr>();
        tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
        format!("http://{addr}")
    }

    async fn json(method: reqwest::Method, url: &str, body: Value) -> (StatusCode, Value) {
        let res = reqwest::Client::new()
            .request(method, url)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = StatusCode::from_u16(res.status().as_u16()).unwrap();
        (status, res.json().await.unwrap_or(Value::Null))
    }

    fn code_of(status: &Value) -> String {
        let link = status["link"].as_str().unwrap();
        link.split("code=").nth(1).unwrap().to_owned()
    }

    #[test]
    fn a_code_expires_and_refresh_issues_a_new_one() {
        let pairing = Pairing::with(3000, 1000, || None);
        let (first, expires) = pairing.current(0);
        assert_eq!(expires, 1000);
        assert_eq!(pairing.current(500).0, first, "still the same code");
        assert_ne!(
            pairing.current(1000).0,
            first,
            "an expired code is replaced"
        );
        let (now_code, _) = pairing.current(1000);
        assert_ne!(pairing.refresh(1001).0, now_code, "refresh replaces it");
        assert!(!pairing.take("wrong", 1002));
    }

    #[tokio::test]
    async fn a_device_using_the_link_is_paired_once() {
        let state = state_with(Arc::new(Done)).await;
        let pairing = Pairing::with(0, CODE_TTL_MS, || None);
        let base = serve(app(state.clone(), pairing)).await;

        let (ok, status) = json(
            reqwest::Method::GET,
            &format!("{base}/api/pairing"),
            json!({}),
        )
        .await;
        assert_eq!(ok, StatusCode::OK);
        assert_eq!(status["network"], "loopback");
        assert_eq!(status["devices"], 0);
        let code = code_of(&status);

        let claim = format!("{base}{CLAIM_PATH}");
        let (ok, paired) = json(
            reqwest::Method::POST,
            &claim,
            json!({"code": code, "name": "Phone"}),
        )
        .await;
        assert_eq!(ok, StatusCode::OK);
        let token = paired["token"].as_str().unwrap();
        assert_eq!(token.len(), 64);
        let row = db::devices::device_by_token(&state.db, &token_hash(token))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.name, "Phone");

        let (again, _) = json(
            reqwest::Method::POST,
            &claim,
            json!({"code": code, "name": "Other"}),
        )
        .await;
        assert_eq!(again, StatusCode::FORBIDDEN, "a code works once");

        let (_, status) = json(
            reqwest::Method::GET,
            &format!("{base}/api/pairing"),
            json!({}),
        )
        .await;
        assert_eq!(status["devices"], 1);
        assert_ne!(code_of(&status), code);
    }

    #[test]
    fn another_device_needs_a_token_for_the_api_but_not_the_app() {
        assert!(open(&Method::GET, "/"));
        assert!(open(&Method::GET, "/pair"));
        assert!(open(&Method::POST, CLAIM_PATH));
        assert!(open(&Method::GET, protocol::PROTOCOL_PATH));
        assert!(open(&Method::GET, "/api/shared/abc"));
        assert!(!open(&Method::GET, "/api/projects"));
        assert!(!open(&Method::GET, "/api/pairing"));
        assert!(!open(&Method::GET, "/ws"));
        assert!(!open(&Method::GET, "/preview/s/3000/"));
    }

    #[tokio::test]
    async fn the_network_switch_opens_and_closes_a_guarded_listener() {
        let state = state_with(Arc::new(Done)).await;
        // A free port on 127.0.0.1 doubles as this machine's "LAN" port on
        // 127.0.0.2, so the test needs no network card.
        let port = {
            let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            probe.local_addr().unwrap().port()
        };
        let pairing = Pairing::with(port, CODE_TTL_MS, || Some(IpAddr::from([127, 0, 0, 2])));
        let base = serve(app(state.clone(), pairing)).await;
        let net = format!("{base}/api/pairing/network");

        let (ok, status) = json(reqwest::Method::PUT, &net, json!({"network": "lan"})).await;
        if ok == StatusCode::CONFLICT {
            // Some systems route only 127.0.0.1; nothing more to check.
            assert!(status.to_string().contains("could not listen"), "{status}");
            return;
        }
        assert_eq!(ok, StatusCode::OK, "{status}");
        assert_eq!(status["network"], "lan");
        let lan = format!("http://127.0.0.2:{port}");
        assert_eq!(status["addresses"][1], lan);
        assert!(status["link"].as_str().unwrap().starts_with(&lan));
        assert_eq!(
            db::get_setting(&state.db, NETWORK_SETTING)
                .await
                .unwrap()
                .as_deref(),
            Some("lan")
        );

        // 127.0.0.2 is loopback too, so the guard lets it through; the
        // check that matters is that the listener serves the same app.
        let projects = reqwest::get(format!("{lan}/api/projects")).await.unwrap();
        assert_eq!(projects.status().as_u16(), 200);

        let (ok, status) = json(reqwest::Method::PUT, &net, json!({"network": "loopback"})).await;
        assert_eq!(ok, StatusCode::OK);
        assert_eq!(status["network"], "loopback");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(reqwest::get(format!("{lan}/api/projects")).await.is_err());
    }

    #[tokio::test]
    async fn the_guard_refuses_a_remote_peer_without_a_paired_token() {
        let state = state_with(Arc::new(Done)).await;
        let remote = Some(SocketAddr::from(([192, 168, 1, 20], 5000)));
        let get = Method::GET;
        let path = "/api/projects";
        assert_eq!(
            allowed(&state, remote, &get, path, None).await,
            Err(StatusCode::UNAUTHORIZED)
        );
        let wrong = Some("nope".to_owned());
        assert_eq!(
            allowed(&state, remote, &get, path, wrong).await,
            Err(StatusCode::UNAUTHORIZED)
        );
        let here = Some(SocketAddr::from(([127, 0, 0, 1], 5000)));
        assert_eq!(allowed(&state, here, &get, path, None).await, Ok(()));
        assert_eq!(allowed(&state, remote, &get, "/", None).await, Ok(()));

        let token = random_hex(32);
        db::devices::add_device(&state.db, "d1", "Phone", &token_hash(&token), 1)
            .await
            .unwrap();
        assert_eq!(
            allowed(&state, remote, &get, path, Some(token.clone())).await,
            Ok(())
        );
        let seen = db::devices::list_devices(&state.db).await.unwrap();
        assert!(seen[0].last_seen.is_some());
    }

    #[test]
    fn a_token_comes_from_the_header_or_the_query() {
        let req = |uri: &str, header: Option<&str>| {
            let mut b = axum::http::Request::builder().uri(uri);
            if let Some(h) = header {
                b = b.header(AUTHORIZATION, h);
            }
            b.body(axum::body::Body::empty()).unwrap()
        };
        assert_eq!(
            bearer(&req("/api/x", Some("Bearer abc"))).as_deref(),
            Some("abc")
        );
        assert_eq!(
            bearer(&req("/ws?x=1&access_token=def", None)).as_deref(),
            Some("def")
        );
        assert_eq!(bearer(&req("/api/x", None)), None);
    }
}
