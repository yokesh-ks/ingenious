//! Security Hub connections (PRD 2.0 §13, #550): external security tools
//! the Hub syncs findings from, and the first of them, the open OSV
//! vulnerability database.
//!
//! A connection names a provider and a repository. Syncing reads the
//! repository's lock files into packages, asks the provider about them
//! and normalises its answer into [`Finding`]s. Nothing here makes a
//! request, so the reading and the normalising are tested alone.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::security::{cvss_severity, severity, Finding};

/// How a provider signs requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auth {
    /// Open to anyone.
    None,
    /// An API key, kept in the secret store and sent as a bearer token.
    ApiKey,
}

/// A tool a connection can sync from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Provider {
    /// What connections store, e.g. `osv`.
    pub id: &'static str,
    pub name: &'static str,
    pub auth: Auth,
    /// Its API, unless the connection names another (a mirror).
    pub default_url: &'static str,
}

/// The open vulnerability database at osv.dev.
pub const OSV: Provider = Provider {
    id: "osv",
    name: "OSV",
    auth: Auth::None,
    default_url: "https://api.osv.dev",
};

/// Every provider a connection can use.
pub const PROVIDERS: [Provider; 1] = [OSV];

pub fn provider(id: &str) -> Option<Provider> {
    PROVIDERS.into_iter().find(|p| p.id == id)
}

/// A package at a version, in an OSV ecosystem.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Package {
    /// `crates.io`, `npm` or `PyPI`.
    pub ecosystem: &'static str,
    pub name: String,
    pub version: String,
    /// The lock file it was read from.
    pub file: String,
}

/// The lock files packages are read from, by file name.
pub const LOCK_FILES: [&str; 3] = ["Cargo.lock", "package-lock.json", "requirements.txt"];

/// The packages a lock file at `path` pins; nothing for other files.
pub fn packages(path: &str, text: &str) -> Vec<Package> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let found = match name {
        "Cargo.lock" => cargo_lock(text),
        "package-lock.json" => npm_lock(text),
        "requirements.txt" => requirements(text),
        _ => Vec::new(),
    };
    let mut out: Vec<Package> = found
        .into_iter()
        .map(|(ecosystem, name, version)| Package {
            ecosystem,
            name,
            version,
            file: path.to_string(),
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn unquote(value: &str) -> String {
    value.trim().trim_matches('"').to_string()
}

/// Registry crates from a Cargo.lock; path and git crates are left out.
fn cargo_lock(text: &str) -> Vec<(&'static str, String, String)> {
    let mut out = Vec::new();
    let mut current: (Option<String>, Option<String>, bool) = (None, None, false);
    let mut flush = |c: &mut (Option<String>, Option<String>, bool)| {
        if let (Some(name), Some(version), true) = (c.0.take(), c.1.take(), c.2) {
            out.push(("crates.io", name, version));
        }
        *c = (None, None, false);
    };
    for line in text.lines().map(str::trim) {
        if line == "[[package]]" {
            flush(&mut current);
        } else if let Some(v) = line.strip_prefix("name = ") {
            current.0 = Some(unquote(v));
        } else if let Some(v) = line.strip_prefix("version = ") {
            current.1 = Some(unquote(v));
        } else if let Some(v) = line.strip_prefix("source = ") {
            current.2 = unquote(v).starts_with("registry+");
        }
    }
    flush(&mut current);
    out
}

/// Installed packages from an npm lock file, version 1, 2 or 3.
fn npm_lock(text: &str) -> Vec<(&'static str, String, String)> {
    let Ok(lock) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(packages) = lock.get("packages").and_then(Value::as_object) {
        for (key, entry) in packages {
            let Some((_, name)) = key.rsplit_once("node_modules/") else {
                continue;
            };
            if entry.get("link").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            if let Some(version) = entry.get("version").and_then(Value::as_str) {
                out.push(("npm", name.to_string(), version.to_string()));
            }
        }
    } else if let Some(deps) = lock.get("dependencies") {
        fn walk(deps: &Value, out: &mut Vec<(&'static str, String, String)>) {
            for (name, entry) in deps.as_object().into_iter().flatten() {
                if let Some(version) = entry.get("version").and_then(Value::as_str) {
                    out.push(("npm", name.clone(), version.to_string()));
                }
                if let Some(nested) = entry.get("dependencies") {
                    walk(nested, out);
                }
            }
        }
        walk(deps, &mut out);
    }
    out
}

/// Pinned (`name==version`) requirements.
fn requirements(text: &str) -> Vec<(&'static str, String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.split('#').next()?.split(';').next()?.trim();
            let (name, version) = line.split_once("==")?;
            let name = name.split('[').next()?.trim();
            let version = version.split(',').next()?.trim();
            (!name.is_empty() && !version.is_empty() && !name.starts_with('-'))
                .then(|| ("PyPI", name.to_string(), version.to_string()))
        })
        .collect()
}

/// The body of an OSV `POST /v1/querybatch` for `packages`.
pub fn osv_query(packages: &[Package]) -> Value {
    let queries: Vec<Value> = packages
        .iter()
        .map(|p| json!({"package": {"name": p.name, "ecosystem": p.ecosystem}, "version": p.version}))
        .collect();
    json!({ "queries": queries })
}

/// The vulnerability ids an OSV batch answer gives for each package, in
/// the order of the query.
pub fn osv_batch_ids(answer: &Value) -> Vec<Vec<String>> {
    answer
        .get("results")
        .and_then(Value::as_array)
        .map(|results| {
            results
                .iter()
                .map(|r| {
                    r.get("vulns")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|v| v.get("id").and_then(Value::as_str))
                        .map(str::to_string)
                        .collect()
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The severity an OSV record gives: its database's word, else its CVSS
/// vector, else medium.
fn osv_severity(vuln: &Value) -> &'static str {
    let word = vuln
        .pointer("/database_specific/severity")
        .and_then(Value::as_str)
        .or_else(|| {
            vuln.get("affected")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .find_map(|a| {
                    a.pointer("/ecosystem_specific/severity")
                        .and_then(Value::as_str)
                })
        });
    if let Some(word) = word {
        return severity(word);
    }
    vuln.get("severity")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| s.get("score").and_then(Value::as_str))
        .find_map(cvss_severity)
        .unwrap_or("medium")
}

/// The first fixed version an OSV record names for `package`.
fn osv_fix(vuln: &Value, package: &Package) -> Option<String> {
    vuln.get("affected")?
        .as_array()?
        .iter()
        .filter(|a| {
            a.pointer("/package/name").and_then(Value::as_str) == Some(package.name.as_str())
        })
        .flat_map(|a| {
            a.get("ranges")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
        .flat_map(|r| {
            r.get("events")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
        .find_map(|e| e.get("fixed").and_then(Value::as_str))
        .map(str::to_string)
}

/// Normalises OSV's answer: one finding per package and vulnerability.
/// `ids` is [`osv_batch_ids`] of the answer to [`osv_query`] of
/// `packages`; `records` holds the full record of each id it could read.
pub fn osv_findings(
    packages: &[Package],
    ids: &[Vec<String>],
    records: &BTreeMap<String, Value>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    for (package, ids) in packages.iter().zip(ids) {
        for id in ids {
            let record = records.get(id);
            let title = record
                .and_then(|r| r.get("summary").and_then(Value::as_str))
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| id.clone());
            let detail = record
                .and_then(|r| r.get("details").and_then(Value::as_str))
                .unwrap_or_default()
                .trim()
                .to_string();
            let advisory = record
                .and_then(|r| r.get("aliases").and_then(Value::as_array))
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .find(|a| a.starts_with("CVE-"))
                .map(|cve| format!("{id} ({cve})"))
                .unwrap_or_else(|| id.clone());
            out.push(Finding {
                scanner: format!("{}-{}", OSV.id, package.ecosystem.to_ascii_lowercase()),
                fingerprint: format!("{}@{}:{id}", package.name, package.version),
                severity: record.map_or("medium", osv_severity).to_string(),
                title,
                detail,
                package: Some(package.name.clone()),
                version: Some(package.version.clone()),
                advisory: Some(advisory),
                fix: record.and_then(|r| osv_fix(r, package)),
                path: Some(package.file.clone()),
                line: None,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_files_read_into_pinned_packages() {
        let cargo = "version = 4\n\n[[package]]\nname = \"app\"\nversion = \"0.1.0\"\n\n\
                     [[package]]\nname = \"time\"\nversion = \"0.1.43\"\n\
                     source = \"registry+https://github.com/rust-lang/crates.io-index\"\n";
        let seen = packages("Cargo.lock", cargo);
        assert_eq!(seen.len(), 1);
        assert_eq!(
            (seen[0].name.as_str(), seen[0].version.as_str()),
            ("time", "0.1.43")
        );
        assert_eq!(seen[0].ecosystem, "crates.io");

        let npm = r#"{"lockfileVersion": 3, "packages": {
            "": {"name": "web"},
            "node_modules/lodash": {"version": "4.17.20"},
            "node_modules/a/node_modules/minimist": {"version": "1.2.0"},
            "node_modules/local": {"link": true, "version": "1.0.0"}
        }}"#;
        let seen: Vec<_> = packages("web/package-lock.json", npm)
            .into_iter()
            .map(|p| format!("{}@{} {}", p.name, p.version, p.file))
            .collect();
        assert_eq!(
            seen,
            [
                "lodash@4.17.20 web/package-lock.json",
                "minimist@1.2.0 web/package-lock.json"
            ]
        );
        let old = r#"{"dependencies": {"a": {"version": "1.0.0", "dependencies": {"b": {"version": "2.0.0"}}}}}"#;
        assert_eq!(packages("package-lock.json", old).len(), 2);

        let pip = "# pinned\nDjango==3.2.1 ; python_version > '3'\nrequests[socks]==2.0\nflask>=2\n-r other.txt\n";
        let seen: Vec<_> = packages("requirements.txt", pip)
            .into_iter()
            .map(|p| format!("{} {}", p.name, p.version))
            .collect();
        assert_eq!(seen, ["Django 3.2.1", "requests 2.0"]);
        assert!(packages("README.md", "name==1").is_empty());
    }

    #[test]
    fn osv_answers_normalise_into_findings() {
        let pkgs = packages(
            "package-lock.json",
            r#"{"packages": {"node_modules/lodash": {"version": "4.17.20"}, "node_modules/ok": {"version": "1.0.0"}}}"#,
        );
        let query = osv_query(&pkgs);
        assert_eq!(query["queries"][0]["package"]["ecosystem"], "npm");
        assert_eq!(query["queries"][0]["version"], "4.17.20");

        let answer =
            json!({"results": [{"vulns": [{"id": "GHSA-35jh"}, {"id": "GHSA-unread"}]}, {}]});
        let ids = osv_batch_ids(&answer);
        assert_eq!(
            ids,
            vec![vec!["GHSA-35jh".to_string(), "GHSA-unread".into()], vec![]]
        );

        let mut records = BTreeMap::new();
        records.insert(
            "GHSA-35jh".to_string(),
            json!({
                "id": "GHSA-35jh",
                "summary": "Command injection in lodash",
                "details": "template allows code execution.",
                "aliases": ["CVE-2021-23337"],
                "database_specific": {"severity": "HIGH"},
                "affected": [{"package": {"name": "lodash", "ecosystem": "npm"},
                    "ranges": [{"type": "SEMVER", "events": [{"introduced": "0"}, {"fixed": "4.17.21"}]}]}]
            }),
        );
        let found = osv_findings(&pkgs, &ids, &records);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].scanner, "osv-npm");
        assert_eq!(found[0].severity, "high");
        assert_eq!(found[0].title, "Command injection in lodash");
        assert_eq!(
            found[0].advisory.as_deref(),
            Some("GHSA-35jh (CVE-2021-23337)")
        );
        assert_eq!(found[0].fix.as_deref(), Some("4.17.21"));
        assert_eq!(found[0].fingerprint, "lodash@4.17.20:GHSA-35jh");
        // A record it could not read still makes a finding, by its id.
        assert_eq!(
            (found[1].title.as_str(), found[1].severity.as_str()),
            ("GHSA-unread", "medium")
        );
        assert_eq!(provider("osv"), Some(OSV));
        assert_eq!(provider("nope"), None);
    }
}
