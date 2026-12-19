//! Package registries and installed packages (PRD 2.0 §4.1).
//!
//! A registry is a folder, or a git repository checked out into one, that
//! holds `index.json` and one folder per published version:
//!
//! ```text
//! index.json
//! packages/<id>/<version>/ingenious.package.json
//! ```
//!
//! `index.json` lists each package once, with the versions published, so a
//! search reads one file; [`Registry::info`] reads the versions' own
//! manifests. Installed packages live one per folder, each with its
//! manifest. The format is documented in `docs/packages/registry.md`.

use std::path::{Path, PathBuf};

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::resolve::{Index, Release};
use crate::{parse_manifest, Manifest, ManifestError, MANIFEST_FILE};

/// The file that lists a registry's packages.
pub const INDEX_FILE: &str = "index.json";
/// The folder that holds each published version.
pub const PACKAGES_DIR: &str = "packages";
/// The index format this host reads.
pub const INDEX_FORMAT: u32 = 1;

/// `index.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexFile {
    pub format: u32,
    pub packages: Vec<IndexEntry>,
}

/// One package in `index.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Every published version, as SemVer text.
    pub versions: Vec<String>,
}

/// A search result: a package and its newest version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub latest: Version,
}

/// Everything a registry knows about one package: its versions' manifests,
/// newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub versions: Vec<Manifest>,
}

/// Why a registry or an installed package could not be read.
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("cannot read {path}: {error}")]
    Read { path: PathBuf, error: String },
    #[error("{path} is not a valid registry index: {error}")]
    Index { path: PathBuf, error: String },
    #[error("{path} uses index format {found}; this host reads format {INDEX_FORMAT}")]
    Format { path: PathBuf, found: u32 },
    #[error("no package `{0}` is in the registry")]
    Unknown(String),
    #[error("{path}: {error}")]
    Manifest { path: PathBuf, error: ManifestError },
    #[error("{path} says it is `{found}`, but it is listed as `{expected}`")]
    Mismatch {
        path: PathBuf,
        expected: String,
        found: String,
    },
}

/// A registry opened from its folder.
#[derive(Debug, Clone)]
pub struct Registry {
    root: PathBuf,
    entries: Vec<IndexEntry>,
}

impl Registry {
    /// Opens the registry in `root`, reading its index.
    pub fn open(root: &Path) -> Result<Self, RegistryError> {
        let path = root.join(INDEX_FILE);
        let text = read(&path)?;
        let index: IndexFile = serde_json::from_str(&text).map_err(|e| RegistryError::Index {
            path: path.clone(),
            error: e.to_string(),
        })?;
        if index.format != INDEX_FORMAT {
            return Err(RegistryError::Format {
                path,
                found: index.format,
            });
        }
        for entry in &index.packages {
            if !safe_segment(&entry.id) || entry.versions.iter().any(|v| Version::parse(v).is_err())
            {
                return Err(RegistryError::Index {
                    path,
                    error: format!(
                        "`{}` has an unsafe id or a version that is not SemVer",
                        entry.id
                    ),
                });
            }
        }
        Ok(Self {
            root: root.to_owned(),
            entries: index.packages,
        })
    }

    /// The packages whose id, name or description holds `text`, ignoring
    /// case, by id. An empty `text` lists every package.
    pub fn search(&self, text: &str) -> Vec<Summary> {
        let needle = text.trim().to_lowercase();
        let mut found: Vec<Summary> = self
            .entries
            .iter()
            .filter(|e| {
                needle.is_empty()
                    || [&e.id, &e.name, &e.description]
                        .iter()
                        .any(|field| field.to_lowercase().contains(&needle))
            })
            .filter_map(|e| {
                Some(Summary {
                    id: e.id.clone(),
                    name: e.name.clone(),
                    description: e.description.clone(),
                    latest: e
                        .versions
                        .iter()
                        .filter_map(|v| Version::parse(v).ok())
                        .max()?,
                })
            })
            .collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }

    /// The package `id_or_name`, found by id or by published name, with
    /// every version's manifest, newest first.
    pub fn info(&self, id_or_name: &str) -> Result<PackageInfo, RegistryError> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.id == id_or_name || e.name == id_or_name)
            .ok_or_else(|| RegistryError::Unknown(id_or_name.to_owned()))?;
        let mut versions = entry
            .versions
            .iter()
            .map(|v| self.manifest(&entry.id, v))
            .collect::<Result<Vec<_>, _>>()?;
        versions.sort_by(|a, b| b.version.cmp(&a.version));
        Ok(PackageInfo {
            id: entry.id.clone(),
            name: entry.name.clone(),
            description: entry.description.clone(),
            versions,
        })
    }

    /// The folder that holds version `version` of `id`.
    pub fn version_dir(&self, id: &str, version: &str) -> PathBuf {
        self.root.join(PACKAGES_DIR).join(id).join(version)
    }

    /// The manifest of version `version` of `id`, checked to be that
    /// package and version.
    pub fn manifest(&self, id: &str, version: &str) -> Result<Manifest, RegistryError> {
        let path = self.version_dir(id, version).join(MANIFEST_FILE);
        let manifest = parse_manifest(&read(&path)?).map_err(|error| RegistryError::Manifest {
            path: path.clone(),
            error,
        })?;
        let found = format!("{} {}", manifest.id, manifest.version);
        let expected = format!("{id} {version}");
        if found != expected {
            return Err(RegistryError::Mismatch {
                path,
                expected,
                found,
            });
        }
        Ok(manifest)
    }
}

impl Index for Registry {
    /// Every version of `id` whose manifest can be read.
    fn releases(&self, id: &str) -> Vec<Release> {
        let Some(entry) = self.entries.iter().find(|e| e.id == id) else {
            return Vec::new();
        };
        entry
            .versions
            .iter()
            .filter_map(|v| self.manifest(id, v).ok())
            .map(|m| Release {
                version: m.version,
                integrity: m.integrity,
                dependencies: m.dependencies,
            })
            .collect()
    }
}

/// The packages installed in `dir`, one folder each with its manifest, by
/// id. A missing `dir` means none are installed.
pub fn installed(dir: &Path) -> Result<Vec<Manifest>, RegistryError> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(RegistryError::Read {
                path: dir.to_owned(),
                error: e.to_string(),
            })
        }
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        // Folders being prepared or kept aside start with a dot.
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path().join(MANIFEST_FILE);
        if !path.is_file() {
            continue;
        }
        let manifest = parse_manifest(&read(&path)?)
            .map_err(|error| RegistryError::Manifest { path, error })?;
        found.push(manifest);
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(found)
}

fn read(path: &Path) -> Result<String, RegistryError> {
    std::fs::read_to_string(path).map_err(|e| RegistryError::Read {
        path: path.to_owned(),
        error: e.to_string(),
    })
}

/// Whether `id` can name a folder: no separators, no `..`.
pub(crate) fn safe_segment(id: &str) -> bool {
    !id.is_empty() && !id.contains(['/', '\\']) && id != "." && id != ".." && !id.contains("..")
}
