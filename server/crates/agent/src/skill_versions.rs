//! Skill versions (PRD §6.1 Skills): every saved change to a skill is kept
//! as a version the user can compare and restore. A skill's versions live
//! beside its skills folder's skills, in `.ingenious-versions/<name>/`, so
//! other agents that read the skills folder do not take them for skills.
//! Each version is a folder named by its id, holding the skill's files as
//! saved, with `<id>.json` beside it recording when and by which session.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::skills::FILE_NAME;

/// The folder, inside a skills folder, that holds its skills' versions.
pub const FOLDER: &str = ".ingenious-versions";

/// One saved version of a skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    /// Names the version; later versions sort after earlier ones.
    pub id: String,
    /// Milliseconds since the Unix epoch.
    pub saved_at: i64,
    /// The session whose agent saved it; `None` for the skill as it was
    /// before its first recorded change.
    pub session_id: Option<String>,
    /// The version this one restored, when the user restored one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restored_from: Option<String>,
}

/// Where the versions of the skill in `skill_dir` are kept.
pub fn versions_dir(skill_dir: &Path) -> Option<PathBuf> {
    let name = skill_dir.file_name()?;
    Some(skill_dir.parent()?.join(FOLDER).join(name))
}

/// The skill's versions, oldest first.
pub fn list(skill_dir: &Path) -> Vec<Version> {
    let Some(dir) = versions_dir(skill_dir) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut versions: Vec<Version> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            let text = fs::read_to_string(e.path()).ok()?;
            let version: Version = serde_json::from_str(&text).ok()?;
            dir.join(&version.id).is_dir().then_some(version)
        })
        .collect();
    versions.sort_by(|a, b| (a.saved_at, &a.id).cmp(&(b.saved_at, &b.id)));
    versions
}

/// The text files of version `id`, by path inside the skill's folder,
/// `SKILL.md` first; a file that is not UTF-8 text is shown lossily.
pub fn files(skill_dir: &Path, id: &str) -> Result<Vec<(String, String)>, String> {
    let dir = version_dir(skill_dir, id)?;
    let mut out = Vec::new();
    collect(&dir, &dir, &mut out).map_err(|e| format!("cannot read version {id}: {e}"))?;
    out.sort_by(|a, b| (a.0 != FILE_NAME, &a.0).cmp(&(b.0 != FILE_NAME, &b.0)));
    Ok(out)
}

/// The skill's files as they are now, in the order `files` gives.
fn current_files(skill_dir: &Path) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    collect(skill_dir, skill_dir, &mut out)
        .map_err(|e| format!("cannot read {}: {e}", skill_dir.display()))?;
    out.sort_by(|a, b| (a.0 != FILE_NAME, &a.0).cmp(&(b.0 != FILE_NAME, &b.0)));
    Ok(out)
}

/// The unified diff from version `from` to version `to`, file by file,
/// each path led by the skill's name; with no `from`, every file of `to`
/// shows as added.
pub fn diff(skill_dir: &Path, from: Option<&str>, to: &str) -> Result<String, String> {
    let name = skill_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let old = match from {
        Some(from) => files(skill_dir, from)?,
        None => Vec::new(),
    };
    let new = files(skill_dir, to)?;
    let mut paths: Vec<&String> = old.iter().chain(&new).map(|(p, _)| p).collect();
    paths.sort_by(|a, b| (*a != FILE_NAME, a).cmp(&(*b != FILE_NAME, b)));
    paths.dedup();
    let find = |side: &[(String, String)], path: &str| {
        side.iter().find(|(p, _)| p == path).map(|(_, c)| c.clone())
    };
    Ok(paths
        .into_iter()
        .map(|path| {
            crate::changes::unified_diff(
                &format!("{name}/{path}"),
                find(&old, path).as_deref(),
                find(&new, path).as_deref(),
            )
            .diff
        })
        .collect())
}

/// The folder of version `id`, refusing an id that is not one of its
/// versions.
fn version_dir(skill_dir: &Path, id: &str) -> Result<PathBuf, String> {
    let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let dir = versions_dir(skill_dir)
        .filter(|_| plain)
        .map(|d| d.join(id))
        .filter(|d| d.is_dir())
        .ok_or_else(|| format!("no version {id} of this skill"))?;
    Ok(dir)
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            collect(root, &path, out)?;
        } else if kind.is_file() {
            let rel = path.strip_prefix(root).unwrap_or(&path);
            let rel = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let bytes = fs::read(&path)?;
            out.push((rel, String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
    Ok(())
}

/// Records the skill in `skill_dir` as it was before its first recorded
/// change, when it exists and has no version yet, so that change can be
/// undone.
pub fn record_original(skill_dir: &Path, now: i64) -> Result<(), String> {
    if !skill_dir.join(FILE_NAME).is_file() || !list(skill_dir).is_empty() {
        return Ok(());
    }
    record(skill_dir, skill_dir, &[], now, None, None).map(|_| ())
}

/// Records a new version: the files in `base` (when it exists) with
/// `files` written over them. Written before the skill itself is saved.
pub fn record(
    skill_dir: &Path,
    base: &Path,
    files: &[(String, String)],
    now: i64,
    session_id: Option<&str>,
    restored_from: Option<&str>,
) -> Result<Version, String> {
    let dir = versions_dir(skill_dir).ok_or("the skill has no versions folder")?;
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    // Ids sort by time; a second save in the same millisecond gets the next.
    let mut stamp = now.max(0);
    while dir.join(id_of(stamp)).exists() || dir.join(format!("{}.json", id_of(stamp))).exists() {
        stamp += 1;
    }
    let id = id_of(stamp);
    let target = dir.join(&id);
    let written = (|| -> std::io::Result<()> {
        fs::create_dir(&target)?;
        if base.is_dir() {
            copy_files(base, &target)?;
        }
        for (path, content) in files {
            let file = target.join(path);
            if let Some(parent) = file.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(file, content)?;
        }
        Ok(())
    })();
    if let Err(err) = written {
        let _ = fs::remove_dir_all(&target);
        return Err(format!("cannot record a version of the skill: {err}"));
    }
    let version = Version {
        id: id.clone(),
        saved_at: now,
        session_id: session_id.map(str::to_string),
        restored_from: restored_from.map(str::to_string),
    };
    let meta = serde_json::to_string_pretty(&version).map_err(|e| e.to_string())?;
    if let Err(err) = fs::write(dir.join(format!("{id}.json")), meta) {
        let _ = fs::remove_dir_all(&target);
        return Err(format!("cannot record a version of the skill: {err}"));
    }
    Ok(version)
}

/// Makes version `id` the skill's current content, recorded as a new
/// version that notes which one it restored; earlier versions stay.
pub fn restore(skill_dir: &Path, id: &str, now: i64) -> Result<Version, String> {
    let source = version_dir(skill_dir, id)?;
    record_original(skill_dir, now)?;
    // Edits made to the skill's files by hand since its last version are
    // kept as a version too, so restoring loses nothing.
    if let Some(latest) = list(skill_dir).last() {
        if current_files(skill_dir)? != files(skill_dir, &latest.id)? {
            record(skill_dir, skill_dir, &[], now, None, None)?;
        }
    }
    let version = record(skill_dir, &source, &[], now, None, Some(id))?;
    let saved = versions_dir(skill_dir)
        .map(|d| d.join(&version.id))
        .ok_or("the skill has no versions folder")?;
    replace_dir(&saved, skill_dir)
        .map_err(|e| format!("cannot restore {}: {e}", skill_dir.display()))?;
    Ok(version)
}

/// Replaces the contents of `dir` with a copy of `from`.
fn replace_dir(from: &Path, dir: &Path) -> std::io::Result<()> {
    if dir.exists() {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() && !path.is_symlink() {
                fs::remove_dir_all(&path)?;
            } else {
                fs::remove_file(&path)?;
            }
        }
    } else {
        fs::create_dir_all(dir)?;
    }
    copy_files(from, dir)
}

/// Copies the files and folders in `from` into the existing folder `to`,
/// leaving out symbolic links.
fn copy_files(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let dest = to.join(entry.file_name());
        if kind.is_dir() {
            fs::create_dir_all(&dest)?;
            copy_files(&entry.path(), &dest)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

fn id_of(stamp: i64) -> String {
    // Zero-padded so that ids sort as their times do.
    format!("{stamp:015}")
}
