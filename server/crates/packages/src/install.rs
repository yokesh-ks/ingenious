//! Installing, updating and removing packages (PRD 2.0 §4.1, §22).
//!
//! Installed packages live one per folder, named by id, in a packages
//! folder that also holds the `ingenious.lock` of what is installed. Every
//! archive is checked against the integrity its manifest publishes before
//! anything is unpacked, and every package an install needs is fetched,
//! checked and unpacked beside the others before any installed package is
//! replaced, so a refused archive leaves the folder as it was.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use base64::Engine;
use semver::{Version, VersionReq};
use sha2::{Digest, Sha256, Sha512};

use crate::lock::{LockError, LockedPackage, Lockfile, LOCK_FILE};
use crate::registry::{installed, safe_segment, Registry, RegistryError};
use crate::resolve::{resolve, ResolveError};
use crate::MANIFEST_FILE;

/// The archive each published version ships, beside its manifest.
pub const ARCHIVE_FILE: &str = "package.tar.gz";

/// The most an archive may unpack to, so a small download cannot fill the
/// disk.
pub const MAX_UNPACKED_BYTES: u64 = 256 * 1024 * 1024;

/// Folders being prepared start with this, so they are never listed as
/// installed.
const STAGING_PREFIX: &str = ".staging-";

/// What an install, update or remove changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Added {
        id: String,
        version: Version,
    },
    Updated {
        id: String,
        from: Version,
        to: Version,
    },
    Removed {
        id: String,
        version: Version,
    },
}

/// Why packages could not be installed, updated or removed.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error(transparent)]
    Resolve(#[from] ResolveError),
    #[error(transparent)]
    Lock(#[from] LockError),
    #[error("could not use {path}: {error}")]
    Io { path: PathBuf, error: String },
    #[error(
        "the archive of `{id}` {version} does not match its published integrity \
         (expected {expected}, got {found}); it was not installed"
    )]
    Integrity {
        id: String,
        version: Version,
        expected: String,
        found: String,
    },
    #[error("the archive of `{id}` {version} cannot be unpacked: {reason}")]
    Archive {
        id: String,
        version: Version,
        reason: String,
    },
    #[error("`{0}` is not installed")]
    NotInstalled(String),
    #[error("`{id}` is still needed by {}", .by.join(", "))]
    Needed { id: String, by: Vec<String> },
}

/// The installed packages in one folder.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// The store in `dir`, which need not exist yet.
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_owned(),
        }
    }

    /// The lockfile of what is installed.
    pub fn lock_path(&self) -> PathBuf {
        self.dir.join(LOCK_FILE)
    }

    /// What is installed, as locked; empty when nothing is.
    pub fn lockfile(&self) -> Result<Lockfile, InstallError> {
        match std::fs::read_to_string(self.lock_path()) {
            Ok(text) => Ok(Lockfile::parse(&text)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Lockfile::default()),
            Err(e) => Err(io(&self.lock_path(), e)),
        }
    }

    /// Installs the newest version of `id` that `req` allows, with what it
    /// needs. Installed packages keep their versions.
    pub fn install(
        &self,
        registry: &Registry,
        id: &str,
        req: &VersionReq,
    ) -> Result<Vec<Change>, InstallError> {
        let locked = self.lockfile()?;
        let mut wanted = pinned(&locked);
        wanted.insert(id.to_owned(), req.clone());
        self.apply(registry, &locked, &wanted)
    }

    /// Moves `id`, or every installed package when `None`, to the newest
    /// version compatible with the one installed (`^installed`).
    pub fn update(
        &self,
        registry: &Registry,
        id: Option<&str>,
    ) -> Result<Vec<Change>, InstallError> {
        let locked = self.lockfile()?;
        if let Some(id) = id {
            if locked.get(id).is_none() {
                return Err(InstallError::NotInstalled(id.to_owned()));
            }
        }
        let mut wanted = pinned(&locked);
        for package in &locked.packages {
            if id.is_none_or(|id| id == package.id) {
                wanted.insert(package.id.clone(), compatible(&package.version));
            }
        }
        self.apply(registry, &locked, &wanted)
    }

    /// Removes `id` and its lockfile entry. Refused while another installed
    /// package needs it.
    pub fn remove(&self, id: &str) -> Result<Vec<Change>, InstallError> {
        let mut locked = self.lockfile()?;
        let Some(entry) = locked.get(id).cloned() else {
            return Err(InstallError::NotInstalled(id.to_owned()));
        };
        let by: Vec<String> = installed(&self.dir)?
            .into_iter()
            .filter(|m| m.id != id && m.dependencies.contains_key(id))
            .map(|m| m.id)
            .collect();
        if !by.is_empty() {
            return Err(InstallError::Needed {
                id: id.to_owned(),
                by,
            });
        }
        let folder = self.folder(id)?;
        remove_dir(&folder)?;
        locked.packages.retain(|p| p.id != id);
        self.write_lock(&locked)?;
        Ok(vec![Change::Removed {
            id: id.to_owned(),
            version: entry.version,
        }])
    }

    /// Resolves `wanted`, prepares every package that changes, then swaps
    /// them in and writes the lockfile.
    fn apply(
        &self,
        registry: &Registry,
        locked: &Lockfile,
        wanted: &BTreeMap<String, VersionReq>,
    ) -> Result<Vec<Change>, InstallError> {
        let resolved = resolve(wanted, registry, Some(locked))?;
        mkdir(&self.dir)?;
        let mut staged = Vec::new();
        let result = self.stage_all(registry, locked, &resolved, &mut staged);
        if let Err(error) = result {
            for (_, staging) in &staged {
                let _ = std::fs::remove_dir_all(staging);
            }
            return Err(error);
        }
        let mut changes = Vec::new();
        for (package, staging) in staged {
            let folder = self.folder(&package.id)?;
            if folder.exists() {
                remove_dir(&folder)?;
            }
            std::fs::rename(&staging, &folder).map_err(|e| io(&folder, e))?;
            changes.push(match locked.get(&package.id) {
                Some(old) => Change::Updated {
                    id: package.id.clone(),
                    from: old.version.clone(),
                    to: package.version.clone(),
                },
                None => Change::Added {
                    id: package.id.clone(),
                    version: package.version.clone(),
                },
            });
        }
        self.write_lock(&resolved)?;
        Ok(changes)
    }

    /// Fetches, checks and unpacks every package of `resolved` that is new,
    /// changed or missing from disk, recording each staging folder.
    fn stage_all(
        &self,
        registry: &Registry,
        locked: &Lockfile,
        resolved: &Lockfile,
        staged: &mut Vec<(LockedPackage, PathBuf)>,
    ) -> Result<(), InstallError> {
        for package in &resolved.packages {
            let folder = self.folder(&package.id)?;
            let present = folder.join(MANIFEST_FILE).is_file();
            if present && locked.get(&package.id) == Some(package) {
                continue;
            }
            let staging = self.dir.join(format!("{STAGING_PREFIX}{}", package.id));
            if staging.exists() {
                remove_dir(&staging)?;
            }
            staged.push((package.clone(), staging.clone()));
            stage(registry, package, &staging)?;
        }
        Ok(())
    }

    fn folder(&self, id: &str) -> Result<PathBuf, InstallError> {
        if !safe_segment(id) || id.starts_with('.') {
            return Err(InstallError::Io {
                path: self.dir.join(id),
                error: "not a safe package id".into(),
            });
        }
        Ok(self.dir.join(id))
    }

    /// Writes the lockfile through a temporary file, so a crash leaves the
    /// old one whole.
    fn write_lock(&self, lock: &Lockfile) -> Result<(), InstallError> {
        let path = self.lock_path();
        let temp = self.dir.join(format!("{LOCK_FILE}.tmp"));
        std::fs::write(&temp, lock.to_text()).map_err(|e| io(&temp, e))?;
        std::fs::rename(&temp, &path).map_err(|e| io(&path, e))
    }
}

/// Every locked package held at its exact version.
fn pinned(locked: &Lockfile) -> BTreeMap<String, VersionReq> {
    locked
        .packages
        .iter()
        .map(|p| (p.id.clone(), exact(&p.version)))
        .collect()
}

fn exact(version: &Version) -> VersionReq {
    VersionReq::parse(&format!("={version}")).expect("a version is a valid exact range")
}

fn compatible(version: &Version) -> VersionReq {
    VersionReq::parse(&format!("^{version}")).expect("a version is a valid caret range")
}

/// Fetches one package's archive, checks it, unpacks it into `staging` and
/// checks that the manifest inside is the one the registry published.
fn stage(registry: &Registry, package: &LockedPackage, staging: &Path) -> Result<(), InstallError> {
    let id = &package.id;
    let version = &package.version;
    let dir = registry.version_dir(id, &version.to_string());
    let archive = dir.join(ARCHIVE_FILE);
    let bytes = std::fs::read(&archive).map_err(|e| io(&archive, e))?;
    let found = digest(&package.integrity, &bytes);
    if found.as_deref() != Some(package.integrity.as_str()) {
        return Err(InstallError::Integrity {
            id: id.clone(),
            version: version.clone(),
            expected: package.integrity.clone(),
            found: found.unwrap_or_else(|| "an unknown algorithm".into()),
        });
    }
    mkdir(staging)?;
    unpack(&bytes, staging).map_err(|reason| InstallError::Archive {
        id: id.clone(),
        version: version.clone(),
        reason,
    })?;
    // The registry's manifest is the one checked against the index, so it
    // is the one installed, whatever the archive carried.
    registry.manifest(id, &version.to_string())?;
    let source = dir.join(MANIFEST_FILE);
    let target = staging.join(MANIFEST_FILE);
    std::fs::copy(&source, &target).map_err(|e| io(&target, e))?;
    Ok(())
}

/// The digest of `bytes` in the algorithm `integrity` names, written the
/// same way; `None` for an algorithm this host does not know.
pub fn digest(integrity: &str, bytes: &[u8]) -> Option<String> {
    let engine = base64::engine::general_purpose::STANDARD;
    if integrity.starts_with("sha256-") {
        Some(format!("sha256-{}", engine.encode(Sha256::digest(bytes))))
    } else if integrity.starts_with("sha512-") {
        Some(format!("sha512-{}", engine.encode(Sha512::digest(bytes))))
    } else {
        None
    }
}

/// Unpacks a gzipped tar into `dir`. Only plain files and folders with
/// relative paths are allowed, and no more than [`MAX_UNPACKED_BYTES`].
fn unpack(bytes: &[u8], dir: &Path) -> Result<(), String> {
    let gz = flate2::read::GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(gz.take(MAX_UNPACKED_BYTES + 1024 * 1024));
    let mut total: u64 = 0;
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        if !path.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(format!("`{}` is not a plain relative path", path.display()));
        }
        let kind = entry.header().entry_type();
        if !(kind.is_file() || kind.is_dir()) {
            return Err(format!(
                "`{}` is a link or special file, which packages may not hold",
                path.display()
            ));
        }
        total += entry.header().size().map_err(|e| e.to_string())?;
        if total > MAX_UNPACKED_BYTES {
            return Err(format!(
                "it unpacks to more than {} MiB",
                MAX_UNPACKED_BYTES / (1024 * 1024)
            ));
        }
        let unpacked = entry.unpack_in(dir).map_err(|e| e.to_string())?;
        if !unpacked {
            return Err(format!("`{}` leaves the package folder", path.display()));
        }
    }
    Ok(())
}

fn mkdir(dir: &Path) -> Result<(), InstallError> {
    std::fs::create_dir_all(dir).map_err(|e| io(dir, e))
}

fn remove_dir(dir: &Path) -> Result<(), InstallError> {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io(dir, e)),
    }
}

fn io(path: &Path, error: std::io::Error) -> InstallError {
    InstallError::Io {
        path: path.to_owned(),
        error: error.to_string(),
    }
}
