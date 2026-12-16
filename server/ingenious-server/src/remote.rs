//! Sessions that run on another machine (PRD §6.2 Remote execution, ADR
//! 0023). A project can name another machine where an Ingenious server
//! runs, reached over an SSH tunnel or at an `http://` address. A new
//! session in that project is created on that server; this server keeps a
//! session record of its own, forwards the browser's messages, approvals and
//! interrupts to it and relays its events back, so the browser uses the
//! same interface and the events come from the remote server. A machine
//! that cannot be reached is reported, and the session runs here instead.
//! After each remote turn this server keeps a copy of the remote session's
//! log, so the session can be resumed here with the same history.

use std::{
    collections::HashMap,
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, LazyLock, Mutex,
    },
    time::{Duration, Instant},
};

use api_types::{
    ClientMessage, CreateSessionRequest, OpenProjectRequest, Project, ProjectRemote, RemoteCheck,
    RemoteSession, Session, SessionEvent,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use db::remote::{ProjectRemoteRow, RemoteSessionRow};
use futures_util::{SinkExt, StreamExt};
use serde::de::DeserializeOwned;
use serde_json::Value;
use services::{projects::ProjectError, EventService};
use sqlx::SqlitePool;
use tokio::{io::AsyncReadExt, sync::mpsc};
use tokio_tungstenite::tungstenite::Message as WsMessage;

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/projects/{id}/remote",
            get(get_remote).put(set_remote).delete(clear_remote),
        )
        .route("/projects/{id}/remote/check", post(check_remote))
        .route("/sessions/{id}/remote", get(session_remote))
        .route("/sessions/{id}/log", get(session_log))
        .route("/sessions/{id}/resume-here", post(resume_here))
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

fn db_failure(err: db::DbError) -> ApiFailure {
    ApiFailure::from(ProjectError::from(err))
}

/// How the other machine is reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// An Ingenious server at this address, such as one at the end of a
    /// tunnel the user opened.
    Url(String),
    /// An SSH destination (`user@host`) and its SSH port, if not the default.
    Ssh {
        destination: String,
        port: Option<u16>,
    },
}

/// Reads a project remote's target, refusing anything that is not a plain
/// `[user@]host[:port]` or `http://` address, so it never reaches `ssh` as
/// an option.
pub(crate) fn parse_target(target: &str) -> Result<Target, String> {
    let target = target.trim();
    if target.is_empty() {
        return Err("name the machine: user@host, or the http:// address of its server".into());
    }
    if target.chars().any(char::is_whitespace) {
        return Err("the machine's name cannot contain spaces".into());
    }
    if let Some(rest) = target.strip_prefix("http://") {
        if rest.is_empty() || rest.starts_with('/') {
            return Err("the address needs a host, as in http://127.0.0.1:3000".into());
        }
        return Ok(Target::Url(target.trim_end_matches('/').to_string()));
    }
    if target.contains("://") {
        return Err("only user@host for SSH or an http:// address can be used".into());
    }
    if target.starts_with('-') {
        return Err("the machine's name cannot start with '-'".into());
    }
    let ok = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '@');
    let (destination, port) = match target.rsplit_once(':') {
        Some((destination, port)) => {
            let port = port
                .parse::<u16>()
                .ok()
                .filter(|p| *p > 0)
                .ok_or_else(|| format!("{port:?} is not an SSH port"))?;
            (destination, Some(port))
        }
        None => (target, None),
    };
    let host = destination.rsplit('@').next().unwrap_or_default();
    if host.is_empty() || !destination.chars().all(ok) {
        return Err(format!("{target:?} is not user@host or user@host:port"));
    }
    Ok(Target::Ssh {
        destination: destination.to_string(),
        port,
    })
}

/// The arguments that forward `local_port` here to `server_port` on the
/// machine `destination` names, and keep the tunnel open.
pub(crate) fn ssh_args(
    destination: &str,
    port: Option<u16>,
    local_port: u16,
    server_port: u16,
) -> Vec<String> {
    let mut args = vec![
        "-N".to_string(),
        "-T".into(),
        "-o".into(),
        "BatchMode=yes".into(),
        "-o".into(),
        "ExitOnForwardFailure=yes".into(),
        "-o".into(),
        "ConnectTimeout=10".into(),
        "-o".into(),
        "ServerAliveInterval=30".into(),
        "-L".into(),
        format!("127.0.0.1:{local_port}:127.0.0.1:{server_port}"),
    ];
    if let Some(port) = port {
        args.push("-p".into());
        args.push(port.to_string());
    }
    // Everything after `--` is the destination, never an option.
    args.push("--".into());
    args.push(destination.to_string());
    args
}

/// An open SSH tunnel and the address of the server at its end.
struct Tunnel {
    child: tokio::process::Child,
    base: String,
}

/// Open tunnels by destination, SSH port and server port.
static TUNNELS: LazyLock<tokio::sync::Mutex<HashMap<String, Tunnel>>> =
    LazyLock::new(Default::default);

/// Stops every SSH tunnel, as when the server shuts down.
pub(crate) async fn close_tunnels() {
    TUNNELS.lock().await.clear();
}

/// How long a new tunnel may take to open.
const TUNNEL_WAIT: Duration = Duration::from_secs(15);

/// Starts `program` (normally `ssh`) to open a tunnel to `server_port` on
/// the machine, and waits until it accepts connections. Fails with what
/// the program said when it exits first.
pub(crate) async fn open_tunnel(
    program: &str,
    destination: &str,
    port: Option<u16>,
    server_port: u16,
) -> Result<String, String> {
    let local_port = {
        let probe = std::net::TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("cannot find a free local port: {e}"))?;
        probe
            .local_addr()
            .map_err(|e| format!("cannot find a free local port: {e}"))?
            .port()
    };
    let mut child = tokio::process::Command::new(program)
        .args(ssh_args(destination, port, local_port, server_port))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("cannot start {program}: {e}"))?;
    // Read what it says as it goes, so a chatty program never blocks.
    let said = Arc::new(Mutex::new(String::new()));
    if let Some(mut stderr) = child.stderr.take() {
        let said = said.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 1024];
            while let Ok(n) = stderr.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                said.lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&buf[..n]));
            }
        });
    }
    let started = Instant::now();
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            // Let the reader catch the last words.
            tokio::time::sleep(Duration::from_millis(50)).await;
            let said = said.lock().unwrap().trim().to_string();
            return Err(if said.is_empty() {
                format!("{program} stopped ({status}) before the tunnel opened")
            } else {
                said
            });
        }
        if tokio::net::TcpStream::connect(("127.0.0.1", local_port))
            .await
            .is_ok()
        {
            let base = format!("http://127.0.0.1:{local_port}");
            let key = format!("{destination}|{port:?}|{server_port}");
            TUNNELS.lock().await.insert(
                key,
                Tunnel {
                    child,
                    base: base.clone(),
                },
            );
            return Ok(base);
        }
        if started.elapsed() > TUNNEL_WAIT {
            return Err(format!(
                "the SSH tunnel to {destination} did not open within {} seconds",
                TUNNEL_WAIT.as_secs()
            ));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The address of the Ingenious server on the machine `target` names,
/// opening an SSH tunnel to it when needed, once it answers.
pub(crate) async fn base_url(target: &str, server_port: u16) -> Result<String, String> {
    let base = match parse_target(target)? {
        Target::Url(base) => base,
        Target::Ssh { destination, port } => {
            let key = format!("{destination}|{port:?}|{server_port}");
            let open = {
                let mut tunnels = TUNNELS.lock().await;
                let alive = tunnels
                    .get_mut(&key)
                    .map(|tunnel| matches!(tunnel.child.try_wait(), Ok(None)));
                match alive {
                    Some(true) => tunnels.get(&key).map(|tunnel| tunnel.base.clone()),
                    Some(false) => {
                        tunnels.remove(&key);
                        None
                    }
                    None => None,
                }
            };
            match open {
                Some(base) => base,
                None => open_tunnel(&ssh_program(), &destination, port, server_port).await?,
            }
        }
    };
    probe(&base).await?;
    Ok(base)
}

/// The SSH client; tests stand in a fake one.
fn ssh_program() -> String {
    #[cfg(test)]
    if let Some(program) = tests::FAKE_SSH.get() {
        return program.clone();
    }
    "ssh".into()
}

fn client() -> &'static reqwest::Client {
    static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
        reqwest::Client::builder()
            // The server is on this machine, or at the end of a tunnel.
            .no_proxy()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default()
    });
    &CLIENT
}

/// Sends `request` and reads its JSON answer; a refusal carries the
/// remote server's own message.
async fn call<T: DeserializeOwned>(request: reqwest::RequestBuilder) -> Result<T, String> {
    let response = request.send().await.map_err(|e| e.to_string())?;
    let status = response.status();
    if !status.is_success() {
        let body: Option<api_types::ApiError> = response.json().await.ok();
        return Err(body
            .map(|b| b.error)
            .unwrap_or_else(|| format!("the remote server answered {status}")));
    }
    response.json().await.map_err(|e| e.to_string())
}

/// Checks that an Ingenious server answers at `base`.
async fn probe(base: &str) -> Result<(), String> {
    let request = client()
        .get(format!("{base}/api/projects"))
        .timeout(Duration::from_secs(5));
    call::<Vec<Project>>(request)
        .await
        .map(|_| ())
        .map_err(|e| format!("no Ingenious server answers at {base}: {e}"))
}

fn project_remote(row: &ProjectRemoteRow) -> ProjectRemote {
    ProjectRemote {
        target: row.target.clone(),
        server_port: row.server_port,
        path: row.path.clone(),
    }
}

async fn get_remote(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Option<ProjectRemote>> {
    services::projects::get_project(&state.db, &id).await?;
    let row = db::remote::project_remote(&state.db, &id)
        .await
        .map_err(db_failure)?;
    Ok(Json(row.as_ref().map(project_remote)))
}

/// Points a project at another machine; its new sessions run there.
async fn set_remote(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<ProjectRemote>,
) -> ApiResult<ProjectRemote> {
    parse_target(&body.target).map_err(|e| ApiFailure::new(StatusCode::BAD_REQUEST, e))?;
    if body.path.trim().is_empty() {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "name the project's folder on that machine",
        ));
    }
    if body.server_port == 0 {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "the server's port must be between 1 and 65535",
        ));
    }
    let row = ProjectRemoteRow {
        target: body.target.trim().to_string(),
        server_port: body.server_port,
        path: body.path.trim().to_string(),
    };
    if !db::remote::set_project_remote(&state.db, &id, &row)
        .await
        .map_err(db_failure)?
    {
        return Err(ProjectError::NotFound.into());
    }
    Ok(Json(project_remote(&row)))
}

/// Makes a project's new sessions run here again; sessions already running
/// on the other machine stay there.
async fn clear_remote(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    services::projects::get_project(&state.db, &id).await?;
    db::remote::clear_project_remote(&state.db, &id)
        .await
        .map_err(db_failure)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Whether the project's other machine and its server answer now.
async fn check_remote(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<RemoteCheck> {
    let Some(remote) = db::remote::project_remote(&state.db, &id)
        .await
        .map_err(db_failure)?
    else {
        return Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            "this project runs on this machine",
        ));
    };
    Ok(Json(
        match base_url(&remote.target, remote.server_port).await {
            Ok(_) => RemoteCheck {
                reachable: true,
                error: None,
            },
            Err(error) => RemoteCheck {
                reachable: false,
                error: Some(error),
            },
        },
    ))
}

/// Where a session runs, when it runs on another machine.
async fn session_remote(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Option<RemoteSession>> {
    services::projects::get_session(&state.db, &id).await?;
    let row = db::remote::remote_session(&state.db, &id)
        .await
        .map_err(db_failure)?;
    Ok(Json(row.map(|row| RemoteSession {
        target: row.target,
        remote_session_id: row.remote_session_id,
    })))
}

/// Creates a session for project `project_id` on its other machine and a
/// record of it here, and starts relaying its events. Fails, creating
/// nothing here, when the machine or its server cannot be reached or
/// refuses.
pub(crate) async fn create_remote_session(
    state: &AppState,
    project_id: &str,
    remote: &ProjectRemoteRow,
    body: &CreateSessionRequest,
) -> Result<Session, String> {
    let base = base_url(&remote.target, remote.server_port).await?;
    let project: Project = call(client().post(format!("{base}/api/projects")).json(
        &OpenProjectRequest {
            path: remote.path.clone(),
        },
    ))
    .await
    .map_err(|e| format!("the remote server cannot open {}: {e}", remote.path))?;
    let created: Session = call(
        client()
            .post(format!("{base}/api/projects/{}/sessions", project.id))
            .json(body),
    )
    .await
    .map_err(|e| format!("the remote server cannot start a session: {e}"))?;
    let (mut session, _) =
        services::projects::create_session(&state.db, project_id, created.model.as_ref())
            .await
            .map_err(|e| e.to_string())?;
    if created.approval_mode != session.approval_mode {
        session =
            services::projects::set_approval_mode(&state.db, &session.id, created.approval_mode)
                .await
                .map_err(|e| e.to_string())?;
    }
    let row = RemoteSessionRow {
        session_id: session.id.clone(),
        target: remote.target.clone(),
        server_port: remote.server_port,
        remote_session_id: created.id.clone(),
        last_seq: 0,
    };
    db::remote::set_remote_session(&state.db, &row)
        .await
        .map_err(|e| e.to_string())?;
    // The remote server announced the session before the link existed;
    // the link's catch-up relays that.
    if let Err(err) = ensure_link(&state.db, &state.events, &row).await {
        state.events.publish(SessionEvent::Error {
            session_id: session.id.clone(),
            message: format!("Lost the connection to {}: {err}", remote.target),
        });
    }
    Ok(session)
}

/// A session's whole log as written, so the server of the machine that
/// started it can keep a copy and resume it (PRD §6.1 Sessions and resume).
async fn session_log(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<Value>> {
    services::projects::get_session(&state.db, &id).await?;
    let Some(log) = state.events.log().cloned() else {
        return Ok(Json(Vec::new()));
    };
    tokio::task::spawn_blocking(move || log.raw(&id))
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
        .map(Json)
        .map_err(|e| ApiFailure::internal(e.to_string()))
}

/// Keeps a fresh copy of a remote session's log beside this server's
/// session logs.
async fn keep_copy(
    events: &EventService,
    base: &str,
    row: &RemoteSessionRow,
) -> Result<(), String> {
    let records: Vec<Value> =
        call(client().get(format!("{base}/api/sessions/{}/log", row.remote_session_id))).await?;
    let Some(log) = events.log().cloned() else {
        return Ok(());
    };
    let id = row.session_id.clone();
    tokio::task::spawn_blocking(move || log.save_copy(&id, &records))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Whether a log's last turn has not ended.
fn ends_in_turn(records: &[services::log::LogRecord]) -> bool {
    let mut open = false;
    for record in records {
        if let services::log::LogRecord::Event { event, .. } = record {
            match event {
                SessionEvent::TurnStarted { .. } => open = true,
                SessionEvent::TurnEnded { .. } => open = false,
                _ => {}
            }
        }
    }
    open
}

/// Carries a session that ran on another machine on here: its log becomes
/// the copy of the remote log, refreshed now when the machine answers, and
/// its next message runs on this machine with the history it had there
/// (PRD §6.2 Remote execution, §6.1 Sessions and resume).
async fn resume_here(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Session> {
    services::projects::get_session(&state.db, &id).await?;
    let Some(row) = remote_row(&state, &id).await else {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "this session already runs on this machine",
        ));
    };
    if is_running(&id) {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            format!(
                "the session is in a turn on {}; stop it or let it finish first",
                row.target
            ),
        ));
    }
    let Some(log) = state.events.log().cloned() else {
        return Err(ApiFailure::internal("this server keeps no session logs"));
    };
    let refreshed = match base_url(&row.target, row.server_port).await {
        Ok(base) => keep_copy(&state.events, &base, &row).await,
        Err(err) => Err(err),
    };
    let copy = {
        let (log, id) = (log.clone(), id.clone());
        tokio::task::spawn_blocking(move || log.copy(&id))
            .await
            .map_err(|e| ApiFailure::internal(e.to_string()))?
            .map_err(|e| ApiFailure::internal(e.to_string()))?
    };
    let Some(copy) = copy else {
        let reason = refreshed.err().unwrap_or_default();
        return Err(ApiFailure::new(
            StatusCode::BAD_GATEWAY,
            format!(
                "cannot reach {} and no copy of its log is kept yet: {reason}",
                row.target
            ),
        ));
    };
    // A turn still running there would be cut off; one whose machine went
    // away mid-turn is closed as failed when the session opens here.
    if refreshed.is_ok() && ends_in_turn(&copy) {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            format!(
                "the session is in a turn on {}; stop it or let it finish first",
                row.target
            ),
        ));
    }
    forget(&id);
    {
        let id = id.clone();
        tokio::task::spawn_blocking(move || log.adopt_copy(&id))
            .await
            .map_err(|e| ApiFailure::internal(e.to_string()))?
            .map_err(|e| ApiFailure::internal(e.to_string()))?;
    }
    db::remote::clear_remote_session(&state.db, &id)
        .await
        .map_err(db_failure)?;
    state.agent.close_session(&id);
    crate::routes::ensure_open(&state, &id).await;
    let mut session = services::projects::get_session(&state.db, &id).await?;
    session.running = state.agent.is_running(&id);
    session.awaiting_approval = state.agent.is_awaiting_approval(&id);
    Ok(Json(session))
}

/// A live connection to a remote session's server.
struct Link {
    /// Messages for the remote server, already addressed to its session.
    tx: mpsc::UnboundedSender<ClientMessage>,
    /// Whether the remote session is in a turn, as its events say.
    running: Arc<AtomicBool>,
}

/// Links by local session id.
static LINKS: LazyLock<Mutex<HashMap<String, Arc<Link>>>> = LazyLock::new(Default::default);

/// Held while a link connects, so two callers never open two.
static CONNECTING: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(Default::default);

/// Whether session `session_id` runs on another machine.
pub(crate) async fn remote_row(state: &AppState, session_id: &str) -> Option<RemoteSessionRow> {
    match db::remote::remote_session(&state.db, session_id).await {
        Ok(row) => row,
        Err(err) => {
            tracing::warn!(%err, %session_id, "cannot look up where a session runs");
            None
        }
    }
}

/// Whether a remote session is in a turn, as far as its relayed events say.
pub(crate) fn is_running(session_id: &str) -> bool {
    LINKS
        .lock()
        .unwrap()
        .get(session_id)
        .is_some_and(|link| link.running.load(Ordering::Relaxed))
}

/// Drops a session's link, as when the session is deleted.
pub(crate) fn forget(session_id: &str) {
    LINKS.lock().unwrap().remove(session_id);
}

/// Reconnects a remote session's link in the background, as when its view
/// opens after this server restarted. Failures are reported when the user
/// next sends something.
pub(crate) fn reconnect_in_background(state: &AppState, row: RemoteSessionRow) {
    if LINKS.lock().unwrap().contains_key(&row.session_id) {
        return;
    }
    let (db, events) = (state.db.clone(), state.events.clone());
    tokio::spawn(async move {
        if let Err(err) = ensure_link(&db, &events, &row).await {
            tracing::info!(%err, session = %row.session_id, "cannot reconnect a remote session");
        }
    });
}

/// The session's link, connecting it when there is none.
async fn ensure_link(
    db: &SqlitePool,
    events: &EventService,
    row: &RemoteSessionRow,
) -> Result<Arc<Link>, String> {
    let _connecting = CONNECTING.lock().await;
    if let Some(link) = LINKS.lock().unwrap().get(&row.session_id) {
        return Ok(link.clone());
    }
    let base = base_url(&row.target, row.server_port).await?;
    let ws_url = format!("ws{}/ws", base.trim_start_matches("http"));
    let (socket, _) = tokio::time::timeout(
        Duration::from_secs(10),
        tokio_tungstenite::connect_async(ws_url),
    )
    .await
    .map_err(|_| "the remote server did not accept a connection in time".to_string())?
    .map_err(|e| e.to_string())?;
    // Latest numbers, as another link may have relayed since `row` was read.
    let last_seq = db::remote::remote_session(db, &row.session_id)
        .await
        .ok()
        .flatten()
        .map_or(row.last_seq, |r| r.last_seq);
    let (tx, rx) = mpsc::unbounded_channel();
    let link = Arc::new(Link {
        tx,
        running: Arc::default(),
    });
    LINKS
        .lock()
        .unwrap()
        .insert(row.session_id.clone(), link.clone());
    let relay = Relay {
        db: db.clone(),
        events: events.clone(),
        row: row.clone(),
        base,
        last_seq,
        saved_at: Instant::now(),
        link: link.clone(),
    };
    tokio::spawn(relay.run(socket, rx));
    Ok(link)
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Relays one remote session's events here and the browser's messages there.
struct Relay {
    db: SqlitePool,
    events: EventService,
    row: RemoteSessionRow,
    base: String,
    /// The last remote event number relayed.
    last_seq: u64,
    /// When `last_seq` was last stored.
    saved_at: Instant,
    link: Arc<Link>,
}

/// How often the last relayed number is stored while events stream.
const SAVE_EVERY: Duration = Duration::from_secs(1);

impl Relay {
    async fn run(mut self, socket: Socket, mut rx: mpsc::UnboundedReceiver<ClientMessage>) {
        let (mut sink, mut stream) = socket.split();
        // The socket is already subscribed, so nothing falls between the
        // backlog and the live events.
        let backlog: Result<Vec<Value>, String> = call(client().get(format!(
            "{}/api/sessions/{}/events?after={}",
            self.base, self.row.remote_session_id, self.last_seq
        )))
        .await;
        let ended = match backlog {
            Ok(backlog) => {
                for envelope in backlog {
                    self.relay(envelope).await;
                }
                loop {
                    tokio::select! {
                        outgoing = rx.recv() => match outgoing {
                            Some(message) => {
                                let Ok(text) = serde_json::to_string(&message) else {
                                    continue;
                                };
                                if let Err(err) = sink.send(WsMessage::text(text)).await {
                                    break Some(err.to_string());
                                }
                            }
                            // Dropped on purpose: deleted or resumed here.
                            None => break None,
                        },
                        incoming = stream.next() => match incoming {
                            Some(Ok(WsMessage::Text(text))) => {
                                if let Ok(envelope) = serde_json::from_str::<Value>(&text) {
                                    self.relay(envelope).await;
                                }
                            }
                            Some(Ok(WsMessage::Close(_))) | None => {
                                break Some("the remote server closed the connection".into());
                            }
                            Some(Err(err)) => break Some(err.to_string()),
                            Some(Ok(_)) => {}
                        },
                    }
                }
            }
            Err(err) => Some(format!("cannot read the remote session: {err}")),
        };
        self.save().await;
        let ours = {
            let mut links = LINKS.lock().unwrap();
            let ours = links
                .get(&self.row.session_id)
                .is_some_and(|l| Arc::ptr_eq(l, &self.link));
            if ours {
                links.remove(&self.row.session_id);
            }
            ours
        };
        if let (Some(reason), true) = (ended, ours) {
            self.events.publish(SessionEvent::Error {
                session_id: self.row.session_id.clone(),
                message: format!(
                    "Lost the connection to {}: {reason}. Sending a message reconnects.",
                    self.row.target
                ),
            });
        }
    }

    /// Publishes one of the remote session's events here, as this
    /// session's, unless it was relayed already.
    async fn relay(&mut self, envelope: Value) {
        let Value::Object(mut fields) = envelope else {
            return;
        };
        if fields.get("session_id").and_then(Value::as_str)
            != Some(self.row.remote_session_id.as_str())
        {
            return;
        }
        let Some(seq) = fields.remove("seq").and_then(|s| s.as_u64()) else {
            return;
        };
        if seq <= self.last_seq {
            return;
        }
        fields.remove("ts");
        fields.insert(
            "session_id".into(),
            Value::from(self.row.session_id.clone()),
        );
        let event = match serde_json::from_value::<SessionEvent>(Value::Object(fields)) {
            Ok(event) => event,
            Err(err) => {
                // A newer server's event this one cannot show.
                tracing::debug!(%err, "skipping a remote event");
                self.last_seq = seq;
                return;
            }
        };
        self.last_seq = seq;
        let mut save_now = false;
        match &event {
            SessionEvent::TurnStarted { .. } => self.link.running.store(true, Ordering::Relaxed),
            SessionEvent::TurnEnded { .. } => {
                self.link.running.store(false, Ordering::Relaxed);
                save_now = true;
                // Keep the session's log here too, so it can resume here
                // even once that machine is gone.
                let (events, base, row) =
                    (self.events.clone(), self.base.clone(), self.row.clone());
                tokio::spawn(async move {
                    if let Err(err) = keep_copy(&events, &base, &row).await {
                        tracing::warn!(%err, session = %row.session_id, "cannot keep a copy of a remote log");
                    }
                });
            }
            SessionEvent::SessionTitle { title, .. } => {
                if let Err(err) = services::projects::update_session(
                    &self.db,
                    &self.row.session_id,
                    Some(title),
                    None,
                    None,
                )
                .await
                {
                    tracing::warn!(%err, "cannot keep a remote session's title");
                }
            }
            _ => {}
        }
        self.events.publish(event);
        if save_now || self.saved_at.elapsed() >= SAVE_EVERY {
            self.save().await;
        }
    }

    async fn save(&mut self) {
        self.saved_at = Instant::now();
        if let Err(err) =
            db::remote::set_remote_last_seq(&self.db, &self.row.session_id, self.last_seq).await
        {
            tracing::warn!(%err, "cannot note a remote session's progress");
        }
    }
}

/// Sends a browser message for a session that runs on another machine to
/// that machine's server. Returns false, doing nothing, for a session that
/// runs here.
pub(crate) async fn forward(state: &AppState, message: &ClientMessage) -> bool {
    let session_id = match message {
        ClientMessage::SendMessage { session_id, .. }
        | ClientMessage::RevertAll { session_id }
        | ClientMessage::AnswerApproval { session_id, .. }
        | ClientMessage::AnswerQuestion { session_id, .. }
        | ClientMessage::Interrupt { session_id } => session_id.clone(),
        // The live Browser tab and taking control are not relayed: a
        // remote session's browser runs on its machine (PRD §6.2 Remote
        // execution), so these are handled here and find no browser.
        ClientMessage::BrowserAttach { .. }
        | ClientMessage::BrowserDetach { .. }
        | ClientMessage::BrowserControl { .. }
        | ClientMessage::BrowserInput { .. } => return false,
    };
    let Some(row) = remote_row(state, &session_id).await else {
        return false;
    };
    if let ClientMessage::SendMessage { text, skill, .. } = message {
        // The title and last activity are kept here too; the remote
        // server announces the title itself.
        let recorded = match skill {
            Some(name) => format!("/{name} {text}").trim_end().to_string(),
            None => text.clone(),
        };
        if let Err(err) =
            services::projects::record_message(&state.db, &session_id, &recorded).await
        {
            tracing::warn!(%err, %session_id, "cannot record session activity");
        }
    }
    let readdressed = serde_json::to_value(message).ok().and_then(|mut value| {
        value["session_id"] = Value::from(row.remote_session_id.clone());
        serde_json::from_value::<ClientMessage>(value).ok()
    });
    let Some(readdressed) = readdressed else {
        return true;
    };
    let sent = match ensure_link(&state.db, &state.events, &row).await {
        Ok(link) => link
            .tx
            .send(readdressed)
            .map_err(|_| "the connection closed".to_string()),
        Err(err) => Err(err),
    };
    if let Err(err) = sent {
        state.events.publish(SessionEvent::Error {
            session_id,
            message: format!("Could not reach {}: {err}. Nothing was sent.", row.target),
        });
    }
    true
}

/// Sends a session setting the browser changed to the remote session's
/// server, at `suffix` of its session route.
pub(crate) async fn forward_setting(
    row: &RemoteSessionRow,
    suffix: &str,
    body: &impl serde::Serialize,
) -> Result<Session, ApiFailure> {
    let unreachable = |e: String| {
        ApiFailure::new(
            StatusCode::BAD_GATEWAY,
            format!("could not reach {}: {e}", row.target),
        )
    };
    let base = base_url(&row.target, row.server_port)
        .await
        .map_err(unreachable)?;
    call(
        client()
            .put(format!(
                "{base}/api/sessions/{}/{suffix}",
                row.remote_session_id
            ))
            .json(body),
    )
    .await
    .map_err(|e| ApiFailure::new(StatusCode::BAD_GATEWAY, e))
}

#[cfg(test)]
mod tests;
