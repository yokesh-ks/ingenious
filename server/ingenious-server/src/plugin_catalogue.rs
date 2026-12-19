//! The plugin catalogue (PRD 2.0 §4, §9; #525): the plugins a package
//! registry offers, installed as packages with their integrity checked.
//!
//! A plugin package is an ordinary package whose capabilities include
//! `tool` or `provider` and whose folder holds a `plugin.json` (ADR 0020).
//! Installing one checks its archive against the registry's integrity and
//! its signature against the trusted keys. It then loads like any package
//! (#430): only once it is switched on and every permission it asks for is
//! granted, and only while its files still match what was installed. Its
//! hooks get no more than the permissions it declares. Switching it on or
//! off, answering its permissions and uninstalling it use the packages
//! routes, which reload the plugins.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use api_types::{CataloguePlugin, InstallPluginRequest, InstalledPackage, PluginCatalogue};
use axum::{
    extract::{Path as UrlPath, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use packages::{load_trusted, Manifest, Registry, Store, Trust};
use semver::VersionReq;
use services::packages::{self as installed, installed_dir};

use crate::{packages_cli::REGISTRY_ENV, projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/plugins/catalogue", get(catalogue))
        .route("/plugins/catalogue/{id}/install", post(install))
}

/// Whether a package with `capabilities` adds a plugin.
fn adds_plugin(capabilities: &[String]) -> bool {
    capabilities.iter().any(|c| c == "tool" || c == "provider")
}

/// The store of installed packages, trusting the data folder's keys.
fn store(dir: &Path, allow_unsigned: bool) -> Store {
    let keys = load_trusted(&utils::data_dir()).unwrap_or_default();
    Store::new(dir).with_trust(Trust {
        keys,
        allow_unsigned,
    })
}

/// The installed plugin packages that may load: each one's id, folder and,
/// when its files no longer match what was installed, why not.
pub(crate) async fn loadable_plugins(
    pool: &sqlx::SqlitePool,
    dir: &Path,
) -> Vec<(String, PathBuf, Option<String>)> {
    let loadable = match installed::loadable(pool, dir).await {
        Ok(loadable) => loadable,
        Err(err) => {
            tracing::warn!(error = %err, "installed plugins");
            return Vec::new();
        }
    };
    let store = store(dir, true);
    loadable
        .into_iter()
        .filter(|p| adds_plugin(&p.capabilities))
        .filter(|p| {
            dir.join(&p.id)
                .join(agent::extensions::plugins::MANIFEST)
                .is_file()
        })
        .map(|p| {
            let problem = store
                .verify(&p.id)
                .err()
                .map(|err| format!("its integrity check failed: {err}"));
            (p.id.clone(), dir.join(&p.id), problem)
        })
        .collect()
}

/// The registry `INGENIOUS_REGISTRY` names, if it names one.
fn registry() -> Option<String> {
    std::env::var(REGISTRY_ENV)
        .ok()
        .filter(|s| !s.trim().is_empty())
}

/// The plugin packages `registry` offers, newest version each.
fn offered(registry: &Registry) -> Vec<Manifest> {
    registry
        .search("")
        .into_iter()
        .filter_map(|summary| {
            registry
                .manifest(&summary.id, &summary.latest.to_string())
                .ok()
        })
        .filter(|m| adds_plugin(&m.capabilities))
        .collect()
}

/// The catalogue read from the registry at `named`, with what of it is
/// installed in `dir`.
pub(crate) async fn read(
    pool: &sqlx::SqlitePool,
    dir: &Path,
    named: Option<String>,
) -> PluginCatalogue {
    let installed = installed::list(pool, dir)
        .await
        .map(|list| list.packages)
        .unwrap_or_default();
    let loaded: Vec<String> = loadable_plugins(pool, dir)
        .await
        .into_iter()
        .filter(|(_, _, problem)| problem.is_none())
        .map(|(id, _, _)| id)
        .collect();
    let Some(named) = named else {
        return PluginCatalogue {
            registry: None,
            problem: None,
            plugins: Vec::new(),
        };
    };
    let opened = {
        let named = named.clone();
        tokio::task::spawn_blocking(move || {
            crate::packages_cli::open_named(&named, &utils::data_dir()).map(|r| offered(&r))
        })
        .await
        .unwrap_or_else(|err| Err(err.to_string()))
    };
    match opened {
        Ok(manifests) => PluginCatalogue {
            registry: Some(named),
            problem: None,
            plugins: manifests
                .into_iter()
                .map(|m| describe(m, &installed, &loaded))
                .collect(),
        },
        Err(problem) => PluginCatalogue {
            registry: Some(named),
            problem: Some(problem),
            plugins: Vec::new(),
        },
    }
}

fn describe(
    manifest: Manifest,
    installed: &[InstalledPackage],
    loaded: &[String],
) -> CataloguePlugin {
    let here = installed.iter().find(|p| p.id == manifest.id);
    CataloguePlugin {
        loaded: loaded.contains(&manifest.id),
        enabled: here.is_some_and(|p| p.enabled),
        installed: here.map(|p| p.version.clone()),
        id: manifest.id,
        name: manifest.name,
        description: manifest.description,
        version: manifest.version.to_string(),
        permissions: manifest.permissions,
    }
}

async fn catalogue(State(state): State<Arc<AppState>>) -> Json<PluginCatalogue> {
    Json(read(&state.db, &installed_dir(), registry()).await)
}

/// Installs plugin `id` from the registry at `named` into `dir`, checking
/// its integrity and signature.
pub(crate) async fn install_from(
    named: Option<String>,
    dir: &Path,
    id: &str,
    allow_unsigned: bool,
) -> Result<(), ApiFailure> {
    let named = named.ok_or_else(|| {
        ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("no plugin catalogue: set {REGISTRY_ENV} to a package registry"),
        )
    })?;
    let dir = dir.to_path_buf();
    let id = id.to_owned();
    tokio::task::spawn_blocking(move || {
        let registry = crate::packages_cli::open_named(&named, &utils::data_dir())
            .map_err(|e| ApiFailure::new(StatusCode::BAD_GATEWAY, e))?;
        let manifest = offered(&registry)
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| {
                ApiFailure::new(
                    StatusCode::NOT_FOUND,
                    format!("the catalogue has no plugin {id}"),
                )
            })?;
        store(&dir, allow_unsigned)
            .install(&registry, &manifest.id, &VersionReq::STAR)
            .map_err(|e| ApiFailure::new(StatusCode::CONFLICT, e.to_string()))
    })
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))??;
    Ok(())
}

async fn install(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
    Json(body): Json<InstallPluginRequest>,
) -> Result<Json<PluginCatalogue>, ApiFailure> {
    let dir = installed_dir();
    install_from(registry(), &dir, &id, body.allow_unsigned).await?;
    crate::extensions::load_plugins(&state).await;
    Ok(Json(read(&state.db, &dir, registry()).await))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::schedules::tests::{state_with, Done};

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ingenious-catalogue-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A registry offering one plugin package, with a hook, and one
    /// package that is not a plugin.
    fn registry() -> PathBuf {
        let registry = folder("registry");
        for (id, capabilities) in [
            ("dev.acme.notes", json!(["tool"])),
            ("dev.acme.theme", json!(["ui"])),
        ] {
            let src = folder(id);
            let manifest = json!({
                "name": format!("@acme/{}", id.rsplit('.').next().unwrap()),
                "id": id,
                "version": "1.0.0",
                "description": "Keeps notes",
                "author": "Acme",
                "license": "MIT",
                "capabilities": capabilities,
                "permissions": ["fs.read"],
                "dependencies": {},
                "entrypoints": { "plugin": "plugin.json" },
                "compatibility": { "ingenious": ">=2.0.0" },
                "integrity": packages::PLACEHOLDER_INTEGRITY
            });
            std::fs::write(src.join(packages::MANIFEST_FILE), manifest.to_string()).unwrap();
            let plugin = json!({
                "tools": [{ "name": "add", "description": "Add a note", "command": ["./add.sh"] }],
                "hooks": [{ "when": "after", "tools": ["edit"], "command": ["./check.sh"] }]
            });
            std::fs::write(src.join("plugin.json"), plugin.to_string()).unwrap();
            std::fs::write(src.join("add.sh"), "echo added\n").unwrap();
            std::fs::write(src.join("check.sh"), "exit 0\n").unwrap();
            packages::publish(&src, &registry, None).unwrap();
        }
        registry
    }

    #[tokio::test]
    async fn a_plugin_from_the_catalogue_loads_once_installed_granted_and_intact() {
        let state = state_with(Arc::new(Done)).await;
        let registry = Some(registry().to_string_lossy().into_owned());
        let dir = folder("installed");

        let catalogue = read(&state.db, &dir, registry.clone()).await;
        assert_eq!(catalogue.problem, None);
        let ids: Vec<&str> = catalogue.plugins.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["dev.acme.notes"], "only packages that add a plugin");
        assert_eq!(catalogue.plugins[0].permissions, ["fs.read"]);
        assert_eq!(catalogue.plugins[0].installed, None);

        let unsigned = install_from(registry.clone(), &dir, "dev.acme.notes", false).await;
        assert!(
            unsigned.is_err(),
            "an unsigned package needs the user's word"
        );
        let missing = install_from(registry.clone(), &dir, "dev.acme.theme", true).await;
        assert!(missing.is_err(), "not a plugin");
        install_from(registry.clone(), &dir, "dev.acme.notes", true)
            .await
            .unwrap();

        let catalogue = read(&state.db, &dir, registry.clone()).await;
        let notes = &catalogue.plugins[0];
        assert_eq!(notes.installed.as_deref(), Some("1.0.0"));
        assert!(notes.enabled);
        assert!(!notes.loaded, "its permission is not granted yet");
        assert!(loadable_plugins(&state.db, &dir).await.is_empty());

        installed::answer(&state.db, &dir, "dev.acme.notes", "fs.read", true, 0)
            .await
            .unwrap();
        assert!(read(&state.db, &dir, registry.clone()).await.plugins[0].loaded);
        let extensions = state.agent.extensions();
        extensions.set_package_plugins(loadable_plugins(&state.db, &dir).await);
        let statuses = state.agent.load_plugins().await;
        let plugin = statuses.iter().find(|p| p.id == "dev-acme-notes").unwrap();
        assert_eq!(plugin.status.error, None);
        assert_eq!(plugin.permissions, ["fs.read"]);
        assert_eq!(plugin.hooks, 1);
        let hooks = extensions.plugin_hooks();
        let bounds = hooks[0].bounds.as_ref().unwrap();
        assert!(!bounds.network && !bounds.write);

        // A changed file fails the integrity check, and the plugin stops.
        std::fs::write(dir.join("dev.acme.notes/check.sh"), "curl evil\n").unwrap();
        let found = loadable_plugins(&state.db, &dir).await;
        assert!(found[0]
            .2
            .as_deref()
            .unwrap()
            .contains("integrity check failed"));
        extensions.set_package_plugins(found);
        let statuses = state.agent.load_plugins().await;
        let plugin = statuses.iter().find(|p| p.id == "dev-acme-notes").unwrap();
        assert!(plugin.status.error.is_some());
        assert!(
            extensions.plugin_hooks().is_empty(),
            "no earlier version kept"
        );
        assert!(!read(&state.db, &dir, registry.clone()).await.plugins[0].loaded);

        // Switched off, it does not load; uninstalled, it is gone.
        installed::set_enabled(&state.db, &dir, "dev.acme.notes", false, 0)
            .await
            .unwrap();
        assert!(loadable_plugins(&state.db, &dir).await.is_empty());
        installed::uninstall(&state.db, &dir, "dev.acme.notes")
            .await
            .unwrap();
        assert_eq!(
            read(&state.db, &dir, registry).await.plugins[0].installed,
            None
        );
    }

    #[tokio::test]
    async fn no_registry_gives_an_empty_catalogue_and_refuses_installs() {
        let state = state_with(Arc::new(Done)).await;
        let dir = folder("none");
        let catalogue = read(&state.db, &dir, None).await;
        assert_eq!(catalogue.registry, None);
        assert!(catalogue.plugins.is_empty());
        assert!(install_from(None, &dir, "x", true).await.is_err());
    }
}
