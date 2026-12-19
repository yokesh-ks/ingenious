//! Pairing another device with this host (PRD 2.0 §15 Settings → Pairing,
//! §5 Security): a one-time code shown as a link and a QR code, the switch
//! that lets other devices on the local network reach the host, and the
//! guard that asks those devices for a paired device's token and lets each
//! one do only what the user turned on for it (PRD 2.0 §17).

use std::{
    collections::BTreeSet,
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock, Weak,
    },
    task::{Context, Poll},
};

use api_types::{
    DeviceInfo, DeviceList, NetworkAccess, NetworkRequest, PairRequest, PairedDevice,
    PairingStatus, RemoteCapability, RenameDevice,
};
use axum::{
    extract::{connect_info::Connected, ConnectInfo, Path, Request, State},
    http::{header::AUTHORIZATION, Method, StatusCode},
    middleware::Next,
    response::Response,
    routing::{get, post, put},
    serve::{IncomingStream, Listener},
    Extension, Json, Router,
};
use futures_util::task::AtomicWaker;
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
};

use crate::{projects::ApiFailure, state::AppState};

/// How long a pairing code works.
pub const CODE_TTL_MS: i64 = 10 * 60 * 1000;

/// The saved choice of who can reach the host.
const NETWORK_SETTING: &str = "pairing.network";

/// The path a device posts its code to.
pub(crate) const CLAIM_PATH: &str = "/api/pairing/claim";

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
    me: Weak<Pairing>,
    port: u16,
    ttl_ms: i64,
    code: Mutex<Option<Code>>,
    lan: tokio::sync::Mutex<Option<Lan>>,
    app: OnceLock<Router>,
    lan_ip: fn() -> Option<IpAddr>,
    /// Open connections from other devices, so revoking a device can close
    /// its connections at once.
    conns: Mutex<Vec<Weak<ConnHandle>>>,
    /// Changes paired devices asked for, waiting for an answer here.
    pub approvals: crate::remote_control::Approvals,
}

impl Pairing {
    pub fn new(port: u16) -> Arc<Self> {
        Self::with(port, CODE_TTL_MS, local_ip)
    }

    fn with(port: u16, ttl_ms: i64, lan_ip: fn() -> Option<IpAddr>) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            port,
            ttl_ms,
            code: Mutex::new(None),
            lan: tokio::sync::Mutex::new(None),
            app: OnceLock::new(),
            lan_ip,
            conns: Mutex::new(Vec::new()),
            approvals: crate::remote_control::Approvals::default(),
        })
    }

    fn me(&self) -> Weak<Pairing> {
        self.me.clone()
    }

    fn track(&self, conn: &Arc<ConnHandle>) {
        let mut conns = self.conns.lock().unwrap_or_else(|e| e.into_inner());
        conns.retain(|c| c.strong_count() > 0);
        conns.push(Arc::downgrade(conn));
    }

    /// Closes every open connection that a device has used. Returns how
    /// many were closed.
    pub fn disconnect(&self, device_id: &str) -> usize {
        let conns = self.conns.lock().unwrap_or_else(|e| e.into_inner());
        let mut closed = 0;
        for conn in conns.iter().filter_map(Weak::upgrade) {
            let used = conn.device.lock().unwrap_or_else(|e| e.into_inner());
            if used.as_deref() == Some(device_id) {
                conn.close();
                closed += 1;
            }
        }
        closed
    }

    /// How many open connections a paired device is using now.
    pub fn active(&self) -> u32 {
        let conns = self.conns.lock().unwrap_or_else(|e| e.into_inner());
        let live = conns
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|c| !c.closed.load(Ordering::SeqCst))
            .filter(|c| c.device.lock().unwrap_or_else(|e| e.into_inner()).is_some())
            .count();
        u32::try_from(live).unwrap_or(u32::MAX)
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
                let listener = TcpListener::bind((ip, self.port))
                    .await
                    .map_err(|e| format!("could not listen on {ip}:{}: {e}", self.port))?;
                let addr = listener.local_addr().map_err(|e| e.to_string())?;
                tracing::info!("ingenious server also listening on http://{addr}");
                let listener = Closable {
                    inner: listener,
                    pairing: self.me(),
                };
                let task = tokio::spawn(async move {
                    let service = app.into_make_service_with_connect_info::<Peer>();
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

/// One connection from another device: which paired device used it, and a
/// way to close it.
#[derive(Default)]
pub struct ConnHandle {
    device: Mutex<Option<String>>,
    closed: AtomicBool,
    waker: AtomicWaker,
}

impl ConnHandle {
    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        self.waker.wake();
    }

    fn check(&self, cx: &mut Context<'_>) -> Result<(), io::Error> {
        self.waker.register(cx.waker());
        if self.closed.load(Ordering::SeqCst) {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                "the device was revoked",
            ));
        }
        Ok(())
    }
}

/// A TCP connection that ends, WebSockets and event streams included, as
/// soon as its handle is closed.
pub struct ClosableStream {
    inner: TcpStream,
    handle: Arc<ConnHandle>,
}

impl AsyncRead for ClosableStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if let Err(e) = self.handle.check(cx) {
            return Poll::Ready(Err(e));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for ClosableStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        if let Err(e) = self.handle.check(cx) {
            return Poll::Ready(Err(e));
        }
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// The local network listener: each connection it accepts can be closed.
struct Closable {
    inner: TcpListener,
    pairing: Weak<Pairing>,
}

impl Listener for Closable {
    type Io = ClosableStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        let (inner, addr) = Listener::accept(&mut self.inner).await;
        let handle = Arc::new(ConnHandle::default());
        if let Some(pairing) = self.pairing.upgrade() {
            pairing.track(&handle);
        }
        (ClosableStream { inner, handle }, addr)
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        Listener::local_addr(&self.inner)
    }
}

/// Who is on the other end of a local network connection.
#[derive(Clone)]
pub struct Peer {
    addr: SocketAddr,
    handle: Arc<ConnHandle>,
}

impl Connected<IncomingStream<'_, Closable>> for Peer {
    fn connect_info(stream: IncomingStream<'_, Closable>) -> Self {
        Peer {
            addr: *stream.remote_addr(),
            handle: stream.io().handle.clone(),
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

pub(crate) fn random_hex(bytes: usize) -> String {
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
pub(crate) fn token_hash(token: &str) -> String {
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
        .route(protocol::HANDSHAKE_PATH, post(handshake))
        .route("/api/devices", get(devices))
        .route("/api/devices/{id}/name", put(rename))
        .route("/api/devices/{id}/revoke", post(revoke))
        .merge(crate::remote_control::router())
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
    let platform = body.platform.as_deref().unwrap_or("").trim();
    db::devices::add_device(
        &state.db,
        &device_id,
        name,
        platform,
        &token_hash(&token),
        now,
    )
    .await
    .map_err(failure)?;
    Ok(Json(PairedDevice { device_id, token }))
}

pub(crate) fn info(row: db::devices::DeviceRow) -> DeviceInfo {
    DeviceInfo {
        id: row.id,
        name: row.name,
        platform: row.platform,
        created_at: row.created_at,
        last_seen: row.last_seen,
        revoked_at: row.revoked_at,
        capabilities: RemoteCapability::ALL
            .into_iter()
            .filter(|c| capabilities_of(&row.capabilities).contains(c))
            .collect(),
        policy: api_types::RemotePolicy::from_stored(&row.policy),
    }
}

async fn device_list(state: &AppState) -> ApiResult<DeviceList> {
    let rows = db::devices::list_devices(&state.db)
        .await
        .map_err(failure)?;
    Ok(Json(DeviceList {
        devices: rows.into_iter().map(info).collect(),
    }))
}

async fn devices(State(state): State<Arc<AppState>>) -> ApiResult<DeviceList> {
    device_list(&state).await
}

fn no_device(id: &str) -> ApiFailure {
    ApiFailure::new(StatusCode::NOT_FOUND, format!("no paired device {id}"))
}

async fn rename(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<RenameDevice>,
) -> ApiResult<DeviceList> {
    let name = body.name.trim();
    if name.is_empty() {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "a device needs a name",
        ));
    }
    if !db::devices::rename_device(&state.db, &id, name)
        .await
        .map_err(failure)?
    {
        return Err(no_device(&id));
    }
    device_list(&state).await
}

/// Revokes a device: its token stops working and its open connections
/// close at once.
async fn revoke(
    State(state): State<Arc<AppState>>,
    Extension(pairing): Extension<Arc<Pairing>>,
    Path(id): Path<String>,
) -> ApiResult<DeviceList> {
    let now = services::projects::now_ms();
    if !db::devices::revoke_device(&state.db, &id, now)
        .await
        .map_err(failure)?
    {
        return Err(no_device(&id));
    }
    let closed = pairing.disconnect(&id);
    pairing.approvals.refuse_device(&id);
    tracing::info!(device = %id, closed, "revoked a paired device");
    device_list(&state).await
}

/// The capabilities stored for a device, as a set.
pub fn capabilities_of(stored: &str) -> BTreeSet<RemoteCapability> {
    stored
        .split(',')
        .filter_map(|name| RemoteCapability::from_name(name.trim()))
        .collect()
}

/// `POST /api/protocol/handshake`: the host's protocol and the remote
/// capabilities it grants. This machine gets all it asks for; a paired
/// device gets what it asks for of what the user turned on for it.
async fn handshake(
    State(state): State<Arc<AppState>>,
    req: Request,
) -> Result<Json<protocol::HandshakeReply>, StatusCode> {
    let local = peer_of(&req).is_none_or(|addr| addr.ip().is_loopback());
    let token = bearer(&req);
    let body = axum::body::to_bytes(req.into_body(), 64 * 1024)
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let hello: protocol::Handshake =
        serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;
    let device = match token {
        Some(token) => db::devices::device_by_token(&state.db, &token_hash(&token))
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        None => None,
    };
    let granted = match (&device, local) {
        (Some(device), _) => capabilities_of(&device.capabilities)
            .intersection(&hello.requested)
            .copied()
            .collect(),
        (None, true) => hello.requested.clone(),
        (None, false) => return Err(StatusCode::UNAUTHORIZED),
    };
    Ok(Json(protocol::HandshakeReply {
        host: protocol::HostInfo::current(),
        granted,
        device_id: device.map(|d| d.id),
    }))
}

/// What a request from another device needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Needs {
    /// Anyone may make it.
    Nothing,
    /// Only this machine may: settings, packages, pairing and devices.
    ThisMachine,
    /// Any paired device, whatever its capabilities: reading the shared
    /// interface language, which every surface follows (#641, #654).
    Paired,
    /// A paired device with this capability turned on.
    Capability(RemoteCapability),
}

/// What a request needs, by its method and path (PRD 2.0 §17).
fn needs(method: &Method, path: &str) -> Needs {
    use RemoteCapability::*;
    if open(method, path) {
        return Needs::Nothing;
    }
    let api = path.strip_prefix("/api").unwrap_or(path);
    let segments: Vec<&str> = api.split('/').filter(|s| !s.is_empty()).collect();
    let first = segments.first().copied().unwrap_or("");
    let has = |names: &[&str]| segments.iter().any(|s| names.contains(s));
    if (method == Method::GET || method == Method::HEAD) && api == "/settings/interface" {
        return Needs::Paired;
    }
    if matches!(
        first,
        "settings"
            | "packages"
            | "pairing"
            | "devices"
            | "remote-control"
            | "fs"
            | "prerequisites"
            | "skills"
            | "logs"
    ) {
        return Needs::ThisMachine;
    }
    if has(&["terminal"]) {
        return Needs::Capability(Terminal);
    }
    if has(&["file", "files", "directory", "search"]) {
        return Needs::Capability(FileOperations);
    }
    if first == "usage" || has(&["stats"]) {
        return Needs::Capability(Usage);
    }
    if matches!(first, "inbox" | "approvals") {
        return Needs::Capability(BotApprovals);
    }
    let reading = method == Method::GET || method == Method::HEAD;
    // Which tools the agent may use, and programs adding tools of their
    // own, are this machine's to decide (#526).
    if first == "tool-bridge" || (has(&["toolsets"]) && !reading) {
        return Needs::ThisMachine;
    }
    // The browser extension offers its tab to the agent (#583); the route
    // checks the token itself, from this machine too.
    if first == "browser-bridge" {
        return Needs::Capability(Chat);
    }
    if path == "/ws"
        || matches!(first, "chats" | "chat-folders" | "captures")
        || (first == "bots" && segments.get(2) == Some(&"chat"))
    {
        return Needs::Capability(Chat);
    }
    if first == "sessions" && !has(&["git", "changes", "worktree", "open-in", "preview"]) {
        return Needs::Capability(Chat);
    }
    if reading {
        Needs::Capability(WorkbenchView)
    } else {
        Needs::Capability(WorkbenchControl)
    }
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
/// sessions, which carry their own secret. A browser's preflight for the
/// agent event stream carries no token either, and answers nothing. So do
/// WhatsApp's webhook deliveries (#530), which are signed with the app's
/// secret instead.
fn open(method: &Method, path: &str) -> bool {
    let guarded = path == "/ws" || path.starts_with("/api/") || path.starts_with("/preview/");
    !guarded
        || (method == Method::POST && path == CLAIM_PATH)
        || path == protocol::PROTOCOL_PATH
        || path == protocol::HANDSHAKE_PATH
        || path.starts_with("/api/shared/")
        || path.starts_with(crate::whatsapp::HOOKS)
        || (method == Method::OPTIONS && crate::agent_events::is_agent_events(path))
}

fn bearer(req: &Request) -> Option<String> {
    token_of(req.headers(), req.uri())
}

/// The device token a request carries, in its `Authorization` header or,
/// where a browser cannot set one, its `access_token` query parameter.
pub(crate) fn token_of(headers: &axum::http::HeaderMap, uri: &axum::http::Uri) -> Option<String> {
    if let Some(value) = headers.get(AUTHORIZATION) {
        return value
            .to_str()
            .ok()
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::to_owned);
    }
    // A browser cannot set headers on a WebSocket or an event stream.
    uri.query()?
        .split('&')
        .find_map(|pair| pair.strip_prefix("access_token=").map(str::to_owned))
}

/// Whether `token` belongs to a paired device that may chat. The agent
/// event stream asks before a page on another origin may read it (#658),
/// even from this machine, where the guard asks for no token.
pub(crate) async fn may_chat(state: &AppState, token: &str) -> bool {
    chat_device(state, token).await.is_some()
}

/// The paired device that `token` belongs to, when it may chat.
pub(crate) async fn chat_device(state: &AppState, token: &str) -> Option<db::devices::DeviceRow> {
    match db::devices::device_by_token(&state.db, &token_hash(token)).await {
        Ok(Some(device))
            if capabilities_of(&device.capabilities).contains(&RemoteCapability::Chat) =>
        {
            Some(device)
        }
        _ => None,
    }
}

/// The address of whoever sent `req`, on either listener.
fn peer_of(req: &Request) -> Option<SocketAddr> {
    if let Some(ConnectInfo(peer)) = req.extensions().get::<ConnectInfo<Peer>>() {
        return Some(peer.addr);
    }
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| *addr)
}

/// Lets this machine through, asks every other device for a paired
/// device's token, and lets it do only what the user turned on for it.
pub async fn guard(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let lan = req
        .extensions()
        .get::<ConnectInfo<Peer>>()
        .map(|ConnectInfo(peer)| peer.clone());
    let peer = peer_of(&req);
    let method = req.method().clone();
    let path = req.uri().path().to_owned();
    let device = match allowed(&state, peer, &method, &path, bearer(&req)).await? {
        Verdict::Here => return Ok(next.run(req).await),
        Verdict::Refused(device) => {
            crate::remote_control::audit(&state, &device, &method, &path, 403).await;
            return Err(StatusCode::FORBIDDEN);
        }
        Verdict::Device(device) => device,
    };
    if let Some(peer) = lan {
        *peer.handle.device.lock().unwrap_or_else(|e| e.into_inner()) = Some(device.id.clone());
    }
    let pairing = req.extensions().get::<Arc<Pairing>>().cloned();
    crate::remote_control::gate(&state, pairing.as_deref(), &device, &method, &path).await?;
    let res = next.run(req).await;
    if crate::remote_control::audited(&method, &path) {
        crate::remote_control::audit(&state, &device, &method, &path, res.status().as_u16()).await;
    }
    Ok(res)
}

/// What the guard decided about a request.
#[derive(Debug, PartialEq)]
enum Verdict {
    /// It came from this machine, or needs nothing.
    Here,
    /// A paired device may make it.
    Device(db::devices::DeviceRow),
    /// A paired device asked for something it may not do.
    Refused(db::devices::DeviceRow),
}

async fn allowed(
    state: &AppState,
    peer: Option<SocketAddr>,
    method: &Method,
    path: &str,
    token: Option<String>,
) -> Result<Verdict, StatusCode> {
    let local = peer.is_none_or(|addr| addr.ip().is_loopback());
    let needed = needs(method, path);
    if local || needed == Needs::Nothing {
        return Ok(Verdict::Here);
    }
    let token = token.ok_or(StatusCode::UNAUTHORIZED)?;
    let device = db::devices::device_by_token(&state.db, &token_hash(&token))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let _ = db::devices::touch_device(&state.db, &device.id, services::projects::now_ms()).await;
    match needed {
        Needs::Capability(c) if capabilities_of(&device.capabilities).contains(&c) => {
            Ok(Verdict::Device(device))
        }
        Needs::Paired => Ok(Verdict::Device(device)),
        _ => Ok(Verdict::Refused(device)),
    }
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
        assert!(open(&Method::POST, "/api/hooks/whatsapp/abc"));
        assert!(!open(&Method::GET, "/api/gateways/abc"));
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

    fn kind(v: Result<Verdict, StatusCode>) -> &'static str {
        match v {
            Ok(Verdict::Here) => "here",
            Ok(Verdict::Device(_)) => "device",
            Ok(Verdict::Refused(_)) => "refused",
            Err(_) => "error",
        }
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
        assert_eq!(
            allowed(&state, here, &get, path, None).await,
            Ok(Verdict::Here)
        );
        assert_eq!(
            allowed(&state, remote, &get, "/", None).await,
            Ok(Verdict::Here)
        );

        let token = random_hex(32);
        db::devices::add_device(&state.db, "d1", "Phone", "android", &token_hash(&token), 1)
            .await
            .unwrap();
        assert_eq!(
            kind(allowed(&state, remote, &get, path, Some(token.clone())).await),
            "refused",
            "a new device may do nothing"
        );
        assert_eq!(
            kind(
                allowed(
                    &state,
                    remote,
                    &get,
                    "/api/settings/interface",
                    Some(token.clone())
                )
                .await
            ),
            "device",
            "but it may read the shared language"
        );
        assert_eq!(
            allowed(&state, remote, &get, "/api/settings/interface", None).await,
            Err(StatusCode::UNAUTHORIZED)
        );
        assert_eq!(
            kind(
                allowed(
                    &state,
                    remote,
                    &Method::PUT,
                    "/api/settings/interface",
                    Some(token.clone())
                )
                .await
            ),
            "refused",
            "only this machine changes it"
        );
        db::devices::set_capabilities(&state.db, "d1", "workbench_view")
            .await
            .unwrap();
        assert_eq!(
            kind(allowed(&state, remote, &get, path, Some(token.clone())).await),
            "device"
        );
        let post = Method::POST;
        assert_eq!(
            kind(allowed(&state, remote, &post, path, Some(token.clone())).await),
            "refused",
            "viewing is not controlling"
        );
        let settings = "/api/settings/providers";
        db::devices::set_capabilities(
            &state.db,
            "d1",
            "chat,workbench_view,workbench_control,terminal,file_operations,bot_approvals,usage",
        )
        .await
        .unwrap();
        assert_eq!(
            kind(allowed(&state, remote, &get, settings, Some(token.clone())).await),
            "refused",
            "settings stay on this machine"
        );
        assert_eq!(
            kind(
                allowed(
                    &state,
                    remote,
                    &get,
                    "/api/remote-control",
                    Some(token.clone())
                )
                .await
            ),
            "refused",
            "a device cannot change what devices may do"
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

    #[tokio::test]
    async fn devices_are_listed_renamed_and_revoked() {
        let state = state_with(Arc::new(Done)).await;
        let pairing = Pairing::with(0, CODE_TTL_MS, || None);
        let base = serve(app(state.clone(), pairing.clone())).await;
        let (code, _) = pairing.current(services::projects::now_ms());
        let claim = json!({"code": code, "name": "Phone", "platform": "android"});
        let (ok, paired) = json(reqwest::Method::POST, &format!("{base}{CLAIM_PATH}"), claim).await;
        assert_eq!(ok, StatusCode::OK);
        let id = paired["device_id"].as_str().unwrap().to_owned();

        let (ok, list) = json(
            reqwest::Method::GET,
            &format!("{base}/api/devices"),
            json!({}),
        )
        .await;
        assert_eq!(ok, StatusCode::OK);
        assert_eq!(list["devices"][0]["name"], "Phone");
        assert_eq!(list["devices"][0]["platform"], "android");

        let name = format!("{base}/api/devices/{id}/name");
        let (ok, list) = json(reqwest::Method::PUT, &name, json!({"name": " Work phone "})).await;
        assert_eq!(ok, StatusCode::OK);
        assert_eq!(list["devices"][0]["name"], "Work phone");
        let (bad, _) = json(reqwest::Method::PUT, &name, json!({"name": "  "})).await;
        assert_eq!(bad, StatusCode::BAD_REQUEST);

        let revoke = format!("{base}/api/devices/{id}/revoke");
        let (ok, list) = json(reqwest::Method::POST, &revoke, json!({})).await;
        assert_eq!(ok, StatusCode::OK);
        assert!(list["devices"][0]["revoked_at"].is_i64());
        let (gone, _) = json(reqwest::Method::POST, &revoke, json!({})).await;
        assert_eq!(gone, StatusCode::NOT_FOUND, "already revoked");
        let token = paired["token"].as_str().unwrap();
        assert!(db::devices::device_by_token(&state.db, &token_hash(token))
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn revoking_a_device_closes_its_open_connections() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let state = state_with(Arc::new(Done)).await;
        let port = {
            let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            probe.local_addr().unwrap().port()
        };
        let pairing = Pairing::with(port, CODE_TTL_MS, || Some(IpAddr::from([127, 0, 0, 2])));
        let _app = app(state, pairing.clone());
        if pairing.set_network(NetworkAccess::Lan).await.is_err() {
            return; // Some systems route only 127.0.0.1.
        }
        let mut stream = TcpStream::connect(("127.0.0.2", port)).await.unwrap();
        stream
            .write_all(b"GET /api/projects HTTP/1.1\r\nhost: x\r\n\r\n")
            .await
            .unwrap();
        let mut buf = [0u8; 1024];
        let read = stream.read(&mut buf).await.unwrap();
        assert!(String::from_utf8_lossy(&buf[..read]).starts_with("HTTP/1.1 200"));

        // The connection stays open for the next request until the device
        // that used it is revoked.
        for conn in pairing
            .conns
            .lock()
            .unwrap()
            .iter()
            .filter_map(Weak::upgrade)
        {
            *conn.device.lock().unwrap() = Some("d1".to_owned());
        }
        assert_eq!(pairing.disconnect("someone-else"), 0);
        assert_eq!(pairing.disconnect("d1"), 1);
        let after = tokio::time::timeout(std::time::Duration::from_secs(2), stream.read(&mut buf))
            .await
            .expect("the host closes the connection");
        assert!(matches!(after, Ok(0) | Err(_)), "{after:?}");
        pairing.set_network(NetworkAccess::Loopback).await.unwrap();
    }

    #[test]
    fn each_request_needs_the_capability_that_covers_it() {
        use RemoteCapability::*;
        let get = Method::GET;
        let post = Method::POST;
        let put = Method::PUT;
        let cases = [
            (&get, "/", Needs::Nothing),
            (&post, protocol::HANDSHAKE_PATH, Needs::Nothing),
            (&get, "/ws", Needs::Capability(Chat)),
            (&get, "/api/chats", Needs::Capability(Chat)),
            (&post, "/api/sessions/s1/compact", Needs::Capability(Chat)),
            (
                &get,
                "/api/sessions/s1/git/status",
                Needs::Capability(WorkbenchView),
            ),
            (
                &post,
                "/api/sessions/s1/git/commit",
                Needs::Capability(WorkbenchControl),
            ),
            (&get, "/api/projects", Needs::Capability(WorkbenchView)),
            (
                &post,
                "/api/schedules/x/run",
                Needs::Capability(WorkbenchControl),
            ),
            (&get, "/preview/s1/3000/", Needs::Capability(WorkbenchView)),
            (
                &get,
                "/api/sessions/s1/terminal",
                Needs::Capability(Terminal),
            ),
            (
                &get,
                "/api/projects/p/files",
                Needs::Capability(FileOperations),
            ),
            (&get, "/api/sessions/s1/stats", Needs::Capability(Usage)),
            (&post, "/api/inbox/e1/read", Needs::Capability(BotApprovals)),
            (&get, "/api/settings/providers", Needs::ThisMachine),
            (&get, "/api/settings/interface", Needs::Paired),
            (&put, "/api/settings/interface", Needs::ThisMachine),
            (&post, "/api/devices/d1/revoke", Needs::ThisMachine),
            (&get, "/api/pairing", Needs::ThisMachine),
            (&get, "/api/logs", Needs::ThisMachine),
            (&post, "/api/bots/b1/chat", Needs::Capability(Chat)),
            (&put, "/api/bots/b1", Needs::Capability(WorkbenchControl)),
            (&get, "/api/tool-bridge", Needs::ThisMachine),
            (&get, "/api/browser-bridge", Needs::Capability(Chat)),
            (&put, "/api/sessions/s1/toolsets", Needs::ThisMachine),
            (&put, "/api/bots/b1/toolsets", Needs::ThisMachine),
            (&get, "/api/sessions/s1/toolsets", Needs::Capability(Chat)),
            (&get, "/api/toolsets", Needs::Capability(WorkbenchView)),
        ];
        for (method, path, expected) in cases {
            assert_eq!(needs(method, path), expected, "{method} {path}");
        }
    }

    #[tokio::test]
    async fn the_handshake_grants_what_the_device_may_do() {
        let state = state_with(Arc::new(Done)).await;
        let pairing = Pairing::with(0, CODE_TTL_MS, || None);
        let base = serve(app(state.clone(), pairing)).await;
        let url = format!("{base}{}", protocol::HANDSHAKE_PATH);
        let hello = serde_json::to_value(protocol::Handshake::current()).unwrap();

        // This machine gets everything it asks for.
        let (ok, reply) = json(reqwest::Method::POST, &url, hello.clone()).await;
        assert_eq!(ok, StatusCode::OK);
        let reply: protocol::HandshakeReply = serde_json::from_value(reply).unwrap();
        assert_eq!(reply.granted.len(), RemoteCapability::ALL.len());
        assert_eq!(reply.device_id, None);
        assert!(protocol::negotiate(&reply.host).is_ok());

        // A device gets only what was turned on for it.
        let token = random_hex(32);
        db::devices::add_device(&state.db, "d1", "Phone", "android", &token_hash(&token), 1)
            .await
            .unwrap();
        db::devices::set_capabilities(&state.db, "d1", "chat,usage")
            .await
            .unwrap();
        let mut asked = protocol::Handshake::current();
        asked.requested = [RemoteCapability::Chat, RemoteCapability::Terminal].into();
        let reply: protocol::HandshakeReply = reqwest::Client::new()
            .post(&url)
            .bearer_auth(&token)
            .json(&asked)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(reply.granted, [RemoteCapability::Chat].into());
        assert_eq!(reply.device_id.as_deref(), Some("d1"));
    }
}
