//! Installed packages and the permissions the user granted them (PRD 2.0
//! §4.1, §5 Policy).
//!
//! A package asks for its permissions in its manifest. Until the user has
//! answered every one it waits, and a single denial keeps it waiting: its
//! capabilities are registered only once every permission it asks for is
//! granted. Answers are stored and can be taken back, which makes the
//! package ask again. The user can also switch a package off, which stops
//! it loading without forgetting its answers, or uninstall it, which
//! forgets them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use api_types::{GrantState, InstalledPackage, PackageList, PackagePermission};
use db::packages::{
    disabled_packages, forget_grant, forget_package, list_grants, set_enabled as store_enabled,
    set_grant, GrantRow,
};
use db::DbError;
use packages::{installed, InstallError, Manifest, Store};
use sqlx::SqlitePool;

/// Why a package's permissions could not be read or answered.
#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("`{0}` is not installed")]
    NotInstalled(String),
    #[error("`{package}` does not ask for the `{permission}` permission")]
    NotAsked { package: String, permission: String },
    #[error("`{id}` is needed by {}", by.join(", "))]
    Needed { id: String, by: Vec<String> },
    #[error("the installed packages cannot be read: {0}")]
    Read(String),
    #[error(transparent)]
    Db(#[from] DbError),
}

/// Where installed packages live: `<data folder>/packages`, as the
/// `ingenious install` command puts them.
pub fn installed_dir() -> PathBuf {
    utils::data_dir().join("packages")
}

/// Every installed package with the answer to each permission it asks for.
pub async fn list(pool: &SqlitePool, dir: &Path) -> Result<PackageList, PackageError> {
    let manifests = installed(dir).map_err(|e| PackageError::Read(e.to_string()))?;
    let answers = answers(pool).await?;
    Ok(PackageList {
        packages: manifests.iter().map(|m| describe(m, &answers)).collect(),
    })
}

/// The installed packages whose capabilities may be registered: those
/// switched on with every permission granted. This is the only way the
/// host loads a package, and it is read afresh each time, so switching a
/// package on or off takes effect without a restart.
pub async fn loadable(
    pool: &SqlitePool,
    dir: &Path,
) -> Result<Vec<InstalledPackage>, PackageError> {
    Ok(list(pool, dir)
        .await?
        .packages
        .into_iter()
        .filter(|p| p.loaded)
        .collect())
}

/// Records the user's answer to `permission` for `id`.
pub async fn answer(
    pool: &SqlitePool,
    dir: &Path,
    id: &str,
    permission: &str,
    granted: bool,
    now: i64,
) -> Result<InstalledPackage, PackageError> {
    let manifest = asking(dir, id, permission)?;
    set_grant(pool, id, permission, granted, now).await?;
    Ok(describe(&manifest, &answers(pool).await?))
}

/// Takes back the answer to `permission` for `id`, so the package asks
/// again and stops loading until it is answered.
pub async fn revoke(
    pool: &SqlitePool,
    dir: &Path,
    id: &str,
    permission: &str,
) -> Result<InstalledPackage, PackageError> {
    let manifest = asking(dir, id, permission)?;
    forget_grant(pool, id, permission).await?;
    Ok(describe(&manifest, &answers(pool).await?))
}

/// Switches `id` on or off. Its answers are kept either way.
pub async fn set_enabled(
    pool: &SqlitePool,
    dir: &Path,
    id: &str,
    enabled: bool,
    now: i64,
) -> Result<InstalledPackage, PackageError> {
    let manifest = find(dir, id)?;
    store_enabled(pool, id, enabled, now).await?;
    Ok(describe(&manifest, &answers(pool).await?))
}

/// Removes `id` from disk and the lockfile and forgets its answers.
/// Refused while another installed package needs it.
pub async fn uninstall(
    pool: &SqlitePool,
    dir: &Path,
    id: &str,
) -> Result<PackageList, PackageError> {
    Store::new(dir).remove(id).map_err(|e| match e {
        InstallError::NotInstalled(id) => PackageError::NotInstalled(id),
        InstallError::Needed { id, by } => PackageError::Needed { id, by },
        other => PackageError::Read(other.to_string()),
    })?;
    forget_package(pool, id).await?;
    list(pool, dir).await
}

/// The manifest of installed package `id`.
fn find(dir: &Path, id: &str) -> Result<Manifest, PackageError> {
    installed(dir)
        .map_err(|e| PackageError::Read(e.to_string()))?
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| PackageError::NotInstalled(id.to_owned()))
}

/// The manifest of installed package `id`, which must ask for `permission`.
fn asking(dir: &Path, id: &str, permission: &str) -> Result<Manifest, PackageError> {
    let manifest = find(dir, id)?;
    if !manifest.permissions.iter().any(|p| p == permission) {
        return Err(PackageError::NotAsked {
            package: id.to_owned(),
            permission: permission.to_owned(),
        });
    }
    Ok(manifest)
}

type Grants = BTreeMap<(String, String), bool>;

/// What the user said: each permission's answer, and which packages are
/// switched off.
struct Answers {
    grants: Grants,
    disabled: BTreeSet<String>,
}

async fn answers(pool: &SqlitePool) -> Result<Answers, PackageError> {
    Ok(Answers {
        grants: grants(pool).await?,
        disabled: disabled_packages(pool).await?.into_iter().collect(),
    })
}

async fn grants(pool: &SqlitePool) -> Result<Grants, PackageError> {
    Ok(list_grants(pool)
        .await?
        .into_iter()
        .map(
            |GrantRow {
                 package_id,
                 permission,
                 granted,
                 ..
             }| ((package_id, permission), granted),
        )
        .collect())
}

fn describe(manifest: &Manifest, answers: &Answers) -> InstalledPackage {
    let grants = &answers.grants;
    let enabled = !answers.disabled.contains(&manifest.id);
    let permissions: Vec<PackagePermission> = manifest
        .permissions
        .iter()
        .map(|name| PackagePermission {
            name: name.clone(),
            state: match grants.get(&(manifest.id.clone(), name.clone())) {
                None => GrantState::Asked,
                Some(true) => GrantState::Granted,
                Some(false) => GrantState::Denied,
            },
        })
        .collect();
    InstalledPackage {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.to_string(),
        description: manifest.description.clone(),
        capabilities: manifest.capabilities.clone(),
        loaded: enabled && permissions.iter().all(|p| p.state == GrantState::Granted),
        enabled,
        permissions,
    }
}
