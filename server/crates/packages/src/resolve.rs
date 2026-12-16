//! Resolving dependency ranges to exact versions (PRD 2.0 §4.1).
//!
//! [`resolve`] walks a package's dependencies and picks, for every package
//! it needs, the highest published version that every range on it allows.
//! One version of each package is installed, so two ranges that no version
//! meets both are a conflict, reported with who asked for what.

use std::collections::BTreeMap;

use semver::{Version, VersionReq};

use crate::lock::{LockedPackage, Lockfile};

/// One published version of a package, as an index knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// The package's integrity, such as `sha256-…`.
    pub integrity: String,
    /// Its dependencies: package id to version range.
    pub dependencies: BTreeMap<String, VersionReq>,
}

/// Where the resolver learns which versions of a package exist.
pub trait Index {
    /// Every published version of `id`, in any order; empty when unknown.
    fn releases(&self, id: &str) -> Vec<Release>;
}

/// An index held in memory, such as a local registry's listing.
#[derive(Debug, Clone, Default)]
pub struct MemoryIndex {
    packages: BTreeMap<String, Vec<Release>>,
}

impl MemoryIndex {
    /// Adds a published version of `id`.
    pub fn publish(&mut self, id: &str, release: Release) {
        self.packages
            .entry(id.to_owned())
            .or_default()
            .push(release);
    }
}

impl Index for MemoryIndex {
    fn releases(&self, id: &str) -> Vec<Release> {
        self.packages.get(id).cloned().unwrap_or_default()
    }
}

/// Why dependencies could not be resolved.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ResolveError {
    #[error("no package `{id}` is published (needed by {by})")]
    Unknown { id: String, by: String },
    #[error("no version of `{id}` meets every range on it:\n{}", ranges(.wanted))]
    Conflict {
        id: String,
        /// Who asked for it, and with what range.
        wanted: Vec<(String, VersionReq)>,
    },
    #[error("the dependency ranges keep changing which versions fit; no stable set was found")]
    Unsettled,
    #[error(
        "`{id}` {version} was published again with a different integrity \
         (locked {locked}, now {found}); published versions cannot change"
    )]
    Changed {
        id: String,
        version: Version,
        locked: String,
        found: String,
    },
}

fn ranges(wanted: &[(String, VersionReq)]) -> String {
    wanted
        .iter()
        .map(|(by, req)| format!("- {by} needs {req}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The name a requirement from the root is reported under.
pub const ROOT: &str = "this package";

/// Resolves `dependencies` against `index` to exact versions.
///
/// A package already in `locked` keeps its integrity: if the index now
/// reports another integrity for the same version, that is
/// [`ResolveError::Changed`], since published versions are immutable.
pub fn resolve(
    dependencies: &BTreeMap<String, VersionReq>,
    index: &dyn Index,
    locked: Option<&Lockfile>,
) -> Result<Lockfile, ResolveError> {
    // Every range on each package, by who asked.
    let mut wanted: BTreeMap<String, Vec<(String, VersionReq)>> = BTreeMap::new();
    for (id, req) in dependencies {
        wanted
            .entry(id.clone())
            .or_default()
            .push((ROOT.to_owned(), req.clone()));
    }
    let mut picked: BTreeMap<String, Release> = BTreeMap::new();

    // Pick until nothing changes: a new pick may add ranges on others.
    for _ in 0..MAX_ROUNDS {
        let mut changed = false;
        let ids: Vec<String> = wanted.keys().cloned().collect();
        for id in ids {
            let reqs = wanted.get(&id).cloned().unwrap_or_default();
            if reqs.is_empty() {
                continue;
            }
            let release = pick(&id, &reqs, index)?;
            if picked.get(&id) == Some(&release) {
                continue;
            }
            // A different pick takes back what the old one asked for.
            if let Some(old) = picked.get(&id) {
                withdraw(&mut wanted, &requirer(&id, &old.version));
            }
            let me = requirer(&id, &release.version);
            for (dep, req) in &release.dependencies {
                wanted
                    .entry(dep.clone())
                    .or_default()
                    .push((me.clone(), req.clone()));
            }
            picked.insert(id, release);
            changed = true;
        }
        // Drop picks nothing asks for any more, with what they asked for.
        while let Some(id) = picked
            .keys()
            .find(|id| wanted.get(*id).is_none_or(|list| list.is_empty()))
            .cloned()
        {
            let old = picked.remove(&id).expect("just found");
            withdraw(&mut wanted, &requirer(&id, &old.version));
            changed = true;
        }
        wanted.retain(|_, list| !list.is_empty());
        if !changed {
            return finish(picked, locked);
        }
    }
    Err(ResolveError::Unsettled)
}

/// Rounds of picking before the resolver gives up.
const MAX_ROUNDS: usize = 1000;

fn withdraw(wanted: &mut BTreeMap<String, Vec<(String, VersionReq)>>, by: &str) {
    for list in wanted.values_mut() {
        list.retain(|(who, _)| who != by);
    }
}

fn finish(
    picked: BTreeMap<String, Release>,
    locked: Option<&Lockfile>,
) -> Result<Lockfile, ResolveError> {
    let packages = picked
        .into_iter()
        .map(|(id, release)| LockedPackage {
            id,
            version: release.version,
            integrity: release.integrity,
        })
        .collect::<Vec<_>>();
    if let Some(locked) = locked {
        for package in &packages {
            check_unchanged(locked, package)?;
        }
    }
    Ok(Lockfile { packages })
}

fn requirer(id: &str, version: &Version) -> String {
    format!("{id} {version}")
}

/// The highest version of `id` that every range allows.
fn pick(
    id: &str,
    reqs: &[(String, VersionReq)],
    index: &dyn Index,
) -> Result<Release, ResolveError> {
    let releases = index.releases(id);
    if releases.is_empty() {
        let by = reqs.first().map(|(by, _)| by.clone()).unwrap_or_default();
        return Err(ResolveError::Unknown {
            id: id.to_owned(),
            by,
        });
    }
    releases
        .into_iter()
        .filter(|r| reqs.iter().all(|(_, req)| req.matches(&r.version)))
        .max_by(|a, b| a.version.cmp(&b.version))
        .ok_or_else(|| ResolveError::Conflict {
            id: id.to_owned(),
            wanted: reqs.to_vec(),
        })
}

/// Fails when `locked` holds the same version of the package with another
/// integrity.
pub fn check_unchanged(locked: &Lockfile, package: &LockedPackage) -> Result<(), ResolveError> {
    match locked.get(&package.id) {
        Some(old) if old.version == package.version && old.integrity != package.integrity => {
            Err(ResolveError::Changed {
                id: package.id.clone(),
                version: package.version.clone(),
                locked: old.integrity.clone(),
                found: package.integrity.clone(),
            })
        }
        _ => Ok(()),
    }
}
