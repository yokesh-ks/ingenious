//! Settings → Backup & Export (PRD 2.0 §15): encrypted backups to a folder
//! on this machine, on a schedule or by hand, and restoring one.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How often a backup is made by itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BackupSchedule {
    #[default]
    Off,
    Daily,
    Weekly,
}

impl BackupSchedule {
    /// How it is kept in the settings table.
    pub fn stored(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
        }
    }

    pub fn from_stored(text: &str) -> Self {
        match text {
            "daily" => Self::Daily,
            "weekly" => Self::Weekly,
            _ => Self::Off,
        }
    }

    /// Milliseconds between backups, `None` when off.
    pub fn every_ms(self) -> Option<i64> {
        match self {
            Self::Off => None,
            Self::Daily => Some(24 * 60 * 60 * 1000),
            Self::Weekly => Some(7 * 24 * 60 * 60 * 1000),
        }
    }
}

/// Where and how often backups are made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BackupSettings {
    /// The folder on the host, `None` until one is chosen.
    pub folder: Option<String>,
    pub schedule: BackupSchedule,
    /// How many scheduled and manual backups the folder keeps.
    pub keep: u32,
    /// Whether a passphrase is saved for scheduled backups. The passphrase
    /// itself never leaves the host.
    pub has_passphrase: bool,
    /// S3-compatible storage the backups also go to, when turned on.
    pub s3: S3Settings,
}

/// S3-compatible storage for backups (AWS S3, Cloudflare R2, MinIO and the
/// like). The keys are kept in the host's secret store and never sent back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct S3Settings {
    pub enabled: bool,
    /// `https://…`; `http` only to this machine.
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    /// Where in the bucket backups go, ending in `/` when set.
    pub prefix: String,
    /// `host/bucket/key` rather than `bucket.host/key`.
    pub path_style: bool,
    /// Whether an access key and secret key are saved.
    pub has_keys: bool,
}

/// Save the S3-compatible storage settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveS3Settings {
    pub enabled: bool,
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub prefix: String,
    pub path_style: bool,
    /// `None` keeps the saved key, an empty one removes it.
    pub access_key: Option<String>,
    /// `None` keeps the saved key, an empty one removes it.
    pub secret_key: Option<String>,
}

/// One backup file in the folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BackupEntry {
    pub name: String,
    pub path: String,
    pub size: u64,
    /// Unix milliseconds.
    pub modified: i64,
}

/// What a backup says of itself, once its passphrase opens it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BackupInfo {
    pub format: u32,
    /// Unix milliseconds.
    pub created_at: i64,
    pub app_version: String,
}

/// The Backup & Export page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BackupState {
    pub settings: BackupSettings,
    /// When the last backup finished, Unix milliseconds.
    pub last_at: Option<i64>,
    /// Why the last backup failed, when it did.
    pub last_error: Option<String>,
    /// Whether a backup is being written now.
    pub running: bool,
    /// The backups in the folder, newest first.
    pub files: Vec<BackupEntry>,
    /// The backups in S3-compatible storage, newest first. Each entry's
    /// `path` is its key in the bucket.
    pub remote: Vec<BackupEntry>,
    /// Why the storage could not be listed, when it could not.
    pub remote_error: Option<String>,
    /// A restore that waits for the next start.
    pub pending: Option<BackupInfo>,
}

/// Save the backup settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveBackupSettings {
    pub folder: Option<String>,
    pub schedule: BackupSchedule,
    pub keep: u32,
    /// `None` keeps the saved passphrase, an empty one removes it.
    pub passphrase: Option<String>,
}

/// Make a backup now. The saved passphrase is used when none is given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunBackup {
    pub passphrase: Option<String>,
}

/// Open a backup with its passphrase: to read it, or to restore it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OpenBackup {
    pub path: String,
    pub passphrase: String,
    /// Must be true to restore, so a restore is never a side effect.
    #[serde(default)]
    pub confirm: bool,
    /// `path` is a key in S3-compatible storage, not a file on the host.
    #[serde(default)]
    pub remote: bool,
}
