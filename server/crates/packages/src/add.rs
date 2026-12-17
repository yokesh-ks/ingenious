//! Copying a package's source pattern into a project, so the developer owns
//! the files (PRD 2.0 §19.1, §19.2): `ingenious add ai-elements/dot-matrix`.
//!
//! A package names its patterns in its manifest, each with the files it
//! copies. Every file is checked before any is written, so a refused copy
//! leaves the project as it was. A file already in the project is replaced
//! only when asked to. Copied files keep their licence header; a source
//! file without one gets a short header naming the package's licence and
//! where it came from.

use std::path::{Component, Path, PathBuf};

use semver::Version;

use crate::{installed, Manifest, RegistryError};

/// What [`add`] copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    pub id: String,
    pub name: String,
    pub version: Version,
    pub pattern: String,
    /// Each copied file, relative to the project folder.
    pub files: Vec<PathBuf>,
    /// The files among them that replaced one already there.
    pub replaced: Vec<PathBuf>,
}

/// Why a pattern could not be copied.
#[derive(Debug, thiserror::Error)]
pub enum AddError {
    #[error("`{0}` is not `<package>/<pattern>`, such as `ai-elements/dot-matrix`")]
    Spec(String),
    #[error("no installed package is called `{0}`; install it with `ingenious install {0}`")]
    NotInstalled(String),
    #[error("`{wanted}` could mean {}; name it by id", ids.join(" or "))]
    Ambiguous { wanted: String, ids: Vec<String> },
    #[error("{package} has no pattern `{pattern}`{}", known_list(known))]
    NoPattern {
        package: String,
        pattern: String,
        known: Vec<String>,
    },
    #[error("{package} lists `{file}` in pattern `{pattern}`, but the file is not in the package")]
    Missing {
        package: String,
        pattern: String,
        file: String,
    },
    #[error(
        "{} already exist{} in the project; add --force to replace {}",
        paths(.0),
        if .0.len() == 1 { "s" } else { "" },
        if .0.len() == 1 { "it" } else { "them" }
    )]
    Exists(Vec<PathBuf>),
    #[error("{path}: {error}")]
    Io { path: PathBuf, error: String },
    #[error(transparent)]
    Registry(#[from] RegistryError),
}

fn known_list(known: &[String]) -> String {
    if known.is_empty() {
        "; it offers none".to_owned()
    } else {
        format!("; it offers {}", known.join(", "))
    }
}

fn paths(list: &[PathBuf]) -> String {
    list.iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn io(path: &Path, error: std::io::Error) -> AddError {
    AddError::Io {
        path: path.to_owned(),
        error: error.to_string(),
    }
}

/// Copies pattern `spec` (`<package>/<pattern>`) of an installed package in
/// `installed_dir` into `project`. The package is named by its id, its
/// name, or the last part of either. Refuses to replace a file unless
/// `force` is set.
pub fn add(
    installed_dir: &Path,
    project: &Path,
    spec: &str,
    force: bool,
) -> Result<Added, AddError> {
    let (wanted, pattern) = spec
        .rsplit_once('/')
        .filter(|(p, n)| !p.is_empty() && !n.is_empty())
        .ok_or_else(|| AddError::Spec(spec.to_owned()))?;
    let manifest = find(installed_dir, wanted)?;
    let Some(files) = manifest.patterns.get(pattern) else {
        return Err(AddError::NoPattern {
            package: manifest.name.clone(),
            pattern: pattern.to_owned(),
            known: manifest.patterns.keys().cloned().collect(),
        });
    };
    let source = installed_dir.join(&manifest.id);

    // Read and check everything before writing anything.
    let mut copies = Vec::new();
    let mut taken = Vec::new();
    for file in files {
        let relative = inside(file).ok_or_else(|| AddError::Missing {
            package: manifest.name.clone(),
            pattern: pattern.to_owned(),
            file: file.clone(),
        })?;
        let from = source.join(&relative);
        let missing = || AddError::Missing {
            package: manifest.name.clone(),
            pattern: pattern.to_owned(),
            file: file.clone(),
        };
        let meta = std::fs::symlink_metadata(&from).map_err(|_| missing())?;
        if !meta.is_file() {
            return Err(missing());
        }
        let bytes = std::fs::read(&from).map_err(|e| io(&from, e))?;
        let bytes = with_licence(&relative, bytes, &manifest, pattern);
        let to = project.join(&relative);
        match std::fs::symlink_metadata(&to) {
            Ok(meta) if !meta.is_file() => {
                return Err(AddError::Io {
                    path: to,
                    error: "is not a plain file, so it is left alone".into(),
                })
            }
            // A file another pattern already copied, unchanged, is shared,
            // not in the way.
            Ok(_) if std::fs::read(&to).is_ok_and(|there| there == bytes) => {}
            Ok(_) => taken.push(relative.clone()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(io(&to, e)),
        }
        copies.push((relative, bytes));
    }
    if !taken.is_empty() && !force {
        return Err(AddError::Exists(taken));
    }

    for (relative, bytes) in &copies {
        let to = project.join(relative);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
        }
        std::fs::write(&to, bytes).map_err(|e| io(&to, e))?;
    }
    Ok(Added {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        pattern: pattern.to_owned(),
        files: copies.into_iter().map(|(p, _)| p).collect(),
        replaced: taken,
    })
}

/// The installed package `wanted` names.
fn find(installed_dir: &Path, wanted: &str) -> Result<Manifest, AddError> {
    let matches: Vec<Manifest> = installed(installed_dir)?
        .into_iter()
        .filter(|m| names(m, wanted))
        .collect();
    // An exact id or name wins over a short one.
    if let Some(exact) = matches.iter().find(|m| m.id == wanted || m.name == wanted) {
        return Ok(exact.clone());
    }
    match matches.len() {
        0 => Err(AddError::NotInstalled(wanted.to_owned())),
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => Err(AddError::Ambiguous {
            wanted: wanted.to_owned(),
            ids: matches.into_iter().map(|m| m.id).collect(),
        }),
    }
}

fn names(manifest: &Manifest, wanted: &str) -> bool {
    manifest.id == wanted
        || manifest.name == wanted
        || manifest.name.rsplit('/').next() == Some(wanted)
        || manifest.id.rsplit('.').next() == Some(wanted)
}

/// `file` as a path made only of plain parts, so it stays inside both the
/// package and the project.
fn inside(file: &str) -> Option<PathBuf> {
    let path = Path::new(file);
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(p) => clean.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!clean.as_os_str().is_empty()).then_some(clean)
}

/// How a file's comments start and end, by its extension; `None` for a
/// file that takes no header.
fn comment(path: &Path) -> Option<(&'static str, &'static str)> {
    let ext = path.extension()?.to_str()?;
    Some(match ext {
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "kt" | "kts" | "swift" | "go" | "java"
        | "c" | "h" | "cc" | "cpp" | "scss" => ("// ", ""),
        "css" => ("/* ", " */"),
        "py" | "sh" | "toml" | "yaml" | "yml" => ("# ", ""),
        _ => return None,
    })
}

/// Whether the first lines already carry a licence header.
fn has_licence(text: &str) -> bool {
    text.lines()
        .take(10)
        .any(|line| line.contains("SPDX-License-Identifier") || line.contains("Copyright"))
}

/// The file as copied: unchanged when it has a licence header or takes
/// none, and otherwise with one added that names the package's licence.
fn with_licence(path: &Path, bytes: Vec<u8>, manifest: &Manifest, pattern: &str) -> Vec<u8> {
    let Some((open, close)) = comment(path) else {
        return bytes;
    };
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        // Not text after all: copy it as it is.
        Err(e) => return e.into_bytes(),
    };
    if has_licence(&text) {
        return text.into_bytes();
    }
    let header = format!(
        "{open}SPDX-License-Identifier: {}{close}\n{open}Copied from {} {} (pattern `{pattern}`) by `ingenious add`.{close}\n",
        manifest.license, manifest.name, manifest.version
    );
    // A script's first line must stay first.
    let out = match text.strip_prefix("#!") {
        Some(_) => {
            let (first, rest) = text.split_once('\n').unwrap_or((&text, ""));
            format!("{first}\n{header}{rest}")
        }
        None => format!("{header}{text}"),
    };
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_paths_stay_inside() {
        assert_eq!(inside("src/a.rs"), Some(PathBuf::from("src/a.rs")));
        assert_eq!(inside("./src/a.rs"), Some(PathBuf::from("src/a.rs")));
        assert_eq!(inside("../a.rs"), None);
        assert_eq!(inside("/etc/passwd"), None);
        assert_eq!(inside("."), None);
    }

    #[test]
    fn a_licence_header_is_recognised() {
        assert!(has_licence("// SPDX-License-Identifier: MIT\nfn a() {}"));
        assert!(has_licence("/*\n * Copyright 2026 Ingenious\n */"));
        assert!(!has_licence("fn a() {}"));
    }
}
