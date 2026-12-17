//! Installed packages and the permissions the user granted them (PRD 2.0
//! §4.1, §5 Policy).
//!
//! A package asks for its permissions in its manifest. Until the user has
//! answered every one it waits, and a single denial keeps it waiting: its
//! capabilities are registered only once every permission it asks for is
//! granted. Answers are stored and can be taken back, which makes the
//! package ask again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use api_types::{GrantState, InstalledPackage, PackageList, PackagePermission};
use db::packages::{forget_grant, list_grants, set_grant, GrantRow};
use db::DbError;
use packages::{installed, Manifest};
use sqlx::SqlitePool;

/// Why a package's permissions could not be read or answered.
#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("`{0}` is not installed")]
    NotInstalled(String),
    #[error("`{package}` does not ask for the `{permission}` permission")]
    NotAsked { package: String, permission: String },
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
    let grants = grants(pool).await?;
    Ok(PackageList {
        packages: manifests.iter().map(|m| describe(m, &grants)).collect(),
    })
}

/// The installed packages whose capabilities may be registered: those
/// with every permission granted. This is the only way the host loads a
/// package.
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
    Ok(describe(&manifest, &grants(pool).await?))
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
    Ok(describe(&manifest, &grants(pool).await?))
}

/// The manifest of installed package `id`, which must ask for `permission`.
fn asking(dir: &Path, id: &str, permission: &str) -> Result<Manifest, PackageError> {
    let manifest = installed(dir)
        .map_err(|e| PackageError::Read(e.to_string()))?
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| PackageError::NotInstalled(id.to_owned()))?;
    if !manifest.permissions.iter().any(|p| p == permission) {
        return Err(PackageError::NotAsked {
            package: id.to_owned(),
            permission: permission.to_owned(),
        });
    }
    Ok(manifest)
}

type Grants = BTreeMap<(String, String), bool>;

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

fn describe(manifest: &Manifest, grants: &Grants) -> InstalledPackage {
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
        loaded: permissions.iter().all(|p| p.state == GrantState::Granted),
        permissions,
    }
}
