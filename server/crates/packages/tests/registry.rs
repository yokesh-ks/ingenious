//! Reading a registry folder and the installed packages.

use std::path::{Path, PathBuf};

use packages::{installed, Index, Registry, RegistryError};
use serde_json::json;

/// A fresh, empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pkg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn manifest(id: &str, name: &str, version: &str, deps: serde_json::Value) -> String {
    json!({
        "name": name,
        "id": id,
        "version": version,
        "description": format!("{name} {version}"),
        "author": "Ingenious",
        "license": "Apache-2.0",
        "capabilities": ["ui"],
        "permissions": ["network"],
        "dependencies": deps,
        "entrypoints": { "main": "dist/index.js" },
        "compatibility": { "ingenious": ">=2.0.0, <3.0.0" },
        "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
    })
    .to_string()
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A registry with two packages: dot-matrix 1.0.0 and 1.2.0, and
/// agent-ui-core 2.0.0, which needs dot-matrix ^1.
pub fn fixture(name: &str) -> PathBuf {
    let root = folder(name);
    write(
        &root.join("index.json"),
        &json!({
            "format": 1,
            "packages": [
                {
                    "id": "dev.ingenious.dot-matrix",
                    "name": "@ingenious/dot-matrix",
                    "description": "Dot matrix loaders",
                    "versions": ["1.0.0", "1.2.0"]
                },
                {
                    "id": "dev.ingenious.agent-ui-core",
                    "name": "@ingenious/agent-ui-core",
                    "description": "Headless agent UI state",
                    "versions": ["2.0.0"]
                }
            ]
        })
        .to_string(),
    );
    for version in ["1.0.0", "1.2.0"] {
        write(
            &root.join(format!(
                "packages/dev.ingenious.dot-matrix/{version}/ingenious.package.json"
            )),
            &manifest(
                "dev.ingenious.dot-matrix",
                "@ingenious/dot-matrix",
                version,
                json!({}),
            ),
        );
    }
    write(
        &root.join("packages/dev.ingenious.agent-ui-core/2.0.0/ingenious.package.json"),
        &manifest(
            "dev.ingenious.agent-ui-core",
            "@ingenious/agent-ui-core",
            "2.0.0",
            json!({ "dev.ingenious.dot-matrix": "^1.0" }),
        ),
    );
    root
}

#[test]
fn search_matches_id_name_and_description_with_the_newest_version() {
    let registry = Registry::open(&fixture("search")).unwrap();
    let found = registry.search("DOT");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "dev.ingenious.dot-matrix");
    assert_eq!(found[0].latest.to_string(), "1.2.0");
    assert_eq!(found[0].description, "Dot matrix loaders");
    assert_eq!(
        registry.search("headless")[0].name,
        "@ingenious/agent-ui-core"
    );
    assert_eq!(registry.search("").len(), 2);
    assert!(registry.search("nothing like it").is_empty());
}

#[test]
fn info_reads_every_versions_manifest_newest_first() {
    let registry = Registry::open(&fixture("info")).unwrap();
    let info = registry.info("@ingenious/dot-matrix").unwrap();
    let versions: Vec<String> = info
        .versions
        .iter()
        .map(|m| m.version.to_string())
        .collect();
    assert_eq!(versions, ["1.2.0", "1.0.0"]);
    assert_eq!(info.versions[0].permissions, ["network"]);
    let core = registry.info("dev.ingenious.agent-ui-core").unwrap();
    assert_eq!(
        core.versions[0].dependencies["dev.ingenious.dot-matrix"].to_string(),
        "^1.0"
    );
    assert!(matches!(
        registry.info("dev.nobody.here"),
        Err(RegistryError::Unknown(_))
    ));
    // The resolver reads the same registry.
    assert_eq!(registry.releases("dev.ingenious.dot-matrix").len(), 2);
}

#[test]
fn a_manifest_that_is_not_the_version_listed_is_refused() {
    let root = fixture("mismatch");
    write(
        &root.join("packages/dev.ingenious.agent-ui-core/2.0.0/ingenious.package.json"),
        &manifest(
            "dev.ingenious.agent-ui-core",
            "@ingenious/agent-ui-core",
            "2.0.1",
            json!({}),
        ),
    );
    let registry = Registry::open(&root).unwrap();
    assert!(matches!(
        registry.info("dev.ingenious.agent-ui-core"),
        Err(RegistryError::Mismatch { .. })
    ));
}

#[test]
fn an_index_with_another_format_or_an_unsafe_id_is_refused() {
    let root = folder("format");
    write(
        &root.join("index.json"),
        r#"{ "format": 2, "packages": [] }"#,
    );
    assert!(matches!(
        Registry::open(&root),
        Err(RegistryError::Format { found: 2, .. })
    ));
    write(
        &root.join("index.json"),
        r#"{ "format": 1, "packages": [{ "id": "../x", "name": "x", "description": "", "versions": [] }] }"#,
    );
    assert!(matches!(
        Registry::open(&root),
        Err(RegistryError::Index { .. })
    ));
    assert!(matches!(
        Registry::open(&folder("empty")),
        Err(RegistryError::Read { .. })
    ));
}

#[test]
fn installed_packages_are_listed_by_id() {
    let dir = folder("installed");
    assert!(installed(&dir.join("missing")).unwrap().is_empty());
    write(
        &dir.join("b/ingenious.package.json"),
        &manifest("dev.ingenious.b", "@ingenious/b", "0.1.0", json!({})),
    );
    write(
        &dir.join("a/ingenious.package.json"),
        &manifest("dev.ingenious.a", "@ingenious/a", "1.0.0", json!({})),
    );
    std::fs::create_dir_all(dir.join("not-a-package")).unwrap();
    let ids: Vec<String> = installed(&dir).unwrap().into_iter().map(|m| m.id).collect();
    assert_eq!(ids, ["dev.ingenious.a", "dev.ingenious.b"]);
}
