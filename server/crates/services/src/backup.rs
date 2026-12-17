//! Encrypted backups of everything Ingenious keeps (PRD 2.0 §15).
//!
//! A backup is one file: a gzipped tar of a database snapshot, the secret
//! key and session logs that sit beside the database, and the data folder,
//! sealed with a passphrase. The passphrase becomes an AES-256-GCM key by
//! PBKDF2-HMAC-SHA256, and the archive is sealed in 1 MiB chunks, each with
//! its own nonce, so a backup of any size streams through a little memory.
//! The last chunk's nonce is marked as last, so a cut-off file does not
//! open as a whole one.
//!
//! A restore never swaps files under a running host. It unpacks the backup
//! into `restore-pending` in the data folder, and the next start moves the
//! current data aside to `restore-previous-<time>` and puts the backup's in
//! its place ([`apply_pending`]).

use std::{
    fs,
    io::{self, Read, Write},
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

use aes_gcm::{
    aead::{rand_core::RngCore, Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

/// The first bytes of every backup file.
const MAGIC: &[u8; 17] = b"INGENIOUS-BACKUP\x01";
/// The archive layout this build writes and reads.
pub const FORMAT: u32 = 1;
/// Plain bytes per sealed chunk.
const CHUNK: usize = 1 << 20;
/// AES-GCM's tag, added to each chunk.
const TAG: usize = 16;
const SALT: usize = 16;
const PREFIX: usize = 7;
/// PBKDF2 rounds for a new backup (OWASP's figure for HMAC-SHA256).
pub const ITERATIONS: u32 = 600_000;
/// The fewest and most rounds a backup may claim, so a damaged or
/// hostile header can neither weaken the key nor stall the host.
const MIN_ITERATIONS: u32 = 1_000;
const MAX_ITERATIONS: u32 = 10_000_000;
/// The file ending of a backup.
pub const EXTENSION: &str = "ingbak";
/// The folder, in the data folder, a staged restore waits in.
pub const PENDING: &str = "restore-pending";
/// The prefix of the folders a restore moves the old data into.
pub const PREVIOUS: &str = "restore-previous-";
/// The folder, in the data folder, a backup waits in while it goes to
/// S3-compatible storage, and a downloaded one while it is restored.
pub const OUTBOX: &str = "backup-outbox";
/// Written last when a restore is fully unpacked.
const READY: &str = ".ready";

static ROUNDS: AtomicU32 = AtomicU32::new(ITERATIONS);

/// Use fewer PBKDF2 rounds for new backups, so tests stay quick. Never
/// lower than the reader accepts.
#[doc(hidden)]
pub fn set_iterations_for_tests(rounds: u32) {
    ROUNDS.store(rounds.max(MIN_ITERATIONS), Ordering::Relaxed);
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum BackupError {
    #[error("The passphrase is wrong, or the backup is damaged.")]
    WrongPassphrase,
    #[error("The backup is damaged: {0}")]
    Damaged(String),
    #[error("This file is not an Ingenious backup.")]
    NotABackup,
    #[error("This backup was made by a newer Ingenious (format {0}).")]
    Newer(u32),
    #[error("A passphrase is needed.")]
    NoPassphrase,
    #[error("{0}")]
    Io(String),
}

impl From<io::Error> for BackupError {
    fn from(e: io::Error) -> Self {
        match e
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<BackupError>())
        {
            Some(known) => known.clone(),
            None => BackupError::Io(e.to_string()),
        }
    }
}

impl Clone for BackupError {
    fn clone(&self) -> Self {
        match self {
            Self::WrongPassphrase => Self::WrongPassphrase,
            Self::Damaged(s) => Self::Damaged(s.clone()),
            Self::NotABackup => Self::NotABackup,
            Self::Newer(n) => Self::Newer(*n),
            Self::NoPassphrase => Self::NoPassphrase,
            Self::Io(s) => Self::Io(s.clone()),
        }
    }
}

fn io_err(e: BackupError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

fn key(passphrase: &str, salt: &[u8], rounds: u32) -> Aes256Gcm {
    let mut key = [0u8; 32];
    ring::pbkdf2::derive(
        ring::pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(rounds).unwrap_or(NonZeroU32::MIN),
        salt,
        passphrase.as_bytes(),
        &mut key,
    );
    let cipher = Aes256Gcm::new_from_slice(&key).expect("32-byte key");
    key.fill(0);
    cipher
}

fn nonce(prefix: &[u8; PREFIX], counter: u32, last: bool) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[..PREFIX].copy_from_slice(prefix);
    n[PREFIX..PREFIX + 4].copy_from_slice(&counter.to_be_bytes());
    n[11] = u8::from(last);
    n
}

/// Seals what is written to it, chunk by chunk. Call [`finish`](Self::finish)
/// to seal the last chunk; a writer dropped without it leaves a file that
/// will not open.
pub struct EncryptWriter<W: Write> {
    inner: W,
    cipher: Aes256Gcm,
    prefix: [u8; PREFIX],
    counter: u32,
    buffer: Vec<u8>,
}

impl<W: Write> EncryptWriter<W> {
    pub fn new(mut inner: W, passphrase: &str) -> io::Result<Self> {
        let rounds = ROUNDS.load(Ordering::Relaxed);
        let mut salt = [0u8; SALT];
        let mut prefix = [0u8; PREFIX];
        OsRng.fill_bytes(&mut salt);
        OsRng.fill_bytes(&mut prefix);
        inner.write_all(MAGIC)?;
        inner.write_all(&rounds.to_be_bytes())?;
        inner.write_all(&salt)?;
        inner.write_all(&prefix)?;
        Ok(Self {
            inner,
            cipher: key(passphrase, &salt, rounds),
            prefix,
            counter: 0,
            buffer: Vec::with_capacity(CHUNK + 1),
        })
    }

    fn seal(&mut self, len: usize, last: bool) -> io::Result<()> {
        let n = nonce(&self.prefix, self.counter, last);
        let sealed = self
            .cipher
            .encrypt(Nonce::from_slice(&n), &self.buffer[..len])
            .map_err(|_| io::Error::other("could not seal a chunk"))?;
        self.inner.write_all(&(sealed.len() as u32).to_be_bytes())?;
        self.inner.write_all(&sealed)?;
        self.buffer.drain(..len);
        self.counter = self
            .counter
            .checked_add(1)
            .ok_or_else(|| io::Error::other("backup too large"))?;
        Ok(())
    }

    /// Seal what is left and hand back the inner writer.
    pub fn finish(mut self) -> io::Result<W> {
        let len = self.buffer.len();
        self.seal(len, true)?;
        self.inner.flush()?;
        Ok(self.inner)
    }
}

impl<W: Write> Write for EncryptWriter<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.buffer.extend_from_slice(data);
        // Keep at least one byte back, so the last chunk is sealed as last.
        while self.buffer.len() > CHUNK {
            self.seal(CHUNK, false)?;
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Opens what [`EncryptWriter`] sealed. A wrong passphrase fails on the
/// first read with [`BackupError::WrongPassphrase`].
pub struct DecryptReader<R: Read> {
    inner: R,
    cipher: Aes256Gcm,
    prefix: [u8; PREFIX],
    counter: u32,
    plain: Vec<u8>,
    at: usize,
    next: Option<u32>,
    started: bool,
    done: bool,
}

/// Read a chunk length, or `None` at a clean end of the file.
fn read_len<R: Read>(inner: &mut R) -> io::Result<Option<u32>> {
    let mut buf = [0u8; 4];
    let mut got = 0;
    while got < 4 {
        match inner.read(&mut buf[got..])? {
            0 if got == 0 => return Ok(None),
            0 => return Err(io_err(BackupError::Damaged("the file is cut off".into()))),
            n => got += n,
        }
    }
    Ok(Some(u32::from_be_bytes(buf)))
}

impl<R: Read> DecryptReader<R> {
    pub fn new(mut inner: R, passphrase: &str) -> Result<Self, BackupError> {
        let mut magic = [0u8; 17];
        inner
            .read_exact(&mut magic)
            .map_err(|_| BackupError::NotABackup)?;
        if &magic[..16] != &MAGIC[..16] {
            return Err(BackupError::NotABackup);
        }
        if magic[16] != MAGIC[16] {
            return Err(BackupError::Newer(u32::from(magic[16])));
        }
        let mut rounds = [0u8; 4];
        let mut salt = [0u8; SALT];
        let mut prefix = [0u8; PREFIX];
        let short = |_| BackupError::Damaged("the header is cut off".into());
        inner.read_exact(&mut rounds).map_err(short)?;
        inner.read_exact(&mut salt).map_err(short)?;
        inner.read_exact(&mut prefix).map_err(short)?;
        let rounds = u32::from_be_bytes(rounds);
        if !(MIN_ITERATIONS..=MAX_ITERATIONS).contains(&rounds) {
            return Err(BackupError::Damaged("the header is not valid".into()));
        }
        Ok(Self {
            inner,
            cipher: key(passphrase, &salt, rounds),
            prefix,
            counter: 0,
            plain: Vec::new(),
            at: 0,
            next: None,
            started: false,
            done: false,
        })
    }

    fn open_next(&mut self) -> io::Result<()> {
        let len = match self.next.take() {
            Some(len) => len,
            None if !self.started => match read_len(&mut self.inner)? {
                Some(len) => len,
                None => return Err(io_err(BackupError::Damaged("the file is empty".into()))),
            },
            None => return Err(io_err(BackupError::Damaged("the file is cut off".into()))),
        };
        self.started = true;
        let len = len as usize;
        if !(TAG..=CHUNK + TAG).contains(&len) {
            return Err(io_err(BackupError::Damaged(
                "a chunk is the wrong size".into(),
            )));
        }
        let mut sealed = vec![0u8; len];
        self.inner
            .read_exact(&mut sealed)
            .map_err(|_| io_err(BackupError::Damaged("the file is cut off".into())))?;
        self.next = read_len(&mut self.inner)?;
        let last = self.next.is_none();
        let n = nonce(&self.prefix, self.counter, last);
        self.plain = self
            .cipher
            .decrypt(Nonce::from_slice(&n), sealed.as_ref())
            .map_err(|_| {
                io_err(if self.counter == 0 {
                    BackupError::WrongPassphrase
                } else {
                    BackupError::Damaged("a chunk does not open".into())
                })
            })?;
        self.at = 0;
        self.counter = self.counter.wrapping_add(1);
        self.done = last;
        Ok(())
    }
}

impl<R: Read> Read for DecryptReader<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.at >= self.plain.len() {
            if self.done {
                return Ok(0);
            }
            self.open_next()?;
        }
        let n = out.len().min(self.plain.len() - self.at);
        out[..n].copy_from_slice(&self.plain[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// The first entry of every backup.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub format: u32,
    /// Unix milliseconds.
    pub created_at: i64,
    pub app_version: String,
}

/// Where Ingenious keeps what a backup holds.
#[derive(Debug, Clone)]
pub struct Sources {
    /// The database file.
    pub db_path: PathBuf,
    /// The data folder (`utils::data_dir()`).
    pub data_dir: PathBuf,
}

impl Sources {
    fn db_dir(&self) -> PathBuf {
        match self.db_path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        }
    }

    fn db_name(&self) -> String {
        self.db_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "ingenious.db".into())
    }

    /// The database file and its SQLite companions.
    fn db_family(&self) -> Vec<PathBuf> {
        let name = self.db_name();
        let dir = self.db_dir();
        ["", "-wal", "-shm", "-journal"]
            .iter()
            .map(|suffix| dir.join(format!("{name}{suffix}")))
            .collect()
    }

    /// What sits beside the database and goes in the backup's `db/`.
    fn beside_db(&self) -> [PathBuf; 2] {
        let dir = self.db_dir();
        [dir.join("secret.key"), dir.join("sessions")]
    }
}

/// One backup file in a folder.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupFile {
    pub name: String,
    pub path: String,
    pub size: u64,
    /// Unix milliseconds.
    pub modified: i64,
}

fn canon(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Whether a data-folder entry stays out of the backup: restore folders,
/// git worktrees, half-written files, the backup folder itself and what
/// already goes in under `db/`.
fn skipped(path: &Path, top: bool, skip: &[PathBuf]) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if name.ends_with(".tmp") {
        return true;
    }
    if top
        && (name == PENDING || name == OUTBOX || name.starts_with(PREVIOUS) || name == "worktrees")
    {
        return true;
    }
    let real = canon(path);
    skip.iter().any(|s| *s == real)
}

/// Add `dir` under `prefix`, leaving out links and anything `skip` names.
fn add_dir<W: Write>(
    tar: &mut tar::Builder<W>,
    dir: &Path,
    prefix: &Path,
    skip: &[PathBuf],
    top: bool,
) -> io::Result<()> {
    let mut entries: Vec<_> = match fs::read_dir(dir) {
        Ok(read) => read.filter_map(Result::ok).collect(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if skipped(&path, top, skip) {
            continue;
        }
        let kind = entry.file_type()?;
        let name = prefix.join(entry.file_name());
        if kind.is_dir() {
            tar.append_dir(&name, &path)?;
            add_dir(tar, &path, &name, skip, false)?;
        } else if kind.is_file() {
            tar.append_path_with_name(&path, &name)?;
        }
    }
    Ok(())
}

/// The name a backup made at `now` gets.
pub fn file_name(now: i64) -> String {
    let stamp = jiff::Timestamp::from_millisecond(now)
        .map(|t| t.strftime("%Y%m%d-%H%M%S").to_string())
        .unwrap_or_else(|_| now.to_string());
    format!("ingenious-backup-{stamp}.{EXTENSION}")
}

/// Write a backup of `sources` into `folder`, sealed with `passphrase`.
/// The database is copied with `VACUUM INTO`, so the copy is consistent
/// while the host keeps running.
pub async fn create(
    pool: &SqlitePool,
    sources: &Sources,
    folder: &Path,
    passphrase: &str,
    now: i64,
    secrets: Option<&crate::secrets::SecretStore>,
) -> Result<BackupFile, BackupError> {
    if passphrase.is_empty() {
        return Err(BackupError::NoPassphrase);
    }
    fs::create_dir_all(folder)?;
    let name = file_name(now);
    let snapshot = folder.join(format!(".{name}.db.tmp"));
    let _ = fs::remove_file(&snapshot);
    sqlx::query("VACUUM INTO ?1")
        .bind(snapshot.to_string_lossy().into_owned())
        .execute(pool)
        .await
        .map_err(|e| BackupError::Io(format!("could not copy the database: {e}")))?;
    // Values kept in the OS keychain go into the copy, encrypted, so the
    // backup restores every secret (ADR 0028).
    if let Some(store) = secrets {
        let sealed = async {
            let copy = db::connect(&snapshot.to_string_lossy())
                .await
                .map_err(|e| e.to_string())?;
            let done = store.seal_into(&copy).await;
            copy.close().await;
            done
        }
        .await;
        if let Err(err) = sealed {
            let _ = fs::remove_file(&snapshot);
            return Err(BackupError::Io(format!(
                "could not copy the secrets: {err}"
            )));
        }
    }
    let sources = sources.clone();
    let folder = folder.to_path_buf();
    let passphrase = passphrase.to_string();
    let snap = snapshot.clone();
    let written = tokio::task::spawn_blocking(move || {
        write_archive(&sources, &folder, &snap, &name, &passphrase, now)
    })
    .await
    .map_err(|e| BackupError::Io(e.to_string()));
    let _ = fs::remove_file(&snapshot);
    written?
}

fn write_archive(
    sources: &Sources,
    folder: &Path,
    snapshot: &Path,
    name: &str,
    passphrase: &str,
    now: i64,
) -> Result<BackupFile, BackupError> {
    let target = folder.join(name);
    let partial = folder.join(format!("{name}.tmp"));
    let file = fs::File::create(&partial)?;
    let result = (|| -> io::Result<()> {
        let sealed = EncryptWriter::new(io::BufWriter::new(file), passphrase)?;
        let gz = flate2::write::GzEncoder::new(sealed, flate2::Compression::default());
        let mut tar = tar::Builder::new(gz);
        tar.follow_symlinks(false);
        let manifest = serde_json::to_vec_pretty(&Manifest {
            format: FORMAT,
            created_at: now,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
        })?;
        let mut header = tar::Header::new_gnu();
        header.set_size(manifest.len() as u64);
        header.set_mode(0o600);
        header.set_mtime((now / 1000).max(0) as u64);
        header.set_cksum();
        tar.append_data(&mut header, "manifest.json", manifest.as_slice())?;
        tar.append_path_with_name(snapshot, "db/ingenious.db")?;
        let [key, sessions] = sources.beside_db();
        if key.is_file() {
            tar.append_path_with_name(&key, "db/secret.key")?;
        }
        if sessions.is_dir() {
            tar.append_dir("db/sessions", &sessions)?;
            add_dir(&mut tar, &sessions, Path::new("db/sessions"), &[], false)?;
        }
        let mut skip: Vec<PathBuf> = sources.db_family().iter().map(|p| canon(p)).collect();
        skip.extend(sources.beside_db().iter().map(|p| canon(p)));
        skip.push(canon(folder));
        tar.append_dir("data", &sources.data_dir).or_else(|_| {
            let mut dir = tar::Header::new_gnu();
            dir.set_entry_type(tar::EntryType::Directory);
            dir.set_size(0);
            dir.set_mode(0o700);
            dir.set_cksum();
            tar.append_data(&mut dir, "data", io::empty())
        })?;
        add_dir(&mut tar, &sources.data_dir, Path::new("data"), &skip, true)?;
        let gz = tar.into_inner()?;
        let sealed = gz.finish()?;
        let buffered = sealed.finish()?;
        buffered
            .into_inner()
            .map_err(|e| e.into_error())?
            .sync_all()?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&partial);
        return Err(e.into());
    }
    fs::rename(&partial, &target)?;
    describe(&target).ok_or_else(|| BackupError::Io("the backup vanished".into()))
}

fn describe(path: &Path) -> Option<BackupFile> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64);
    Some(BackupFile {
        name: path.file_name()?.to_string_lossy().into_owned(),
        path: path.to_string_lossy().into_owned(),
        size: meta.len(),
        modified,
    })
}

/// The backups in `folder`, newest first.
pub fn list(folder: &Path) -> Vec<BackupFile> {
    let Ok(read) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<BackupFile> = read
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == EXTENSION))
        .filter_map(|p| describe(&p))
        .collect();
    files.sort_by(|a, b| b.name.cmp(&a.name));
    files
}

/// Delete all but the newest `keep` backups in `folder`, and answer how
/// many went. Only files this module names are touched.
pub fn prune(folder: &Path, keep: usize) -> usize {
    let mut gone = 0;
    let ours = list(folder)
        .into_iter()
        .filter(|f| f.name.starts_with("ingenious-backup-"));
    for old in ours.skip(keep.max(1)) {
        if fs::remove_file(&old.path).is_ok() {
            gone += 1;
        }
    }
    gone
}

fn open(path: &Path, passphrase: &str) -> Result<tar::Archive<impl Read>, BackupError> {
    if passphrase.is_empty() {
        return Err(BackupError::NoPassphrase);
    }
    let file = fs::File::open(path)?;
    let plain = DecryptReader::new(io::BufReader::new(file), passphrase)?;
    Ok(tar::Archive::new(flate2::read::GzDecoder::new(plain)))
}

fn read_manifest<R: Read>(entry: &mut tar::Entry<'_, R>) -> Result<Manifest, BackupError> {
    if entry.path().ok().as_deref() != Some(Path::new("manifest.json")) {
        return Err(BackupError::Damaged("the manifest is missing".into()));
    }
    let mut text = String::new();
    entry
        .take(64 * 1024)
        .read_to_string(&mut text)
        .map_err(BackupError::from)?;
    let manifest: Manifest = serde_json::from_str(&text)
        .map_err(|_| BackupError::Damaged("the manifest is not valid".into()))?;
    if manifest.format > FORMAT {
        return Err(BackupError::Newer(manifest.format));
    }
    Ok(manifest)
}

/// Check the passphrase and read what the backup at `path` says of itself.
/// Only the first chunk is opened.
pub fn inspect(path: &Path, passphrase: &str) -> Result<Manifest, BackupError> {
    let mut archive = open(path, passphrase)?;
    let mut entries = archive.entries().map_err(BackupError::from)?;
    let mut first = entries
        .next()
        .ok_or_else(|| BackupError::Damaged("the backup is empty".into()))?
        .map_err(BackupError::from)?;
    read_manifest(&mut first)
}

/// Unpack the backup at `path` into the data folder's `restore-pending`,
/// for [`apply_pending`] to put in place at the next start. Nothing in use
/// changes now.
pub fn stage(path: &Path, passphrase: &str, data_dir: &Path) -> Result<Manifest, BackupError> {
    let pending = data_dir.join(PENDING);
    if pending.exists() {
        fs::remove_dir_all(&pending)?;
    }
    fs::create_dir_all(&pending)?;
    let result = (|| {
        let mut archive = open(path, passphrase)?;
        let mut entries = archive.entries().map_err(BackupError::from)?;
        let mut first = entries
            .next()
            .ok_or_else(|| BackupError::Damaged("the backup is empty".into()))?
            .map_err(BackupError::from)?;
        let manifest = read_manifest(&mut first)?;
        let mut has_db = false;
        for entry in entries {
            let mut entry = entry.map_err(BackupError::from)?;
            let name = entry.path().map_err(BackupError::from)?.into_owned();
            let inside = name.starts_with("db") || name.starts_with("data");
            let kind = entry.header().entry_type();
            if !inside || !(kind.is_file() || kind.is_dir()) {
                continue;
            }
            has_db |= name == Path::new("db/ingenious.db");
            if !entry.unpack_in(&pending).map_err(BackupError::from)? {
                return Err(BackupError::Damaged("an entry points outside".into()));
            }
        }
        if !has_db {
            return Err(BackupError::Damaged("the database is missing".into()));
        }
        fs::write(
            pending.join(READY),
            serde_json::to_vec(&manifest).unwrap_or_default(),
        )?;
        Ok(manifest)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&pending);
    }
    result
}

/// Whether a restore waits for the next start.
pub fn pending(data_dir: &Path) -> Option<Manifest> {
    let text = fs::read(data_dir.join(PENDING).join(READY)).ok()?;
    serde_json::from_slice(&text).ok()
}

/// Drop a staged restore.
pub fn cancel_pending(data_dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(data_dir.join(PENDING)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Move `from` to `to`, copying when they are on different disks.
fn move_path(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_all(from, to)?;
    if from.is_dir() {
        fs::remove_dir_all(from)
    } else {
        fs::remove_file(from)
    }
}

fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_all(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

/// Put a staged restore in place, before the database opens. The current
/// data moves to `restore-previous-<now>` in the data folder, and the
/// answer is that folder. `None` when no restore waits; a half-unpacked one
/// is dropped.
pub fn apply_pending(sources: &Sources, now: i64) -> Result<Option<PathBuf>, BackupError> {
    let data_dir = &sources.data_dir;
    let staged = data_dir.join(PENDING);
    if !staged.join(READY).is_file() {
        if staged.exists() {
            fs::remove_dir_all(&staged)?;
        }
        return Ok(None);
    }
    let previous = data_dir.join(format!("{PREVIOUS}{now}"));
    fs::create_dir_all(previous.join("db"))?;
    fs::create_dir_all(previous.join("data"))?;

    let mut beside: Vec<PathBuf> = sources.db_family();
    beside.extend(sources.beside_db());
    let beside_real: Vec<PathBuf> = beside.iter().map(|p| canon(p)).collect();

    // The data folder: everything but restore folders, worktrees and what
    // sits beside the database.
    if let Ok(read) = fs::read_dir(data_dir) {
        for entry in read.filter_map(Result::ok) {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == PENDING
                || name == OUTBOX
                || name.starts_with(PREVIOUS)
                || name == "worktrees"
            {
                continue;
            }
            if beside_real.contains(&canon(&path)) {
                continue;
            }
            move_path(&path, &previous.join("data").join(&name))?;
        }
    }
    if let Ok(read) = fs::read_dir(staged.join("data")) {
        for entry in read.filter_map(Result::ok) {
            let name = entry.file_name();
            if name == "worktrees" {
                continue;
            }
            move_path(&entry.path(), &data_dir.join(&name))?;
        }
    }

    // The database and what sits beside it.
    for old in &beside {
        if old.exists() {
            let name = old.file_name().unwrap_or_default();
            move_path(old, &previous.join("db").join(name))?;
        }
    }
    let [key, sessions] = sources.beside_db();
    move_path(&staged.join("db/ingenious.db"), &sources.db_path)?;
    if staged.join("db/secret.key").is_file() {
        move_path(&staged.join("db/secret.key"), &key)?;
    }
    if staged.join("db/sessions").is_dir() {
        move_path(&staged.join("db/sessions"), &sessions)?;
    }
    fs::remove_dir_all(&staged)?;
    Ok(Some(previous))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ingenious-backup-{name}-{}-{}",
            std::process::id(),
            OsRng.next_u32()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn seal(data: &[u8], pass: &str) -> Vec<u8> {
        set_iterations_for_tests(MIN_ITERATIONS);
        let mut w = EncryptWriter::new(Vec::new(), pass).unwrap();
        w.write_all(data).unwrap();
        w.finish().unwrap()
    }

    fn unseal(sealed: &[u8], pass: &str) -> Result<Vec<u8>, BackupError> {
        let mut r = DecryptReader::new(sealed, pass)?;
        let mut out = Vec::new();
        r.read_to_end(&mut out)?;
        Ok(out)
    }

    #[test]
    fn sealed_data_opens_only_with_its_passphrase() {
        for size in [0, 5, CHUNK, CHUNK + 1, 2 * CHUNK + 7] {
            let data: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
            let sealed = seal(&data, "correct horse");
            assert_eq!(
                unseal(&sealed, "correct horse").unwrap(),
                data,
                "size {size}"
            );
            assert_eq!(unseal(&sealed, "wrong"), Err(BackupError::WrongPassphrase));
        }
    }

    #[test]
    fn a_cut_or_changed_file_does_not_open() {
        let data = vec![7u8; 2 * CHUNK + 3];
        let sealed = seal(&data, "p");
        // Cut at a chunk boundary: the new last chunk was not sealed as last.
        let first = 17 + 4 + SALT + PREFIX + 4 + CHUNK + TAG;
        assert!(unseal(&sealed[..first], "p").is_err());
        assert!(unseal(&sealed[..sealed.len() - 3], "p").is_err());
        let mut changed = sealed.clone();
        let last = changed.len() - 1;
        changed[last] ^= 1;
        assert!(matches!(
            unseal(&changed, "p"),
            Err(BackupError::Damaged(_))
        ));
        assert_eq!(
            unseal(b"not a backup at all", "p"),
            Err(BackupError::NotABackup)
        );
    }

    async fn pool_at(path: &Path) -> SqlitePool {
        let pool = db::connect(path.to_str().unwrap()).await.unwrap();
        db::set_setting(&pool, "backup.test", "before")
            .await
            .unwrap();
        pool
    }

    #[tokio::test]
    async fn back_up_stage_and_restore_at_the_next_start() {
        set_iterations_for_tests(MIN_ITERATIONS);
        let root = temp("round");
        let data_dir = root.join("data");
        fs::create_dir_all(data_dir.join("plugins/one")).unwrap();
        fs::write(data_dir.join("AGENTS.md"), "rules").unwrap();
        fs::write(data_dir.join("plugins/one/p.json"), "{}").unwrap();
        fs::create_dir_all(data_dir.join("worktrees/x")).unwrap();
        fs::write(data_dir.join("worktrees/x/f"), "big").unwrap();
        let db_path = data_dir.join("ingenious.db");
        fs::write(data_dir.join("secret.key"), [1u8; 32]).unwrap();
        fs::create_dir_all(data_dir.join("sessions")).unwrap();
        fs::write(data_dir.join("sessions/s.jsonl"), "log").unwrap();
        let sources = Sources {
            db_path: db_path.clone(),
            data_dir: data_dir.clone(),
        };
        let pool = pool_at(&db_path).await;
        let folder = root.join("backups");

        let made = create(
            &pool,
            &sources,
            &folder,
            "pass phrase",
            1_700_000_000_000,
            None,
        )
        .await
        .unwrap();
        assert!(made.name.ends_with(".ingbak"));
        assert_eq!(list(&folder), vec![made.clone()]);
        let manifest = inspect(Path::new(&made.path), "pass phrase").unwrap();
        assert_eq!(manifest.format, FORMAT);
        assert_eq!(manifest.created_at, 1_700_000_000_000);
        assert_eq!(
            inspect(Path::new(&made.path), "nope"),
            Err(BackupError::WrongPassphrase)
        );

        // Things change after the backup.
        db::set_setting(&pool, "backup.test", "after")
            .await
            .unwrap();
        fs::write(data_dir.join("AGENTS.md"), "new rules").unwrap();
        fs::write(data_dir.join("extra.txt"), "added later").unwrap();
        pool.close().await;

        assert_eq!(
            stage(Path::new(&made.path), "wrong", &data_dir),
            Err(BackupError::WrongPassphrase)
        );
        assert!(pending(&data_dir).is_none());
        stage(Path::new(&made.path), "pass phrase", &data_dir).unwrap();
        assert_eq!(pending(&data_dir), Some(manifest));
        assert!(!data_dir.join(PENDING).join("data/worktrees").exists());

        let previous = apply_pending(&sources, 42).unwrap().unwrap();
        assert!(pending(&data_dir).is_none());
        assert_eq!(
            fs::read_to_string(data_dir.join("AGENTS.md")).unwrap(),
            "rules"
        );
        assert!(!data_dir.join("extra.txt").exists());
        assert_eq!(
            fs::read_to_string(previous.join("data/extra.txt")).unwrap(),
            "added later"
        );
        assert_eq!(
            fs::read(data_dir.join("secret.key")).unwrap(),
            vec![1u8; 32]
        );
        assert_eq!(
            fs::read_to_string(data_dir.join("sessions/s.jsonl")).unwrap(),
            "log"
        );
        assert_eq!(
            fs::read_to_string(data_dir.join("plugins/one/p.json")).unwrap(),
            "{}"
        );
        assert_eq!(
            fs::read_to_string(data_dir.join("worktrees/x/f")).unwrap(),
            "big"
        );
        assert!(previous.join("db/ingenious.db").is_file());

        let pool = db::connect(db_path.to_str().unwrap()).await.unwrap();
        assert_eq!(
            db::get_setting(&pool, "backup.test")
                .await
                .unwrap()
                .as_deref(),
            Some("before")
        );
        pool.close().await;
        assert_eq!(apply_pending(&sources, 43).unwrap(), None);
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pruning_keeps_the_newest() {
        let folder = temp("prune");
        for i in 1..=4 {
            fs::write(
                folder.join(format!("ingenious-backup-2026010{i}-000000.ingbak")),
                "x",
            )
            .unwrap();
        }
        fs::write(folder.join("mine.ingbak"), "keep? no: not ours").unwrap();
        fs::write(folder.join("notes.txt"), "x").unwrap();
        assert_eq!(prune(&folder, 2), 2);
        let left: Vec<String> = list(&folder).into_iter().map(|f| f.name).collect();
        assert_eq!(
            left,
            vec![
                "mine.ingbak",
                "ingenious-backup-20260104-000000.ingbak",
                "ingenious-backup-20260103-000000.ingbak",
            ]
        );
        assert!(folder.join("notes.txt").exists());
        let _ = fs::remove_dir_all(&folder);
    }
}
