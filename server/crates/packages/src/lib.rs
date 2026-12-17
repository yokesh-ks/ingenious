//! Ingenious package manifests (PRD 2.0 §4.1).
//!
//! Every package ships an `ingenious.package.json` that says what it is,
//! what it may do and what it needs. [`parse_manifest`] reads one and
//! reports every problem at once, each with the field it is about, so the
//! host can refuse an invalid package and say why. The schema is
//! documented in `docs/packages/manifest.md`.
//!
//! [`resolve`] turns dependency ranges into exact versions, and
//! [`Lockfile`] records them in `ingenious.lock`. [`Store`] installs,
//! updates and removes packages, checking each archive's integrity.

use std::collections::BTreeMap;
use std::fmt;

pub mod add;
pub mod author;
pub mod install;
pub mod lock;
pub mod registry;
pub mod resolve;
pub mod sign;

pub use add::{add, AddError, Added};
pub use author::{init, lint, publish, AuthorError, Published, PLACEHOLDER_INTEGRITY};
pub use install::{digest, Change, InstallError, Store, Verified, ARCHIVE_FILE, META_DIR};
pub use lock::{LockError, LockedPackage, Lockfile, LOCK_FILE};
pub use registry::{installed, PackageInfo, Registry, RegistryError, Summary};
pub use resolve::{resolve, Index, MemoryIndex, Release, ResolveError};
pub use sign::{
    add_trusted, generate_key, load_trusted, public_key, sign, SignError, SignatureFile, Trust,
    TrustedKey, SIGNATURE_FILE, TRUST_FILE,
};

use semver::{Version, VersionReq};
use serde_json::{Map, Value};

/// The file a package's manifest lives in.
pub const MANIFEST_FILE: &str = "ingenious.package.json";

/// What a package can provide (PRD 2.0 §4.2 package types).
pub const CAPABILITIES: &[&str] = &[
    "ui",
    "agent-ui",
    "tool",
    "connector",
    "provider",
    "skill",
    "scanner",
    "bot-engine",
    "backend",
    "template",
    "playbook",
    "remote-control",
    "harness",
];

/// What a package may ask to be allowed to do.
pub const PERMISSIONS: &[&str] = &[
    "fs.read",
    "fs.write",
    "network",
    "shell",
    "git",
    "browser",
    "secrets",
    "notifications",
    "remote-control",
];

/// A valid package manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// The package's published name, such as `@ingenious/agent-ui-core`.
    pub name: String,
    /// A stable reverse-domain id, such as `dev.ingenious.agent-ui-core`.
    pub id: String,
    pub version: Version,
    pub description: String,
    pub author: String,
    /// An SPDX licence expression, such as `Apache-2.0`.
    pub license: String,
    pub capabilities: Vec<String>,
    pub permissions: Vec<String>,
    /// Other packages it needs, by id, with the versions it accepts.
    pub dependencies: BTreeMap<String, VersionReq>,
    /// Named entry files, relative to the package folder.
    pub entrypoints: BTreeMap<String, String>,
    /// Source patterns a developer can copy into their own project with
    /// `ingenious add <package>/<pattern>`: each name to the files it
    /// copies, relative to the package folder. Optional; empty when absent.
    pub patterns: BTreeMap<String, Vec<String>>,
    /// The Ingenious host versions it runs on.
    pub compatibility: VersionReq,
    /// The package archive's digest, as `sha256-…` or `sha512-…`.
    pub integrity: String,
}

/// What is wrong with one field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Missing,
    /// The value is not of the expected JSON type.
    WrongType(&'static str),
    Empty,
    /// The value does not match the expected form; says which.
    Invalid(String),
    UnknownCapability(String),
    UnknownPermission(String),
    Duplicate(String),
}

/// One problem with a manifest, by field path (`dependencies.dev.x`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    pub field: String,
    pub problem: Problem,
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let field = &self.field;
        match &self.problem {
            Problem::Missing => write!(f, "{field}: is required"),
            Problem::WrongType(kind) => write!(f, "{field}: must be {kind}"),
            Problem::Empty => write!(f, "{field}: must not be empty"),
            Problem::Invalid(why) => write!(f, "{field}: {why}"),
            Problem::UnknownCapability(c) => write!(f, "{field}: unknown capability `{c}`"),
            Problem::UnknownPermission(p) => write!(f, "{field}: unknown permission `{p}`"),
            Problem::Duplicate(v) => write!(f, "{field}: `{v}` is listed twice"),
        }
    }
}

/// Why a manifest was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ManifestError {
    #[error("{MANIFEST_FILE} is not valid JSON: {0}")]
    Json(String),
    #[error("{MANIFEST_FILE} must hold a JSON object")]
    NotAnObject,
    #[error("{MANIFEST_FILE} is invalid:\n{}", list(.0))]
    Invalid(Vec<FieldError>),
}

fn list(errors: &[FieldError]) -> String {
    errors
        .iter()
        .map(|e| format!("- {e}"))
        .collect::<Vec<_>>()
        .join("\n")
}

impl ManifestError {
    /// The field problems, empty when the file was not a JSON object.
    pub fn fields(&self) -> &[FieldError] {
        match self {
            ManifestError::Invalid(errors) => errors,
            _ => &[],
        }
    }
}

/// Parses and validates a manifest's text.
pub fn parse_manifest(text: &str) -> Result<Manifest, ManifestError> {
    let value: Value =
        serde_json::from_str(text).map_err(|err| ManifestError::Json(err.to_string()))?;
    let Value::Object(object) = value else {
        return Err(ManifestError::NotAnObject);
    };
    let mut check = Checker {
        object: &object,
        errors: Vec::new(),
    };
    let name = check
        .text("name")
        .filter(|name| check.package_name("name", name));
    let id = check.text("id").filter(|id| check.reverse_domain("id", id));
    let version = check
        .text("version")
        .and_then(|v| check.version("version", &v));
    let description = check.text("description");
    let author = check.text("author");
    let license = check.text("license");
    let capabilities = check.names("capabilities", CAPABILITIES, Problem::UnknownCapability);
    let permissions = check.names("permissions", PERMISSIONS, Problem::UnknownPermission);
    let dependencies = check.dependencies();
    let entrypoints = check.entrypoints();
    let patterns = check.patterns();
    let compatibility = check
        .object("compatibility")
        .and_then(|c| match c.get("ingenious") {
            None => check.fail("compatibility.ingenious", Problem::Missing),
            Some(Value::String(range)) => check.range("compatibility.ingenious", range),
            Some(_) => check.fail("compatibility.ingenious", Problem::WrongType("a string")),
        });
    let integrity = check
        .text("integrity")
        .filter(|i| check.integrity("integrity", i));

    if !check.errors.is_empty() {
        return Err(ManifestError::Invalid(check.errors));
    }
    // Every field checked above is `Some` when no error was recorded.
    Ok(Manifest {
        name: name.unwrap(),
        id: id.unwrap(),
        version: version.unwrap(),
        description: description.unwrap(),
        author: author.unwrap(),
        license: license.unwrap(),
        capabilities: capabilities.unwrap(),
        permissions: permissions.unwrap(),
        dependencies: dependencies.unwrap(),
        entrypoints: entrypoints.unwrap(),
        patterns: patterns.unwrap(),
        compatibility: compatibility.unwrap(),
        integrity: integrity.unwrap(),
    })
}

struct Checker<'a> {
    object: &'a Map<String, Value>,
    errors: Vec<FieldError>,
}

impl Checker<'_> {
    fn fail<T>(&mut self, field: &str, problem: Problem) -> Option<T> {
        self.errors.push(FieldError {
            field: field.to_string(),
            problem,
        });
        None
    }

    /// A required, non-empty string field.
    fn text(&mut self, field: &str) -> Option<String> {
        match self.object.get(field) {
            None | Some(Value::Null) => self.fail(field, Problem::Missing),
            Some(Value::String(s)) if s.trim().is_empty() => self.fail(field, Problem::Empty),
            Some(Value::String(s)) => Some(s.clone()),
            Some(_) => self.fail(field, Problem::WrongType("a string")),
        }
    }

    fn object(&mut self, field: &str) -> Option<Map<String, Value>> {
        match self.object.get(field) {
            None | Some(Value::Null) => self.fail(field, Problem::Missing),
            Some(Value::Object(map)) => Some(map.clone()),
            Some(_) => self.fail(field, Problem::WrongType("an object")),
        }
    }

    fn package_name(&mut self, field: &str, name: &str) -> bool {
        let bare = match name.strip_prefix('@') {
            Some(scoped) => match scoped.split_once('/') {
                Some((scope, rest)) if is_slug(scope) => rest,
                _ => "",
            },
            None => name,
        };
        if is_slug(bare) && name.len() <= 214 {
            return true;
        }
        self.fail::<()>(
            field,
            Problem::Invalid("must be a lowercase package name such as `@scope/name`".into()),
        );
        false
    }

    fn reverse_domain(&mut self, field: &str, id: &str) -> bool {
        let parts: Vec<&str> = id.split('.').collect();
        if parts.len() >= 2 && parts.iter().all(|p| is_slug(p)) {
            return true;
        }
        self.fail::<()>(
            field,
            Problem::Invalid("must be a reverse-domain id such as `dev.example.tool`".into()),
        );
        false
    }

    fn version(&mut self, field: &str, text: &str) -> Option<Version> {
        match Version::parse(text) {
            Ok(v) => Some(v),
            Err(err) => self.fail(
                field,
                Problem::Invalid(format!("`{text}` is not a SemVer version ({err})")),
            ),
        }
    }

    fn range(&mut self, field: &str, text: &str) -> Option<VersionReq> {
        match VersionReq::parse(text) {
            Ok(r) => Some(r),
            Err(err) => self.fail(
                field,
                Problem::Invalid(format!("`{text}` is not a SemVer range ({err})")),
            ),
        }
    }

    fn integrity(&mut self, field: &str, text: &str) -> bool {
        let valid = ["sha256-", "sha512-"].iter().any(|prefix| {
            text.strip_prefix(prefix).is_some_and(|digest| {
                !digest.is_empty()
                    && digest
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
            })
        });
        if !valid {
            self.fail::<()>(
                field,
                Problem::Invalid("must be `sha256-<base64>` or `sha512-<base64>`".into()),
            );
        }
        valid
    }

    /// A list of names drawn from `known`, each at most once.
    fn names(
        &mut self,
        field: &str,
        known: &[&str],
        unknown: fn(String) -> Problem,
    ) -> Option<Vec<String>> {
        let items = match self.object.get(field) {
            None | Some(Value::Null) => return self.fail(field, Problem::Missing),
            Some(Value::Array(items)) => items,
            Some(_) => return self.fail(field, Problem::WrongType("an array of strings")),
        };
        let mut names = Vec::new();
        let mut ok = true;
        for (i, item) in items.iter().enumerate() {
            let at = format!("{field}[{i}]");
            match item {
                Value::String(name) if !known.contains(&name.as_str()) => {
                    ok = false;
                    self.fail::<()>(&at, unknown(name.clone()));
                }
                Value::String(name) if names.contains(name) => {
                    ok = false;
                    self.fail::<()>(&at, Problem::Duplicate(name.clone()));
                }
                Value::String(name) => names.push(name.clone()),
                _ => {
                    ok = false;
                    self.fail::<()>(&at, Problem::WrongType("a string"));
                }
            }
        }
        ok.then_some(names)
    }

    fn dependencies(&mut self) -> Option<BTreeMap<String, VersionReq>> {
        let map = self.object("dependencies")?;
        let mut deps = BTreeMap::new();
        let mut ok = true;
        for (id, range) in &map {
            let at = format!("dependencies.{id}");
            let parsed = match range {
                Value::String(r) if self.reverse_domain(&at, id) => self.range(&at, r),
                Value::String(_) => None,
                _ => self.fail(&at, Problem::WrongType("a string")),
            };
            match parsed {
                Some(r) => {
                    deps.insert(id.clone(), r);
                }
                None => ok = false,
            }
        }
        ok.then_some(deps)
    }

    fn entrypoints(&mut self) -> Option<BTreeMap<String, String>> {
        let map = self.object("entrypoints")?;
        if map.is_empty() {
            return self.fail("entrypoints", Problem::Empty);
        }
        let mut entries = BTreeMap::new();
        let mut ok = true;
        for (name, path) in &map {
            let at = format!("entrypoints.{name}");
            match path {
                Value::String(p) if is_relative_path(p) => {
                    entries.insert(name.clone(), p.clone());
                }
                Value::String(_) => {
                    ok = false;
                    self.fail::<()>(
                        &at,
                        Problem::Invalid("must be a path inside the package".into()),
                    );
                }
                _ => {
                    ok = false;
                    self.fail::<()>(&at, Problem::WrongType("a string"));
                }
            }
        }
        ok.then_some(entries)
    }

    /// The optional `patterns` field: each slug name to a non-empty list
    /// of distinct paths inside the package.
    fn patterns(&mut self) -> Option<BTreeMap<String, Vec<String>>> {
        let map = match self.object.get("patterns") {
            None | Some(Value::Null) => return Some(BTreeMap::new()),
            Some(Value::Object(map)) => map,
            Some(_) => return self.fail("patterns", Problem::WrongType("an object")),
        };
        let mut patterns = BTreeMap::new();
        let mut ok = true;
        for (name, files) in map {
            let at = format!("patterns.{name}");
            if !is_slug(name) {
                ok = false;
                self.fail::<()>(
                    &at,
                    Problem::Invalid("must be a lowercase name such as `dot-matrix`".into()),
                );
                continue;
            }
            let Value::Array(items) = files else {
                ok = false;
                self.fail::<()>(&at, Problem::WrongType("an array of strings"));
                continue;
            };
            if items.is_empty() {
                ok = false;
                self.fail::<()>(&at, Problem::Empty);
                continue;
            }
            let mut paths = Vec::new();
            for (i, item) in items.iter().enumerate() {
                let at = format!("{at}[{i}]");
                match item {
                    Value::String(p) if !is_relative_path(p) => {
                        ok = false;
                        self.fail::<()>(
                            &at,
                            Problem::Invalid("must be a path inside the package".into()),
                        );
                    }
                    Value::String(p) if paths.contains(p) => {
                        ok = false;
                        self.fail::<()>(&at, Problem::Duplicate(p.clone()));
                    }
                    Value::String(p) => paths.push(p.clone()),
                    _ => {
                        ok = false;
                        self.fail::<()>(&at, Problem::WrongType("a string"));
                    }
                }
            }
            patterns.insert(name.clone(), paths);
        }
        ok.then_some(patterns)
    }
}

/// Lowercase letters, digits and inner `-`, `_` or `.`.
fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
        && s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.ends_with(|c: char| c.is_ascii_alphanumeric())
}

/// A relative path that stays inside the package folder.
fn is_relative_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.starts_with('\\')
        && !p.contains(':')
        && p.split(['/', '\\']).all(|part| part != "..")
}
