//! The repository code index (PRD 2.0 §8.4, #509): each repository's
//! files, the symbols they define and the files they import, kept in the
//! database and brought up to date from file sizes and times whenever it
//! is read. Symbols and imports come from line patterns (ADR 0030).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::UNIX_EPOCH;

use db::code_index::{FileStamp, ImportRow, SymbolRow};
use regex::Regex;
use sqlx::SqlitePool;

/// Why the index could not be read or brought up to date.
#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error(transparent)]
    Db(#[from] db::DbError),
    #[error("indexing stopped: {0}")]
    Stopped(String),
}

/// Larger files are listed but not read.
pub const MAX_FILE_BYTES: u64 = 1_000_000;
/// Most files indexed in one repository.
pub const MAX_FILES: usize = 50_000;

/// A language the index reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    TypeScript,
    Python,
}

impl Language {
    pub fn of(path: &str) -> Option<Self> {
        let ext = path.rsplit_once('.')?.1;
        match ext {
            "rs" => Some(Self::Rust),
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some(Self::TypeScript),
            "py" | "pyi" => Some(Self::Python),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::Python => "python",
        }
    }
}

/// A symbol a file defines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub kind: &'static str,
    pub line: u32,
}

/// A module a file imports, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub target: String,
    pub line: u32,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

const VIS: &str = r"^\s*(?:pub(?:\([^)]*\))?\s+)?";

static RUST: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (
            re(&format!(
                r#"{VIS}(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+([A-Za-z_]\w*)"#
            )),
            "function",
        ),
        (
            re(&format!(r"{VIS}(?:struct|union)\s+([A-Za-z_]\w*)")),
            "struct",
        ),
        (re(&format!(r"{VIS}enum\s+([A-Za-z_]\w*)")), "enum"),
        (
            re(&format!(r"{VIS}(?:unsafe\s+)?trait\s+([A-Za-z_]\w*)")),
            "trait",
        ),
        (re(&format!(r"{VIS}type\s+([A-Za-z_]\w*)")), "type"),
        (re(&format!(r"{VIS}mod\s+([A-Za-z_]\w*)")), "module"),
        (
            re(&format!(
                r"{VIS}(?:const|static)\s+(?:mut\s+)?([A-Za-z_]\w*)\s*:"
            )),
            "const",
        ),
        (re(r"^\s*macro_rules!\s*([A-Za-z_]\w*)"), "macro"),
    ]
});
static RUST_USE: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"{VIS}use\s+((?:::)?[A-Za-z_][\w:]*)")));
static RUST_MOD: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"{VIS}mod\s+([A-Za-z_]\w*)\s*;")));

const EXPORT: &str = r"^\s*(?:export\s+)?(?:default\s+)?(?:declare\s+)?";

static TS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (
            re(&format!(
                r"{EXPORT}(?:async\s+)?function\s*\*?\s*([A-Za-z_$][\w$]*)"
            )),
            "function",
        ),
        (
            re(&format!(
                r"{EXPORT}(?:abstract\s+)?class\s+([A-Za-z_$][\w$]*)"
            )),
            "class",
        ),
        (
            re(&format!(r"{EXPORT}interface\s+([A-Za-z_$][\w$]*)")),
            "interface",
        ),
        (
            re(&format!(
                r"{EXPORT}type\s+([A-Za-z_$][\w$]*)\s*(?:<.*>)?\s*="
            )),
            "type",
        ),
        (
            re(&format!(r"{EXPORT}(?:const\s+)?enum\s+([A-Za-z_$][\w$]*)")),
            "enum",
        ),
        (
            re(
                r"^\s*(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*(?::[^=]+)?=\s*(?:async\s+)?(?:function\b|\([^)]*\)\s*(?::[^=]+)?=>|[A-Za-z_$][\w$]*\s*=>)",
            ),
            "function",
        ),
        (
            re(r"^\s*export\s+(?:const|let|var)\s+([A-Za-z_$][\w$]*)"),
            "const",
        ),
    ]
});
static TS_IMPORTS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        re(r#"\bfrom\s*['"]([^'"]+)['"]"#),
        re(r#"^\s*import\s*['"]([^'"]+)['"]"#),
        re(r#"\b(?:require|import)\(\s*['"]([^'"]+)['"]\s*\)"#),
    ]
});

static PY: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (re(r"^\s*(?:async\s+)?def\s+([A-Za-z_]\w*)"), "function"),
        (re(r"^\s*class\s+([A-Za-z_]\w*)"), "class"),
    ]
});
static PY_FROM: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*from\s+(\.*[\w.]*)\s+import\b"));
static PY_IMPORT: LazyLock<Regex> = LazyLock::new(|| {
    re(r"^\s*import\s+([\w.]+(?:\s+as\s+\w+)?(?:\s*,\s*[\w.]+(?:\s+as\s+\w+)?)*)")
});

/// The symbols and imports in `text`, a file of `language`.
pub fn extract(language: Language, text: &str) -> (Vec<Symbol>, Vec<Import>) {
    let mut symbols = Vec::new();
    let mut imports = Vec::new();
    let mut in_block_comment = false;
    for (n, line) in text.lines().enumerate() {
        let at = u32::try_from(n + 1).unwrap_or(u32::MAX);
        let trimmed = line.trim_start();
        // Commented-out code defines nothing.
        if language != Language::Python {
            if in_block_comment {
                in_block_comment = !trimmed.contains("*/");
                continue;
            }
            if trimmed.starts_with("/*") && !trimmed.contains("*/") {
                in_block_comment = true;
                continue;
            }
            if trimmed.starts_with("//") || trimmed.starts_with('*') {
                continue;
            }
        } else if trimmed.starts_with('#') {
            continue;
        }
        let patterns: &[(Regex, &str)] = match language {
            Language::Rust => &RUST,
            Language::TypeScript => &TS,
            Language::Python => &PY,
        };
        if let Some((name, kind)) = patterns
            .iter()
            .find_map(|(pattern, kind)| Some((pattern.captures(line)?[1].to_string(), *kind)))
        {
            symbols.push(Symbol {
                name,
                kind,
                line: at,
            });
        }
        let mut add = |target: &str| {
            let target = target.trim().trim_end_matches("::");
            if !target.is_empty() {
                imports.push(Import {
                    target: target.to_string(),
                    line: at,
                });
            }
        };
        match language {
            Language::Rust => {
                if let Some(found) = RUST_USE.captures(line) {
                    add(&found[1]);
                } else if let Some(found) = RUST_MOD.captures(line) {
                    add(&format!("self::{}", &found[1]));
                }
            }
            Language::TypeScript => {
                for pattern in TS_IMPORTS.iter() {
                    for found in pattern.captures_iter(line) {
                        add(&found[1]);
                    }
                }
            }
            Language::Python => {
                if let Some(found) = PY_FROM.captures(line) {
                    add(&found[1]);
                } else if let Some(found) = PY_IMPORT.captures(line) {
                    for module in found[1].split(',') {
                        add(module.split_whitespace().next().unwrap_or(""));
                    }
                }
            }
        }
    }
    (symbols, imports)
}

/// `path` with `.` and `..` folded; `None` when it climbs out of the root.
fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn join(dir: &str, rest: &str) -> String {
    if dir.is_empty() {
        rest.to_string()
    } else {
        format!("{dir}/{rest}")
    }
}

/// The `src` folder of the crate `from` belongs to.
fn crate_src(from: &str) -> Option<String> {
    let at = from
        .match_indices("src/")
        .filter(|(i, _)| *i == 0 || from[..*i].ends_with('/'))
        .last()?
        .0;
    Some(from[..at + 3].to_string())
}

/// The repository file that `target`, imported by `from`, names, when it is
/// one of `files`; `None` for a package from outside the repository.
pub fn resolve(from: &str, target: &str, files: &HashSet<String>) -> Option<String> {
    let found = |candidates: Vec<String>| candidates.into_iter().find(|c| files.contains(c));
    match Language::of(from)? {
        Language::TypeScript => {
            if !target.starts_with('.') {
                return None;
            }
            let base = normalize(&join(dir_of(from), target))?;
            let stem = base
                .strip_suffix(".js")
                .or_else(|| base.strip_suffix(".jsx"))
                .or_else(|| base.strip_suffix(".mjs"))
                .unwrap_or(&base)
                .to_string();
            let mut candidates = vec![base.clone()];
            for ext in ["ts", "tsx", "d.ts", "js", "jsx", "mjs"] {
                candidates.push(format!("{stem}.{ext}"));
            }
            for ext in ["ts", "tsx", "js", "jsx"] {
                candidates.push(format!("{base}/index.{ext}"));
            }
            found(candidates)
        }
        Language::Python => {
            let dots = target.chars().take_while(|c| *c == '.').count();
            let module = target[dots..].replace('.', "/");
            let bases: Vec<String> = if dots > 0 {
                let mut dir = dir_of(from).to_string();
                for _ in 1..dots {
                    dir = dir_of(&dir).to_string();
                }
                vec![dir]
            } else {
                vec![String::new(), "src".into()]
            };
            found(
                bases
                    .iter()
                    .flat_map(|base| {
                        let at = if module.is_empty() {
                            base.clone()
                        } else {
                            join(base, &module)
                        };
                        [format!("{at}.py"), join(&at, "__init__.py")]
                    })
                    .collect(),
            )
        }
        Language::Rust => {
            let mut segments: Vec<&str> = target.split("::").filter(|s| !s.is_empty()).collect();
            let first = *segments.first()?;
            // The folder a module's children live in.
            let module_dir = |file: &str| {
                let name = file.rsplit('/').next().unwrap_or(file);
                if matches!(name, "mod.rs" | "lib.rs" | "main.rs") {
                    dir_of(file).to_string()
                } else {
                    file.trim_end_matches(".rs").to_string()
                }
            };
            let base = match first {
                "crate" => {
                    segments.remove(0);
                    crate_src(from)?
                }
                "self" => {
                    segments.remove(0);
                    module_dir(from)
                }
                "super" => {
                    let mut dir = module_dir(from);
                    while segments.first() == Some(&"super") {
                        segments.remove(0);
                        dir = dir_of(&dir).to_string();
                    }
                    dir
                }
                _ => return None,
            };
            // The longest prefix that is a module file: the rest are items.
            // With none, the items are the base module's own.
            (1..=segments.len())
                .rev()
                .find_map(|len| {
                    let at = join(&base, &segments[..len].join("/"));
                    found(vec![format!("{at}.rs"), format!("{at}/mod.rs")])
                })
                .or_else(|| {
                    found(vec![
                        format!("{base}.rs"),
                        join(&base, "mod.rs"),
                        join(&base, "lib.rs"),
                        join(&base, "main.rs"),
                    ])
                })
        }
    }
}

/// What a refresh found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Refreshed {
    pub files: usize,
    pub changed: usize,
    pub removed: usize,
}

/// The files of `root` the index may read: a repository's tracked and
/// untracked-but-not-ignored files, or a folder's files outside the usual
/// build and dependency folders.
fn listed(root: &Path) -> Vec<String> {
    if git::is_repository(root) {
        if let Ok(files) = git::listed_files(root) {
            return files;
        }
    }
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(root.join(&dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.')
                || matches!(
                    name.as_str(),
                    "node_modules" | "target" | "dist" | "build" | "__pycache__" | "venv"
                )
            {
                continue;
            }
            let rel = dir.join(&name);
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => stack.push(rel),
                Ok(kind) if kind.is_file() => {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
                _ => {}
            }
            if out.len() >= MAX_FILES {
                return out;
            }
        }
    }
    out
}

/// A file's size and modification time.
fn stamp(path: &Path) -> Option<FileStamp> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis();
    Some(FileStamp {
        size: i64::try_from(meta.len()).unwrap_or(i64::MAX),
        modified: i64::try_from(modified).unwrap_or(i64::MAX),
    })
}

/// One file read for the index.
struct Read {
    path: String,
    stamp: FileStamp,
    language: Language,
    symbols: Vec<Symbol>,
    imports: Vec<Import>,
}

/// Brings project `project_id`'s index of `root` up to date: files whose
/// size or time changed are read again, and gone files are dropped.
pub async fn refresh(
    pool: &SqlitePool,
    project_id: &str,
    root: &Path,
) -> Result<Refreshed, IndexError> {
    let known = db::code_index::stamps(pool, project_id).await?;
    let dir = root.to_path_buf();
    let (reads, files) = tokio::task::spawn_blocking(move || {
        let mut files: Vec<String> = listed(&dir)
            .into_iter()
            .filter(|path| Language::of(path).is_some())
            .collect();
        files.truncate(MAX_FILES);
        let mut reads = Vec::new();
        for path in &files {
            let full = dir.join(path);
            let Some(stamp) = stamp(&full) else { continue };
            if known.get(path) == Some(&stamp) {
                continue;
            }
            let language = Language::of(path).expect("filtered above");
            let text = if stamp.size as u64 <= MAX_FILE_BYTES {
                std::fs::read_to_string(&full).unwrap_or_default()
            } else {
                String::new()
            };
            let (symbols, imports) = extract(language, &text);
            reads.push(Read {
                path: path.clone(),
                stamp,
                language,
                symbols,
                imports,
            });
        }
        (reads, files)
    })
    .await
    .map_err(|err| IndexError::Stopped(err.to_string()))?;
    let present: HashSet<String> = files.into_iter().collect();
    let known = db::code_index::stamps(pool, project_id).await?;
    let gone: Vec<String> = known
        .keys()
        .filter(|path| !present.contains(*path))
        .cloned()
        .collect();
    for path in &gone {
        db::code_index::remove_file(pool, project_id, path).await?;
    }
    for read in &reads {
        let symbols: Vec<SymbolRow> = read
            .symbols
            .iter()
            .map(|s| SymbolRow {
                path: read.path.clone(),
                name: s.name.clone(),
                kind: s.kind.to_string(),
                line: i64::from(s.line),
            })
            .collect();
        let imports: Vec<ImportRow> = read
            .imports
            .iter()
            .map(|i| ImportRow {
                path: read.path.clone(),
                target: i.target.clone(),
                line: i64::from(i.line),
                resolved: resolve(&read.path, &i.target, &present),
            })
            .collect();
        db::code_index::put_file(
            pool,
            project_id,
            &read.path,
            read.language.name(),
            read.stamp,
            &symbols,
            &imports,
        )
        .await?;
    }
    // A new or removed file can change where other files' imports lead.
    if !gone.is_empty() || reads.iter().any(|r| !known.contains_key(&r.path)) {
        let mut moved = Vec::new();
        for import in db::code_index::imports(pool, project_id).await? {
            let now = resolve(&import.path, &import.target, &present);
            if now != import.resolved {
                moved.push((import.id, now));
            }
        }
        db::code_index::set_resolved(pool, &moved).await?;
    }
    Ok(Refreshed {
        files: present.len(),
        changed: reads.len(),
        removed: gone.len(),
    })
}

/// Paths and lines where the symbols named like `query` are defined: exact
/// names first, then names that start with it.
pub async fn symbols(
    pool: &SqlitePool,
    project_id: &str,
    query: &str,
    limit: i64,
) -> Result<Vec<(SymbolRow, String)>, IndexError> {
    Ok(db::code_index::symbols(pool, project_id, query.trim(), limit).await?)
}

/// Most symbols or dependents one agent answer lists (#510).
pub const MAX_LISTED: usize = 50;

/// The files that import a file, for the agent's check before it edits
/// one (#510).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Impact {
    pub path: String,
    /// Each importing file once, with the line of its first import.
    pub dependents: Vec<(String, u32)>,
}

/// The code index as the agent reads it (#510): the index of the folder a
/// session works in, kept under the project opened at that folder or, for
/// any other folder, under the folder itself.
#[derive(Clone)]
pub struct Index {
    pool: SqlitePool,
}

impl Index {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// The key the folder's index is kept under.
    async fn key(&self, root: &Path) -> Result<String, IndexError> {
        let given = root.to_string_lossy().into_owned();
        if let Some(project) = db::project_by_path(&self.pool, &given).await? {
            return Ok(project.id);
        }
        let canonical = std::fs::canonicalize(root)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or(given.clone());
        if canonical != given {
            if let Some(project) = db::project_by_path(&self.pool, &canonical).await? {
                return Ok(project.id);
            }
        }
        Ok(format!("folder:{canonical}"))
    }

    /// The folder's key, with its index brought up to date.
    async fn ready(&self, root: &Path) -> Result<String, IndexError> {
        let key = self.key(root).await?;
        refresh(&self.pool, &key, root).await?;
        Ok(key)
    }

    /// Where the symbols named like `query` are defined (`code_search`).
    pub async fn search(
        &self,
        root: &Path,
        query: &str,
        limit: usize,
    ) -> Result<String, IndexError> {
        let key = self.ready(root).await?;
        let limit = limit.clamp(1, MAX_LISTED);
        let found = symbols(&self.pool, &key, query, limit as i64).await?;
        if found.is_empty() {
            return Ok(format!(
                "No symbols named like `{}` are indexed.",
                query.trim()
            ));
        }
        let mut out = format!("{} symbol(s) named like `{}`:\n", found.len(), query.trim());
        for (row, language) in found {
            out.push_str(&format!(
                "{}:{} {} {} ({language})\n",
                row.path, row.line, row.kind, row.name
            ));
        }
        Ok(out)
    }

    /// The files that import `target`, a file path or a symbol's name
    /// (`dependents`).
    pub async fn dependents(&self, root: &Path, target: &str) -> Result<String, IndexError> {
        let key = self.ready(root).await?;
        let target = target.trim().trim_start_matches("./");
        let files = db::code_index::stamps(&self.pool, &key).await?;
        let defined: Vec<String> = if files.contains_key(target) {
            vec![target.to_string()]
        } else {
            let mut paths: Vec<String> = symbols(&self.pool, &key, target, MAX_LISTED as i64)
                .await?
                .into_iter()
                .filter(|(row, _)| row.name == target)
                .map(|(row, _)| row.path)
                .collect();
            paths.sort();
            paths.dedup();
            paths
        };
        if defined.is_empty() {
            return Ok(format!(
                "`{target}` is neither an indexed file nor an indexed symbol."
            ));
        }
        let mut out = String::new();
        for path in defined {
            let users = file_dependents(&self.pool, &key, &path).await?;
            if users.is_empty() {
                out.push_str(&format!("No indexed file imports {path}.\n"));
                continue;
            }
            out.push_str(&format!("{} file(s) import {path}:\n", users.len()));
            for (user, line) in users.iter().take(MAX_LISTED) {
                out.push_str(&format!("- {user}:{line}\n"));
            }
            if users.len() > MAX_LISTED {
                out.push_str(&format!("- and {} more\n", users.len() - MAX_LISTED));
            }
        }
        Ok(out)
    }

    /// What imports the file at `path`, relative to `root`.
    pub async fn impact(&self, root: &Path, path: &str) -> Result<Impact, IndexError> {
        let key = self.ready(root).await?;
        let path = path.trim_start_matches("./").to_string();
        let dependents = file_dependents(&self.pool, &key, &path).await?;
        Ok(Impact { path, dependents })
    }
}

/// Each file that imports `path` once, with its first import's line.
async fn file_dependents(
    pool: &SqlitePool,
    key: &str,
    path: &str,
) -> Result<Vec<(String, u32)>, IndexError> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for row in db::code_index::dependents(pool, key, path).await? {
        if out.last().is_some_and(|(p, _)| *p == row.path) {
            continue;
        }
        out.push((row.path, u32::try_from(row.line).unwrap_or(u32::MAX)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(symbols: &[Symbol]) -> Vec<(&str, &str)> {
        symbols.iter().map(|s| (s.name.as_str(), s.kind)).collect()
    }

    fn targets(imports: &[Import]) -> Vec<&str> {
        imports.iter().map(|i| i.target.as_str()).collect()
    }

    #[test]
    fn rust_symbols_and_imports_are_found() {
        let text = "use std::collections::HashMap;\npub(crate) use crate::db::{self, Row};\nmod parser;\n\n/// Docs.\npub async fn load() {}\n// fn commented() {}\nstruct Row;\npub enum Kind { A }\npub trait Store {}\nconst MAX: usize = 3;\nmacro_rules! hello { () => {} }\nimpl Row {\n    pub fn new() -> Self { Row }\n}\n";
        let (symbols, imports) = extract(Language::Rust, text);
        assert_eq!(
            names(&symbols),
            [
                ("parser", "module"),
                ("load", "function"),
                ("Row", "struct"),
                ("Kind", "enum"),
                ("Store", "trait"),
                ("MAX", "const"),
                ("hello", "macro"),
                ("new", "function"),
            ]
        );
        assert_eq!(
            targets(&imports),
            ["std::collections::HashMap", "crate::db", "self::parser"]
        );
        assert_eq!(symbols[1].line, 6);
    }

    #[test]
    fn typescript_symbols_and_imports_are_found() {
        let text = "import React from 'react';\nimport { a,\n  b } from './util';\nimport './styles.css';\nexport default function App() {}\nexport const useThing = () => 1;\nexport const LIMIT = 4;\nexport interface Props {}\nexport type Id = string;\nclass Store {}\nconst lazy = import('./lazy');\n/*\nfunction hidden() {}\n*/\n";
        let (symbols, imports) = extract(Language::TypeScript, text);
        assert_eq!(
            names(&symbols),
            [
                ("App", "function"),
                ("useThing", "function"),
                ("LIMIT", "const"),
                ("Props", "interface"),
                ("Id", "type"),
                ("Store", "class"),
            ]
        );
        assert_eq!(
            targets(&imports),
            ["react", "./util", "./styles.css", "./lazy"]
        );
    }

    #[test]
    fn python_symbols_and_imports_are_found() {
        let text = "import os, sys as system\nfrom .models import User\nfrom app.db import session\n# def nope(): pass\nclass Repo:\n    async def save(self):\n        pass\ndef main():\n    pass\n";
        let (symbols, imports) = extract(Language::Python, text);
        assert_eq!(
            names(&symbols),
            [
                ("Repo", "class"),
                ("save", "function"),
                ("main", "function")
            ]
        );
        assert_eq!(targets(&imports), ["os", "sys", ".models", "app.db"]);
    }

    #[test]
    fn imports_lead_to_the_files_they_name() {
        let files: HashSet<String> = [
            "src/lib.rs",
            "src/db/mod.rs",
            "src/db/rows.rs",
            "src/parser.rs",
            "web/app.tsx",
            "web/util/index.ts",
            "web/api.ts",
            "app/__init__.py",
            "app/db.py",
            "app/models.py",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let r = |from: &str, target: &str| resolve(from, target, &files);
        assert_eq!(
            r("src/lib.rs", "crate::db::rows::Row").as_deref(),
            Some("src/db/rows.rs")
        );
        assert_eq!(
            r("src/lib.rs", "crate::db").as_deref(),
            Some("src/db/mod.rs")
        );
        assert_eq!(
            r("src/lib.rs", "self::parser").as_deref(),
            Some("src/parser.rs")
        );
        assert_eq!(
            r("src/db/rows.rs", "super::Store").as_deref(),
            Some("src/db/mod.rs")
        );
        assert_eq!(r("src/lib.rs", "std::fs"), None);
        assert_eq!(
            r("src/parser.rs", "crate::Thing").as_deref(),
            Some("src/lib.rs")
        );
        assert_eq!(
            r("web/app.tsx", "./util").as_deref(),
            Some("web/util/index.ts")
        );
        assert_eq!(r("web/app.tsx", "./api.js").as_deref(), Some("web/api.ts"));
        assert_eq!(r("web/app.tsx", "react"), None);
        assert_eq!(r("web/app.tsx", "../../outside"), None);
        assert_eq!(r("app/db.py", ".models").as_deref(), Some("app/models.py"));
        assert_eq!(r("main.py", "app.db").as_deref(), Some("app/db.py"));
        assert_eq!(r("main.py", "app").as_deref(), Some("app/__init__.py"));
    }

    #[tokio::test]
    async fn the_agent_index_searches_and_lists_what_imports_a_file() {
        let pool = db::connect(":memory:").await.unwrap();
        let dir = std::env::temp_dir().join(format!(
            "ig-agent-index-{}-{}",
            std::process::id(),
            crate::projects::now_ms()
        ));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("src/lib.rs"),
            "mod a;\nmod b;\npub fn start() {}\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/a.rs"),
            "use crate::start;\nuse crate::start as s;\n",
        )
        .unwrap();
        std::fs::write(dir.join("src/b.rs"), "use crate::start;\n").unwrap();
        let index = Index::new(pool);

        let found = index.search(&dir, "start", 10).await.unwrap();
        assert!(found.contains("src/lib.rs:3 function start"), "{found}");
        let by_file = index.dependents(&dir, "src/lib.rs").await.unwrap();
        assert!(
            by_file.starts_with("2 file(s) import src/lib.rs"),
            "{by_file}"
        );
        assert_eq!(index.dependents(&dir, "start").await.unwrap(), by_file);
        let impact = index.impact(&dir, "./src/lib.rs").await.unwrap();
        assert_eq!(
            impact.dependents,
            vec![("src/a.rs".to_string(), 1), ("src/b.rs".to_string(), 1)]
        );
        // `mod a;` in lib.rs leads to a.rs.
        assert_eq!(
            index.impact(&dir, "src/a.rs").await.unwrap().dependents,
            vec![("src/lib.rs".to_string(), 1)]
        );
        assert!(index
            .dependents(&dir, "missing")
            .await
            .unwrap()
            .contains("neither"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
