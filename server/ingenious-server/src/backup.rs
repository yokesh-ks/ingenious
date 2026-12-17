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
    S3Settings, SaveBackupSettings, SaveS3Settings,
};
use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post, put},
    Extension, Json, Router,
};
use services::backup::{self as archive, BackupError, BackupFile, Sources};

use crate::{
    projects::ApiFailure,
    s3::{self, S3Config, S3Error, S3},
    state::AppState,
};

/// Where the passphrase for scheduled backups is kept in the secret store.
const PASSPHRASE: &str = "backup.passphrase";
const FOLDER: &str = "backup.folder";
const SCHEDULE: &str = "backup.schedule";
const KEEP: &str = "backup.keep";
const LAST_AT: &str = "backup.last_at";
const LAST_ERROR: &str = "backup.last_error";
const S3_ENABLED: &str = "backup.s3.enabled";
const S3_ENDPOINT: &str = "backup.s3.endpoint";
const S3_REGION: &str = "backup.s3.region";
const S3_BUCKET: &str = "backup.s3.bucket";
const S3_PREFIX: &str = "backup.s3.prefix";
const S3_PATH_STYLE: &str = "backup.s3.path_style";
/// Where the storage keys are kept in the secret store.
const S3_ACCESS_KEY: &str = "backup.s3.access_key";
const S3_SECRET_KEY: &str = "backup.s3.secret_key";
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
        .route("/api/settings/backup/s3", put(save_s3))
        .route("/api/settings/backup/s3/test", post(test_s3))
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

async fn secret(state: &AppState, name: &str) -> Result<Option<String>, ApiFailure> {
    match &state.settings.secrets {
        Some(store) => store
            .get(name)
            .await
            .map(|p| p.filter(|p| !p.is_empty()))
            .map_err(internal),
        None => Ok(None),
    }
}

async fn saved_passphrase(state: &AppState) -> Result<Option<String>, ApiFailure> {
    secret(state, PASSPHRASE).await
}

/// Save `value` as the secret `name`; an empty one removes it.
async fn keep_secret(state: &AppState, name: &str, value: &str) -> Result<(), ApiFailure> {
    let Some(store) = &state.settings.secrets else {
        return Err(ApiFailure::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "The secret store is not available, so this cannot be saved.",
        ));
    };
    if value.is_empty() {
        store.remove(name).await.map_err(internal)?;
    } else {
        store.set(name, value).await.map_err(internal)?;
    }
    Ok(())
}

async fn s3_settings(state: &AppState) -> Result<S3Settings, ApiFailure> {
    let text = |v: Option<String>| v.unwrap_or_default();
    Ok(S3Settings {
        enabled: setting(state, S3_ENABLED).await?.as_deref() == Some("true"),
        endpoint: text(setting(state, S3_ENDPOINT).await?),
        region: text(setting(state, S3_REGION).await?),
        bucket: text(setting(state, S3_BUCKET).await?),
        prefix: text(setting(state, S3_PREFIX).await?),
        path_style: setting(state, S3_PATH_STYLE).await?.as_deref() != Some("false"),
        has_keys: secret(state, S3_ACCESS_KEY).await?.is_some()
            && secret(state, S3_SECRET_KEY).await?.is_some(),
    })
}

/// The storage client and the prefix backups go under, when S3 is turned
/// on and its keys are saved.
async fn s3_client(state: &AppState) -> Result<Option<(S3, String)>, ApiFailure> {
    let settings = s3_settings(state).await?;
    if !settings.enabled {
        return Ok(None);
    }
    let (Some(access_key), Some(secret_key)) = (
        secret(state, S3_ACCESS_KEY).await?,
        secret(state, S3_SECRET_KEY).await?,
    ) else {
        return Ok(None);
    };
    let client = S3::new(S3Config {
        endpoint: settings.endpoint,
        region: settings.region,
        bucket: settings.bucket,
        path_style: settings.path_style,
        access_key,
        secret_key,
    })
    .map_err(storage)?;
    Ok(Some((client, settings.prefix)))
}

fn storage(err: S3Error) -> ApiFailure {
    let status = match err {
        S3Error::Address(_) => StatusCode::BAD_REQUEST,
        _ => StatusCode::BAD_GATEWAY,
    };
    ApiFailure::new(status, err.to_string())
}

/// `prefix` as kept: no leading `/`, and ending in `/` when set.
pub fn normal_prefix(prefix: &str) -> String {
    let trimmed = prefix.trim().trim_start_matches('/');
    if trimmed.is_empty() || trimmed.ends_with('/') {
        trimmed.to_string()
    } else {
        format!("{trimmed}/")
    }
}

/// Whether `name`, under the prefix, is a backup this host made.
fn ours(name: &str) -> bool {
    name.starts_with("ingenious-backup-")
        && name.ends_with(&format!(".{}", archive::EXTENSION))
        && !name.contains('/')
}

/// The backups in the bucket under `prefix`, newest first.
async fn remote_backups(client: &S3, prefix: &str) -> Result<Vec<BackupEntry>, S3Error> {
    let mut found: Vec<BackupEntry> = client
        .list(prefix)
        .await?
        .into_iter()
        .filter_map(|object| {
            let name = object.key.strip_prefix(prefix)?.to_string();
            ours(&name).then_some(BackupEntry {
                name,
                path: object.key,
                size: object.size,
                modified: object.modified,
            })
        })
        .collect();
    found.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(found)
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
        s3: s3_settings(state).await?,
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
    let (remote, remote_error) = match s3_client(state).await {
        Ok(Some((client, prefix))) => match remote_backups(&client, &prefix).await {
            Ok(found) => (found, None),
            Err(e) => (Vec::new(), Some(e.to_string())),
        },
        Ok(None) => (Vec::new(), None),
        Err(e) => (Vec::new(), Some(e.message().to_string())),
    };
    Ok(BackupState {
        settings,
        remote,
        remote_error,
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
    let somewhere = folder.is_some() || s3_settings(&state).await?.enabled;
    if body.schedule != BackupSchedule::Off && (!somewhere || !passphrase_after) {
        return Err(bad(
            "Scheduled backups need a folder or S3 storage, and a saved passphrase.",
        ));
    }
    if let Some(passphrase) = &body.passphrase {
        keep_secret(&state, PASSPHRASE, passphrase).await?;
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
    let remote = s3_client(state).await?;
    let local = settings.folder.clone().map(PathBuf::from);
    if local.is_none() && remote.is_none() {
        return Err(bad("Choose a folder or S3 storage for backups first."));
    }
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
    let folder = local
        .clone()
        .unwrap_or_else(|| backups.sources.data_dir.join(archive::OUTBOX));
    let made = archive::create(
        &state.db,
        &backups.sources,
        &folder,
        &passphrase,
        now,
        state.settings.secrets.as_ref(),
    )
    .await;
    let pool = &state.db;
    let file = match made {
        Ok(file) => file,
        Err(e) => {
            let _ = db::set_setting(pool, LAST_ERROR, &e.to_string()).await;
            return Err(refused(e));
        }
    };
    let keep = settings.keep as usize;
    let uploaded = match &remote {
        Some((client, prefix)) => {
            let key = format!("{prefix}{}", file.name);
            let sent = client.upload(&key, Path::new(&file.path)).await;
            if sent.is_ok() {
                prune_remote(client, prefix, keep).await;
            }
            sent
        }
        None => Ok(()),
    };
    match &local {
        Some(folder) => {
            let folder = folder.clone();
            tokio::task::spawn_blocking(move || archive::prune(&folder, keep))
                .await
                .map_err(internal)?;
        }
        // Only S3 keeps it: the copy here was only on its way.
        None => {
            let _ = tokio::fs::remove_file(&file.path).await;
        }
    }
    if let Err(e) = uploaded {
        let message = format!("The upload to S3 storage failed: {e}");
        let _ = db::set_setting(pool, LAST_ERROR, &message).await;
        return Err(ApiFailure::new(StatusCode::BAD_GATEWAY, message));
    }
    db::set_setting(pool, LAST_AT, &now.to_string())
        .await
        .map_err(internal)?;
    db::set_setting(pool, LAST_ERROR, "")
        .await
        .map_err(internal)?;
    Ok(entry(file))
}

/// Delete all but the newest `keep` backups this host made under `prefix`.
async fn prune_remote(client: &S3, prefix: &str, keep: usize) {
    let Ok(found) = remote_backups(client, prefix).await else {
        return;
    };
    for old in found.into_iter().skip(keep.max(1)) {
        if let Err(e) = client.delete(&old.path).await {
            tracing::warn!(error = %e, key = %old.path, "could not delete an old backup in S3 storage");
        }
    }
}

async fn save_s3(
    State(state): State<Arc<AppState>>,
    Extension(backups): Extension<Arc<Backups>>,
    Json(body): Json<SaveS3Settings>,
) -> ApiResult<BackupState> {
    let endpoint = body.endpoint.trim().trim_end_matches('/').to_string();
    let region = body.region.trim().to_string();
    let bucket = body.bucket.trim().to_string();
    let prefix = normal_prefix(&body.prefix);
    if body.enabled {
        s3::checked_endpoint(&endpoint).map_err(storage)?;
        if bucket.is_empty() || region.is_empty() {
            return Err(bad("S3 storage needs a bucket and a region."));
        }
        let key_after = |given: &Option<String>, saved: bool| match given {
            Some(k) => !k.is_empty(),
            None => saved,
        };
        let saved = s3_settings(&state).await?.has_keys;
        if !key_after(&body.access_key, saved) || !key_after(&body.secret_key, saved) {
            return Err(bad("S3 storage needs an access key and a secret key."));
        }
    } else if settings(&state).await?.folder.is_none()
        && BackupSchedule::from_stored(&setting(&state, SCHEDULE).await?.unwrap_or_default())
            != BackupSchedule::Off
    {
        return Err(bad(
            "Scheduled backups need a folder or S3 storage. Choose a folder or turn the schedule off first.",
        ));
    }
    if let Some(key) = body.access_key.as_deref() {
        keep_secret(&state, S3_ACCESS_KEY, key.trim()).await?;
    }
    if let Some(key) = body.secret_key.as_deref() {
        keep_secret(&state, S3_SECRET_KEY, key.trim()).await?;
    }
    let pool = &state.db;
    for (name, value) in [
        (S3_ENABLED, body.enabled.to_string()),
        (S3_ENDPOINT, endpoint),
        (S3_REGION, region),
        (S3_BUCKET, bucket),
        (S3_PREFIX, prefix),
        (S3_PATH_STYLE, body.path_style.to_string()),
    ] {
        db::set_setting(pool, name, &value)
            .await
            .map_err(internal)?;
    }
    Ok(Json(page(&state, &backups).await?))
}

/// List the bucket with the saved settings, to check they work.
async fn test_s3(State(state): State<Arc<AppState>>) -> ApiResult<Vec<BackupEntry>> {
    let Some((client, prefix)) = s3_client(&state).await? else {
        return Err(bad("Turn on S3 storage and save its keys first."));
    };
    Ok(Json(
        remote_backups(&client, &prefix).await.map_err(storage)?,
    ))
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
    State(state): State<Arc<AppState>>,
    Extension(backups): Extension<Arc<Backups>>,
    Json(body): Json<OpenBackup>,
) -> ApiResult<BackupInfo> {
    if !body.confirm {
        return Err(bad(
            "Confirm the restore: it replaces everything Ingenious keeps.",
        ));
    }
    let data_dir = backups.sources.data_dir.clone();
    let (path, downloaded) = if body.remote {
        let Some((client, prefix)) = s3_client(&state).await? else {
            return Err(bad("S3 storage is not turned on."));
        };
        let name = body
            .path
            .strip_prefix(prefix.as_str())
            .filter(|name| ours(name))
            .ok_or_else(|| bad("That is not one of the backups in S3 storage."))?
            .to_string();
        let outbox = data_dir.join(archive::OUTBOX);
        tokio::fs::create_dir_all(&outbox).await.map_err(internal)?;
        let to = outbox.join(&name);
        client.download(&body.path, &to).await.map_err(storage)?;
        (to, true)
    } else {
        (backup_file(&body.path)?, false)
    };
    let passphrase = body.passphrase;
    let from = path.clone();
    let staged = tokio::task::spawn_blocking(move || archive::stage(&from, &passphrase, &data_dir))
        .await
        .map_err(internal);
    if downloaded {
        let _ = tokio::fs::remove_file(&path).await;
    }
    let manifest = staged?.map_err(refused)?;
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
            if (settings.folder.is_none() && !settings.s3.enabled) || !settings.has_passphrase {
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
        let settings = crate::settings::Settings {
            secrets: Some(
                services::secrets::SecretStore::open(pool.clone(), &data_dir.join("secret.key"))
                    .unwrap(),
            ),
            ..Default::default()
        };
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

    #[tokio::test]
    async fn backs_up_to_s3_storage_and_restores_from_it() {
        use reqwest::Method as M;
        let root = temp();
        let (state, backups, base) = serve(&root).await;
        let (bucket, endpoint) = crate::s3::tests::fake("AKIDBACKUP").await;

        // Keys are needed, and http only to this machine.
        let s3 = |endpoint: &str, access: Value| {
            json!({
                "enabled": true, "endpoint": endpoint, "region": "auto", "bucket": "backups",
                "prefix": "/laptop", "path_style": true,
                "access_key": access, "secret_key": "shh"
            })
        };
        let (status, _) = send(M::PUT, format!("{base}/s3"), s3(&endpoint, Value::Null)).await;
        assert_eq!(status, 400);
        let (status, _) = send(
            M::PUT,
            format!("{base}/s3"),
            s3("http://storage.example.com", json!("AKIDBACKUP")),
        )
        .await;
        assert_eq!(status, 400);
        let (status, page) = send(
            M::PUT,
            format!("{base}/s3"),
            s3(&endpoint, json!("AKIDBACKUP")),
        )
        .await;
        assert_eq!(status, 200, "{page}");
        assert_eq!(page["settings"]["s3"]["prefix"], "laptop/");
        assert_eq!(page["settings"]["s3"]["has_keys"], true);
        assert!(db::get_setting(&state.db, S3_SECRET_KEY)
            .await
            .unwrap()
            .is_none());
        assert!(!page.to_string().contains("shh"));

        // No folder: the backup goes only to the bucket, keeping two.
        let (status, _) = send(
            M::PUT,
            format!("{base}/settings"),
            json!({ "folder": null, "schedule": "weekly", "keep": 2, "passphrase": "pass" }),
        )
        .await;
        assert_eq!(status, 200);
        for at in [1_700_000_000_000i64, 1_700_000_001_000, 1_700_000_002_000] {
            back_up(&state, &backups, None, at).await.unwrap();
        }
        let keys: Vec<String> = bucket.lock().unwrap().objects.keys().cloned().collect();
        assert_eq!(keys.len(), 2, "{keys:?}");
        assert!(keys
            .iter()
            .all(|k| k.starts_with("laptop/ingenious-backup-")));
        let outbox = backups.sources.data_dir.join(archive::OUTBOX);
        assert_eq!(std::fs::read_dir(&outbox).unwrap().count(), 0);

        let page: Value = reqwest::get(base.clone())
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(page["files"].as_array().unwrap().len(), 0);
        let remote = page["remote"].as_array().unwrap();
        assert_eq!(remote.len(), 2);
        assert_eq!(page["remote_error"], Value::Null);
        let key = remote[0]["path"].as_str().unwrap().to_string();

        let (status, body) = send(
            M::POST,
            format!("{base}/restore"),
            json!({ "path": "elsewhere/x.ingbak", "passphrase": "pass", "confirm": true, "remote": true }),
        )
        .await;
        assert_eq!(status, 400, "{body}");
        let (status, body) = send(
            M::POST,
            format!("{base}/restore"),
            json!({ "path": key, "passphrase": "pass", "confirm": true, "remote": true }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert!(archive::pending(&backups.sources.data_dir).is_some());
        assert_eq!(std::fs::read_dir(&outbox).unwrap().count(), 0);

        // Turning S3 off with a schedule and no folder is refused.
        let mut off = s3(&endpoint, Value::Null);
        off["enabled"] = json!(false);
        let (status, _) = send(M::PUT, format!("{base}/s3"), off).await;
        assert_eq!(status, 400);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prefixes_are_kept_tidy() {
        assert_eq!(normal_prefix(""), "");
        assert_eq!(normal_prefix(" /a/b "), "a/b/");
        assert_eq!(normal_prefix("x/"), "x/");
        assert!(ours("ingenious-backup-20260101-000000.ingbak"));
        assert!(!ours("sub/ingenious-backup-20260101-000000.ingbak"));
        assert!(!ours("notes.ingbak"));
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
