//! Settings → Backup & Export (PRD 2.0 §15): encrypted backups to a folder
//! on this machine, by hand or on a schedule, and restoring one at the next
//! start. The archive format lives in `services::backup`.
//!
//! The passphrase for scheduled backups is kept in the secret store, never
//! in a setting, and never leaves the host. A restore is staged now and put
//! in place when the host starts again, so nothing is swapped under a
//! running session.

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use api_types::{
    BackupEntry, BackupInfo, BackupSchedule, BackupSettings, BackupState, OpenBackup, RunBackup,
    SaveBackupSettings,
};
use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post, put},
    Extension, Json, Router,
};
use services::backup::{self as archive, BackupError, BackupFile, Sources};

use crate::{projects::ApiFailure, state::AppState};

/// Where the passphrase for scheduled backups is kept in the secret store.
const PASSPHRASE: &str = "backup.passphrase";
const FOLDER: &str = "backup.folder";
const SCHEDULE: &str = "backup.schedule";
const KEEP: &str = "backup.keep";
const LAST_AT: &str = "backup.last_at";
const LAST_ERROR: &str = "backup.last_error";
/// How many backups the folder keeps unless the user says otherwise.
pub const DEFAULT_KEEP: u32 = 7;
pub const MAX_KEEP: u32 = 100;
/// How often the scheduler looks whether a backup is due.
const TICK: Duration = Duration::from_secs(60);

/// What this host backs up, and whether a backup is being written.
#[derive(Clone)]
pub struct Backups {
    sources: Sources,
    running: Arc<AtomicBool>,
}

impl Backups {
    pub fn new(sources: Sources) -> Arc<Self> {
        Arc::new(Self {
            sources,
            running: Arc::new(AtomicBool::new(false)),
        })
    }

    /// The database at `db_path` and the app's data folder.
    pub fn for_db(db_path: &str) -> Arc<Self> {
        Self::new(sources(db_path))
    }
}

/// The database at `db_path` and the app's data folder.
pub fn sources(db_path: &str) -> Sources {
    Sources {
        db_path: PathBuf::from(db_path),
        data_dir: utils::data_dir(),
    }
}

/// Put a restore staged before the last stop in place. Runs before the
/// database opens.
pub fn apply_pending(db_path: &str) {
    match archive::apply_pending(&sources(db_path), services::projects::now_ms()) {
        Ok(Some(previous)) => tracing::info!(
            previous = %previous.display(),
            "restored a backup; the data it replaced was moved aside"
        ),
        Ok(None) => {}
        Err(e) => tracing::error!(error = %e, "could not restore the staged backup"),
    }
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/settings/backup", get(read))
        .route("/api/settings/backup/settings", put(save))
        .route("/api/settings/backup/run", post(run))
        .route("/api/settings/backup/inspect", post(inspect))
        .route(
            "/api/settings/backup/restore",
            post(restore).delete(cancel_restore),
        )
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

fn internal(err: impl std::fmt::Display) -> ApiFailure {
    tracing::error!(error = %err, "backup");
    ApiFailure::internal(err.to_string())
}

fn refused(err: BackupError) -> ApiFailure {
    let status = match err {
        BackupError::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
        _ => StatusCode::BAD_REQUEST,
    };
    ApiFailure::new(status, err.to_string())
}

fn bad(message: &str) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, message)
}

async fn setting(state: &AppState, name: &str) -> Result<Option<String>, ApiFailure> {
    db::get_setting(&state.db, name).await.map_err(internal)
}

async fn saved_passphrase(state: &AppState) -> Result<Option<String>, ApiFailure> {
    match &state.settings.secrets {
        Some(store) => store
            .get(PASSPHRASE)
            .await
            .map(|p| p.filter(|p| !p.is_empty()))
            .map_err(internal),
        None => Ok(None),
    }
}

async fn settings(state: &AppState) -> Result<BackupSettings, ApiFailure> {
    Ok(BackupSettings {
        folder: setting(state, FOLDER).await?.filter(|f| !f.is_empty()),
        schedule: BackupSchedule::from_stored(&setting(state, SCHEDULE).await?.unwrap_or_default()),
        keep: setting(state, KEEP)
            .await?
            .and_then(|k| k.parse().ok())
            .filter(|k| (1..=MAX_KEEP).contains(k))
            .unwrap_or(DEFAULT_KEEP),
        has_passphrase: saved_passphrase(state).await?.is_some(),
    })
}

fn entry(file: BackupFile) -> BackupEntry {
    BackupEntry {
        name: file.name,
        path: file.path,
        size: file.size,
        modified: file.modified,
    }
}

fn info(manifest: archive::Manifest) -> BackupInfo {
    BackupInfo {
        format: manifest.format,
        created_at: manifest.created_at,
        app_version: manifest.app_version,
    }
}

async fn page(state: &AppState, backups: &Backups) -> Result<BackupState, ApiFailure> {
    let settings = settings(state).await?;
    let files = match &settings.folder {
        Some(folder) => {
            let folder = PathBuf::from(folder);
            tokio::task::spawn_blocking(move || archive::list(&folder))
                .await
                .map_err(internal)?
                .into_iter()
                .map(entry)
                .collect()
        }
        None => Vec::new(),
    };
    Ok(BackupState {
        settings,
        last_at: setting(state, LAST_AT).await?.and_then(|t| t.parse().ok()),
        last_error: setting(state, LAST_ERROR).await?.filter(|e| !e.is_empty()),
        running: backups.running.load(Ordering::SeqCst),
        files,
        pending: archive::pending(&backups.sources.data_dir).map(info),
    })
}

async fn read(
    State(state): State<Arc<AppState>>,
    Extension(backups): Extension<Arc<Backups>>,
) -> ApiResult<BackupState> {
    Ok(Json(page(&state, &backups).await?))
}

/// An absolute folder path, or `None` for none.
fn folder_path(typed: Option<&str>) -> Result<Option<String>, ApiFailure> {
    let Some(typed) = typed.map(str::trim).filter(|f| !f.is_empty()) else {
        return Ok(None);
    };
    if !Path::new(typed).is_absolute() {
        return Err(bad(
            "Choose a full folder path, starting from the top of the disk.",
        ));
    }
    Ok(Some(typed.to_string()))
}

async fn save(
    State(state): State<Arc<AppState>>,
    Extension(backups): Extension<Arc<Backups>>,
    Json(body): Json<SaveBackupSettings>,
) -> ApiResult<BackupState> {
    if !(1..=MAX_KEEP).contains(&body.keep) {
        return Err(bad("Keep between 1 and 100 backups."));
    }
    let folder = folder_path(body.folder.as_deref())?;
    let passphrase_after = match &body.passphrase {
        Some(p) => !p.is_empty(),
        None => saved_passphrase(&state).await?.is_some(),
    };
    if body.schedule != BackupSchedule::Off && (folder.is_none() || !passphrase_after) {
        return Err(bad(
            "Scheduled backups need a folder and a saved passphrase.",
        ));
    }
    if let Some(passphrase) = &body.passphrase {
        let Some(store) = &state.settings.secrets else {
            return Err(ApiFailure::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "The secret store is not available, so the passphrase cannot be saved.",
            ));
        };
        if passphrase.is_empty() {
            store.remove(PASSPHRASE).await.map_err(internal)?;
        } else {
            store.set(PASSPHRASE, passphrase).await.map_err(internal)?;
        }
    }
    let pool = &state.db;
    db::set_setting(pool, FOLDER, folder.as_deref().unwrap_or(""))
        .await
        .map_err(internal)?;
    db::set_setting(pool, SCHEDULE, body.schedule.stored())
        .await
        .map_err(internal)?;
    db::set_setting(pool, KEEP, &body.keep.to_string())
        .await
        .map_err(internal)?;
    Ok(Json(page(&state, &backups).await?))
}

/// Clears the running flag when a backup ends, however it ends.
struct Running(Arc<AtomicBool>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Write a backup now with `passphrase`, or the saved one, then keep only
/// the newest backups. The outcome is recorded for the page.
pub async fn back_up(
    state: &AppState,
    backups: &Backups,
    passphrase: Option<String>,
    now: i64,
) -> Result<BackupEntry, ApiFailure> {
    let settings = settings(state).await?;
    let Some(folder) = settings.folder else {
        return Err(bad("Choose a folder for backups first."));
    };
    let passphrase = match passphrase.filter(|p| !p.is_empty()) {
        Some(p) => p,
        None => saved_passphrase(state)
            .await?
            .ok_or_else(|| bad("Enter a passphrase, or save one for scheduled backups."))?,
    };
    if backups
        .running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "A backup is being written already.",
        ));
    }
    let _running = Running(backups.running.clone());
    let folder = PathBuf::from(folder);
    let made = archive::create(&state.db, &backups.sources, &folder, &passphrase, now).await;
    let pool = &state.db;
    match made {
        Ok(file) => {
            let keep = settings.keep as usize;
            tokio::task::spawn_blocking(move || archive::prune(&folder, keep))
                .await
                .map_err(internal)?;
            db::set_setting(pool, LAST_AT, &now.to_string())
                .await
                .map_err(internal)?;
            db::set_setting(pool, LAST_ERROR, "")
                .await
                .map_err(internal)?;
            Ok(entry(file))
        }
        Err(e) => {
            let _ = db::set_setting(pool, LAST_ERROR, &e.to_string()).await;
            Err(refused(e))
        }
    }
}

async fn run(
    State(state): State<Arc<AppState>>,
    Extension(backups): Extension<Arc<Backups>>,
    Json(body): Json<RunBackup>,
) -> ApiResult<BackupEntry> {
    let now = services::projects::now_ms();
    Ok(Json(back_up(&state, &backups, body.passphrase, now).await?))
}

fn backup_file(path: &str) -> Result<PathBuf, ApiFailure> {
    let path = PathBuf::from(path.trim());
    if !path.is_absolute() || !path.is_file() {
        return Err(bad("That backup file was not found."));
    }
    Ok(path)
}

async fn inspect(Json(body): Json<OpenBackup>) -> ApiResult<BackupInfo> {
    let path = backup_file(&body.path)?;
    let passphrase = body.passphrase;
    let manifest = tokio::task::spawn_blocking(move || archive::inspect(&path, &passphrase))
        .await
        .map_err(internal)?
        .map_err(refused)?;
    Ok(Json(info(manifest)))
}

async fn restore(
    Extension(backups): Extension<Arc<Backups>>,
    Json(body): Json<OpenBackup>,
) -> ApiResult<BackupInfo> {
    if !body.confirm {
        return Err(bad(
            "Confirm the restore: it replaces everything Ingenious keeps.",
        ));
    }
    let path = backup_file(&body.path)?;
    let passphrase = body.passphrase;
    let data_dir = backups.sources.data_dir.clone();
    let manifest =
        tokio::task::spawn_blocking(move || archive::stage(&path, &passphrase, &data_dir))
            .await
            .map_err(internal)?
            .map_err(refused)?;
    tracing::info!("a backup is staged and will be restored at the next start");
    Ok(Json(info(manifest)))
}

async fn cancel_restore(
    State(state): State<Arc<AppState>>,
    Extension(backups): Extension<Arc<Backups>>,
) -> ApiResult<BackupState> {
    archive::cancel_pending(&backups.sources.data_dir).map_err(internal)?;
    Ok(Json(page(&state, &backups).await?))
}

/// Whether a scheduled backup is due at `now`.
fn due(schedule: BackupSchedule, last_at: Option<i64>, now: i64) -> bool {
    match schedule.every_ms() {
        Some(every) => last_at.is_none_or(|last| now - last >= every),
        None => false,
    }
}

/// Make scheduled backups while the host is up. A backup that fails is
/// recorded for the page and tried again at the next tick after the
/// period, not every minute.
pub fn spawn(state: Arc<AppState>, backups: Arc<Backups>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut last_try: Option<i64> = None;
        loop {
            tick.tick().await;
            let now = services::projects::now_ms();
            let Ok(settings) = settings(&state).await else {
                continue;
            };
            if settings.folder.is_none() || !settings.has_passphrase {
                continue;
            }
            let last_at: Option<i64> = setting(&state, LAST_AT)
                .await
                .ok()
                .flatten()
                .and_then(|t| t.parse().ok());
            let since = match (last_at, last_try) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
            if !due(settings.schedule, since, now) {
                continue;
            }
            last_try = Some(now);
            if let Err(e) = back_up(&state, &backups, None, now).await {
                tracing::warn!(error = ?e, "scheduled backup failed");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedules::tests::Done;
    use agent::Agent;
    use serde_json::{json, Value};
    use services::EventService;
    use std::sync::atomic::AtomicUsize;

    fn temp() -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ingenious-backup-api-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    async fn serve(root: &Path) -> (Arc<AppState>, Arc<Backups>, String) {
        crate::test_support::chat_data_dir();
        archive::set_iterations_for_tests(1_000);
        let events = EventService::new();
        let data_dir = root.join("data");
        std::fs::create_dir_all(&data_dir).unwrap();
        let db_path = data_dir.join("ingenious.db");
        let pool = db::connect(db_path.to_str().unwrap()).await.unwrap();
        let mut settings = crate::settings::Settings::default();
        settings.secrets = Some(
            services::secrets::SecretStore::open(pool.clone(), &data_dir.join("secret.key"))
                .unwrap(),
        );
        let state = Arc::new(AppState {
            db: pool,
            agent: Agent::new(Arc::new(Done), events.clone()),
            events,
            terminals: Default::default(),
            settings,
        });
        let backups = Backups::new(Sources { db_path, data_dir });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = router()
            .layer(Extension(backups.clone()))
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (state, backups, format!("http://{addr}/api/settings/backup"))
    }

    async fn send(method: reqwest::Method, url: String, body: Value) -> (u16, Value) {
        let res = reqwest::Client::new()
            .request(method, url)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = res.status().as_u16();
        (status, res.json().await.unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn backs_up_inspects_and_stages_a_restore() {
        let root = temp();
        let (state, backups, base) = serve(&root).await;
        let folder = root.join("backups");
        use reqwest::Method as M;

        let page: Value = reqwest::get(base.clone())
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(page["settings"]["keep"], DEFAULT_KEEP);
        assert_eq!(page["settings"]["has_passphrase"], false);

        // A schedule needs a folder and a passphrase.
        let (status, _) = send(
            M::PUT,
            format!("{base}/settings"),
            json!({ "folder": folder, "schedule": "daily", "keep": 2, "passphrase": null }),
        )
        .await;
        assert_eq!(status, 400);
        let (status, _) = send(
            M::PUT,
            format!("{base}/settings"),
            json!({ "folder": "relative/path", "schedule": "off", "keep": 2, "passphrase": null }),
        )
        .await;
        assert_eq!(status, 400);
        let (status, page) = send(
            M::PUT,
            format!("{base}/settings"),
            json!({ "folder": folder, "schedule": "daily", "keep": 2, "passphrase": "s3cret pass" }),
        )
        .await;
        assert_eq!(status, 200, "{page}");
        assert_eq!(page["settings"]["has_passphrase"], true);
        assert_eq!(page["settings"]["schedule"], "daily");
        // The passphrase is never a plain setting.
        assert!(db::get_setting(&state.db, PASSPHRASE)
            .await
            .unwrap()
            .is_none());

        // Three backups with the saved passphrase; the folder keeps two.
        for at in [1_700_000_000_000i64, 1_700_000_001_000, 1_700_000_002_000] {
            back_up(&state, &backups, None, at).await.unwrap();
        }
        let page: Value = reqwest::get(base.clone())
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let files = page["files"].as_array().unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(page["last_at"], 1_700_000_002_000i64);
        assert_eq!(page["last_error"], Value::Null);
        let path = files[0]["path"].as_str().unwrap().to_string();

        let (status, body) = send(
            M::POST,
            format!("{base}/inspect"),
            json!({ "path": path, "passphrase": "wrong" }),
        )
        .await;
        assert_eq!(status, 400);
        assert!(body.to_string().contains("passphrase"), "{body}");
        let (status, body) = send(
            M::POST,
            format!("{base}/inspect"),
            json!({ "path": path, "passphrase": "s3cret pass" }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["created_at"], 1_700_000_002_000i64);

        // A restore needs confirming, then waits for the next start.
        let (status, _) = send(
            M::POST,
            format!("{base}/restore"),
            json!({ "path": path, "passphrase": "s3cret pass" }),
        )
        .await;
        assert_eq!(status, 400);
        let (status, _) = send(
            M::POST,
            format!("{base}/restore"),
            json!({ "path": path, "passphrase": "s3cret pass", "confirm": true }),
        )
        .await;
        assert_eq!(status, 200);
        let page: Value = reqwest::get(base.clone())
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(page["pending"]["created_at"], 1_700_000_002_000i64);
        let (status, page) = send(M::DELETE, format!("{base}/restore"), json!({})).await;
        assert_eq!(status, 200);
        assert_eq!(page["pending"], Value::Null);

        // Removing the passphrase turns a schedule into an error.
        let (status, _) = send(
            M::PUT,
            format!("{base}/settings"),
            json!({ "folder": folder, "schedule": "weekly", "keep": 2, "passphrase": "" }),
        )
        .await;
        assert_eq!(status, 400);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn backups_fall_due_by_their_schedule() {
        let day = 24 * 60 * 60 * 1000;
        assert!(!due(BackupSchedule::Off, None, 10 * day));
        assert!(due(BackupSchedule::Daily, None, 0));
        assert!(!due(BackupSchedule::Daily, Some(day), day + day - 1));
        assert!(due(BackupSchedule::Daily, Some(day), 2 * day));
        assert!(!due(BackupSchedule::Weekly, Some(0), 6 * day));
        assert!(due(BackupSchedule::Weekly, Some(0), 7 * day));
    }
}
