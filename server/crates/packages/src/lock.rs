//! The `ingenious.lock` file (PRD 2.0 §4.1).
//!
//! It records the exact version and integrity of every package an install
//! resolved, so the next install gets the same bytes. Packages are listed
//! by id, so the file diffs cleanly.

use semver::Version;
use serde::{Deserialize, Serialize};

/// The lockfile's name, beside the package's manifest.
pub const LOCK_FILE: &str = "ingenious.lock";

/// The format version this crate writes and reads.
pub const LOCK_FORMAT: u32 = 1;

/// One resolved package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockedPackage {
    pub id: String,
    pub version: Version,
    pub integrity: String,
}

/// Every resolved package, by id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lockfile {
    pub packages: Vec<LockedPackage>,
}

#[derive(Serialize, Deserialize)]
struct File {
    #[serde(rename = "lockfileVersion")]
    format: u32,
    packages: Vec<LockedPackage>,
}

/// Why a lockfile could not be read.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LockError {
    #[error("{LOCK_FILE} is not valid: {0}")]
    Invalid(String),
    #[error("{LOCK_FILE} has format {0}, but this version reads only {LOCK_FORMAT}")]
    Format(u32),
    #[error("{LOCK_FILE} lists `{0}` twice")]
    Duplicate(String),
}

impl Lockfile {
    /// The locked entry for `id`.
    pub fn get(&self, id: &str) -> Option<&LockedPackage> {
        self.packages.iter().find(|p| p.id == id)
    }

    /// Reads a lockfile's text.
    pub fn parse(text: &str) -> Result<Self, LockError> {
        let file: File =
            serde_json::from_str(text).map_err(|e| LockError::Invalid(e.to_string()))?;
        if file.format != LOCK_FORMAT {
            return Err(LockError::Format(file.format));
        }
        let mut packages = file.packages;
        packages.sort_by(|a, b| a.id.cmp(&b.id));
        if let Some(pair) = packages.windows(2).find(|w| w[0].id == w[1].id) {
            return Err(LockError::Duplicate(pair[0].id.clone()));
        }
        Ok(Lockfile { packages })
    }

    /// The lockfile's text, packages sorted by id, ending in a newline.
    pub fn to_text(&self) -> String {
        let mut packages = self.packages.clone();
        packages.sort_by(|a, b| a.id.cmp(&b.id));
        let file = File {
            format: LOCK_FORMAT,
            packages,
        };
        let mut text = serde_json::to_string_pretty(&file).expect("a lockfile always serializes");
        text.push('\n');
        text
    }
}
