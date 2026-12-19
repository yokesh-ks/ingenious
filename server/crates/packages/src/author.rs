//! Writing and publishing packages (PRD 2.0 §4.1).
//!
//! [`init`] scaffolds a package folder for one package type, [`lint`]
//! reports what would stop it being published, and [`publish`] packs it
//! into a registry folder: the archive, the manifest with the archive's
//! integrity filled in, an optional signature, and its `index.json` entry.
//! A published version is never overwritten.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use semver::Version;
use serde_json::{json, Value};

use crate::install::{digest, ARCHIVE_FILE, META_DIR};
use crate::registry::{IndexEntry, IndexFile, INDEX_FILE, INDEX_FORMAT, PACKAGES_DIR};
use crate::sign::{sign, SignError, SIGNATURE_FILE};
use crate::{parse_manifest, Manifest, CAPABILITIES, MANIFEST_FILE};

/// The integrity a new package starts with, the digest of nothing;
/// [`publish`] replaces it with the archive's.
pub const PLACEHOLDER_INTEGRITY: &str = "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";

/// Folders that are never packed.
const SKIPPED: &[&str] = &[".git", META_DIR];

/// Why a package could not be scaffolded or published.
#[derive(Debug, thiserror::Error)]
pub enum AuthorError {
    #[error("`{0}` is not a package type; use one of: {types}", types = CAPABILITIES.join(", "))]
    Kind(String),
    #[error("{0} already exists and is not empty")]
    Exists(PathBuf),
    #[error("the package has problems:\n{}", .0.join("\n"))]
    Lint(Vec<String>),
    #[error("{id} {version} is already published in this registry; publish a new version")]
    Published { id: String, version: Version },
    #[error("{path} is not a valid registry index: {error}")]
    Index { path: PathBuf, error: String },
    #[error(transparent)]
    Sign(#[from] SignError),
    #[error("could not use {path}: {error}")]
    Io { path: PathBuf, error: String },
}

/// Writes a new package called `name`, of type `kind`, by `author`, into
/// `dir`, which must be missing or empty. `id` defaults to `local.<name>`.
pub fn init(
    dir: &Path,
    name: &str,
    kind: &str,
    id: Option<&str>,
    author: &str,
) -> Result<(), AuthorError> {
    if !CAPABILITIES.contains(&kind) {
        return Err(AuthorError::Kind(kind.to_owned()));
    }
    let slug = name.rsplit('/').next().unwrap_or(name);
    let id = id
        .map(str::to_owned)
        .unwrap_or_else(|| format!("local.{slug}"));
    if std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(AuthorError::Exists(dir.to_owned()));
    }
    let (entry, files) = template(kind, name, slug);
    let manifest = json!({
        "name": name,
        "id": id,
        "version": "0.1.0",
        "description": format!("A {kind} package"),
        "author": author,
        "license": "Apache-2.0",
        "capabilities": [kind],
        "permissions": [],
        "dependencies": {},
        "entrypoints": { "main": entry },
        "compatibility": { "ingenious": ">=2.0.0, <3.0.0" },
        "integrity": PLACEHOLDER_INTEGRITY,
    });
    let mut text = serde_json::to_string_pretty(&manifest).expect("a manifest serializes");
    text.push('\n');
    // Check before writing, so a bad name, id or author leaves nothing
    // behind.
    if let Err(error) = parse_manifest(&text) {
        return Err(AuthorError::Lint(problems(&error)));
    }
    write(&dir.join(MANIFEST_FILE), &text)?;
    for (path, body) in files {
        write(&dir.join(path), &body)?;
    }
    Ok(())
}

/// A playbook name from a package's name: lowercase letters, digits and
/// single hyphens, as the playbook format asks (#610, #612).
fn playbook_name(slug: &str) -> String {
    let mut name = String::new();
    for c in slug.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            name.push(c);
        } else if !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
    }
    let name = name.trim_end_matches('-');
    if name.is_empty() {
        "playbook".into()
    } else {
        name.chars()
            .take(64)
            .collect::<String>()
            .trim_end_matches('-')
            .into()
    }
}

/// The entry file and the files a new package of `kind` starts with.
fn template(kind: &str, name: &str, slug: &str) -> (&'static str, Vec<(&'static str, String)>) {
    let readme = format!(
        "# {name}\n\nA {kind} package for Ingenious. Fill in `author` and \
         `description` in `{MANIFEST_FILE}`, then run `ingenious lint` and \
         `ingenious publish --registry <folder>`.\n"
    );
    match kind {
        "skill" => (
            "SKILL.md",
            vec![
                (
                    "SKILL.md",
                    format!(
                        "---\nname: {slug}\ndescription: When to use this skill, in one sentence.\n---\n\n# {slug}\n\nThe steps to follow.\n"
                    ),
                ),
                ("README.md", readme),
            ],
        ),
        "playbook" => (
            "PLAYBOOK.md",
            vec![
                (
                    "PLAYBOOK.md",
                    format!(
                        "---\nname: {}\ndescription: What this playbook does, in one sentence.\nversion: 1\n---\n\n# {slug}\n\nWhen to run it, and what it needs.\n\n## First step\nWhat the agent should do first.\n\n## A step that needs approval [risky]\nA step that pushes, publishes or sends waits for the user's approval.\n",
                        playbook_name(slug)
                    ),
                ),
                ("README.md", readme),
            ],
        ),
        "template" => (
            "template/README.md",
            vec![
                (
                    "template/README.md",
                    format!("# {slug}\n\nThe files of this folder are copied into a new project.\n"),
                ),
                ("README.md", readme),
            ],
        ),
        _ => (
            "src/lib.rs",
            vec![
                (
                    "Cargo.toml",
                    format!(
                        "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n",
                        slug.replace('.', "-")
                    ),
                ),
                (
                    "src/lib.rs",
                    format!("//! {name}: a {kind} package for Ingenious.\n"),
                ),
                ("README.md", readme),
            ],
        ),
    }
}

/// Every problem that would stop the package in `dir` being published:
/// manifest fields, missing entry files, links, and files in folders that
/// are reserved. Empty when it can be published.
pub fn lint(dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let text = match std::fs::read_to_string(dir.join(MANIFEST_FILE)) {
        Ok(text) => text,
        Err(_) => return vec![format!("{MANIFEST_FILE} is missing")],
    };
    if let Err(error) = parse_manifest(&text) {
        problems.extend(self::problems(&error));
    }
    let files = match files(dir) {
        Ok(files) => files,
        Err(problem) => {
            problems.push(problem);
            return problems;
        }
    };
    // Read the entry paths from the JSON itself, so they are checked even
    // when another field is wrong.
    let raw = serde_json::from_str::<Value>(&text).ok();
    let field = |name: &str| {
        raw.as_ref()
            .and_then(|v| v.get(name).and_then(Value::as_object).cloned())
            .unwrap_or_default()
    };
    for (name, path) in field("entrypoints") {
        if let Some(path) = path.as_str() {
            if !files.contains(&PathBuf::from(path)) {
                problems.push(format!("entrypoints.{name}: `{path}` does not exist"));
            }
        }
    }
    for (name, list) in field("patterns") {
        for path in list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !files.contains(&PathBuf::from(path)) {
                problems.push(format!("patterns.{name}: `{path}` does not exist"));
            }
        }
    }
    problems
}

/// A manifest error as one line per problem.
fn problems(error: &crate::ManifestError) -> Vec<String> {
    if error.fields().is_empty() {
        return vec![error.to_string()];
    }
    error
        .fields()
        .iter()
        .map(|f| format!("{MANIFEST_FILE}: {f}"))
        .collect()
}

/// Every file to pack, relative to `dir`, sorted; or the first problem.
fn files(dir: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let mut found = BTreeSet::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(relative) = stack.pop() {
        let entries = std::fs::read_dir(dir.join(&relative))
            .map_err(|e| format!("cannot read {}: {e}", dir.join(&relative).display()))?;
        for entry in entries.flatten() {
            let path = relative.join(entry.file_name());
            let kind = entry
                .file_type()
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            if kind.is_symlink() {
                return Err(format!(
                    "`{}` is a link; packages may hold only files",
                    path.display()
                ));
            }
            if kind.is_dir() {
                if relative.as_os_str().is_empty()
                    && SKIPPED.iter().any(|s| entry.file_name() == *s)
                {
                    continue;
                }
                stack.push(path);
            } else if path != Path::new(MANIFEST_FILE) {
                found.insert(path);
            }
        }
    }
    Ok(found)
}

/// What [`publish`] wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub id: String,
    pub version: Version,
    pub integrity: String,
    pub signed: bool,
    pub files: usize,
}

/// Packs the package in `dir` into the registry folder `registry`, signed
/// with `key` (an Ed25519 PKCS#8 key) when given. Refuses a package with
/// problems and a version the registry already has.
pub fn publish(dir: &Path, registry: &Path, key: Option<&[u8]>) -> Result<Published, AuthorError> {
    let problems = lint(dir);
    if !problems.is_empty() {
        return Err(AuthorError::Lint(problems));
    }
    let manifest_path = dir.join(MANIFEST_FILE);
    let text = read(&manifest_path)?;
    let manifest: Manifest = parse_manifest(&text).expect("lint checked the manifest");
    let target = registry
        .join(PACKAGES_DIR)
        .join(&manifest.id)
        .join(manifest.version.to_string());
    if target.exists() {
        return Err(AuthorError::Published {
            id: manifest.id,
            version: manifest.version,
        });
    }
    let files = files(dir).map_err(|e| AuthorError::Lint(vec![e]))?;
    let archive = pack(dir, &files)?;
    let integrity = digest("sha256-", &archive).expect("sha256 is known");

    let mut value: Value = serde_json::from_str(&text).expect("lint parsed the manifest");
    value["integrity"] = Value::String(integrity.clone());
    let mut published = serde_json::to_string_pretty(&value).expect("a manifest serializes");
    published.push('\n');
    let signature = key.map(|key| sign(key, published.as_bytes())).transpose()?;

    // Read the index first, so a broken one stops the publish before any
    // file is written.
    let index_path = registry.join(INDEX_FILE);
    let mut index = read_index(&index_path)?;

    std::fs::create_dir_all(&target).map_err(|e| io(&target, e))?;
    let result = (|| {
        std::fs::write(target.join(ARCHIVE_FILE), &archive)
            .map_err(|e| io(&target.join(ARCHIVE_FILE), e))?;
        write(&target.join(MANIFEST_FILE), &published)?;
        if let Some(signature) = &signature {
            let mut text = serde_json::to_string_pretty(signature).expect("a signature serializes");
            text.push('\n');
            write(&target.join(SIGNATURE_FILE), &text)?;
        }
        add_to_index(&mut index, &manifest);
        let mut text = serde_json::to_string_pretty(&index).expect("an index serializes");
        text.push('\n');
        let temp = registry.join(format!("{INDEX_FILE}.tmp"));
        write(&temp, &text)?;
        std::fs::rename(&temp, &index_path).map_err(|e| io(&index_path, e))
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_dir_all(&target);
        return Err(error);
    }
    Ok(Published {
        id: manifest.id,
        version: manifest.version,
        integrity,
        signed: signature.is_some(),
        files: files.len(),
    })
}

/// A gzipped tar of `files`, the same bytes every time for the same files:
/// sorted, with no owners or times.
fn pack(dir: &Path, files: &BTreeSet<PathBuf>) -> Result<Vec<u8>, AuthorError> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut builder = tar::Builder::new(gz);
    builder.mode(tar::HeaderMode::Deterministic);
    for path in files {
        let full = dir.join(path);
        let bytes = std::fs::read(&full).map_err(|e| io(&full, e))?;
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_cksum();
        let name: PathBuf = path
            .components()
            .filter_map(|c| match c {
                Component::Normal(part) => Some(part),
                _ => None,
            })
            .collect();
        builder
            .append_data(&mut header, &name, bytes.as_slice())
            .map_err(|e| io(&full, e))?;
    }
    let gz = builder.into_inner().map_err(|e| io(dir, e))?;
    gz.finish().map_err(|e| io(dir, e))
}

fn read_index(path: &Path) -> Result<IndexFile, AuthorError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(IndexFile {
                format: INDEX_FORMAT,
                packages: Vec::new(),
            })
        }
        Err(e) => return Err(io(path, e)),
    };
    let index: IndexFile = serde_json::from_str(&text).map_err(|e| AuthorError::Index {
        path: path.to_owned(),
        error: e.to_string(),
    })?;
    if index.format != INDEX_FORMAT {
        return Err(AuthorError::Index {
            path: path.to_owned(),
            error: format!("format {} is not {INDEX_FORMAT}", index.format),
        });
    }
    Ok(index)
}

/// Adds `manifest`'s version to its index entry, taking the name and
/// description of the newest version.
fn add_to_index(index: &mut IndexFile, manifest: &Manifest) {
    let version = manifest.version.to_string();
    match index.packages.iter_mut().find(|e| e.id == manifest.id) {
        Some(entry) => {
            entry.versions.push(version);
            entry
                .versions
                .sort_by_key(|v| Version::parse(v).unwrap_or(Version::new(0, 0, 0)));
            if entry.versions.last() == Some(&manifest.version.to_string()) {
                entry.name = manifest.name.clone();
                entry.description = manifest.description.clone();
            }
        }
        None => index.packages.push(IndexEntry {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            description: manifest.description.clone(),
            versions: vec![version],
        }),
    }
    index.packages.sort_by(|a, b| a.id.cmp(&b.id));
}

fn write(path: &Path, text: &str) -> Result<(), AuthorError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
    }
    std::fs::write(path, text).map_err(|e| io(path, e))
}

fn read(path: &Path) -> Result<String, AuthorError> {
    std::fs::read_to_string(path).map_err(|e| io(path, e))
}

fn io(path: &Path, error: std::io::Error) -> AuthorError {
    AuthorError::Io {
        path: path.to_owned(),
        error: error.to_string(),
    }
}
