//! Copying a package's source pattern into a project with `ingenious add`.

use std::path::{Path, PathBuf};

use packages::{add, AddError};
use serde_json::json;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pkg-add-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const COMPONENT: &str = "// SPDX-License-Identifier: Apache-2.0\n// Copyright 2026 Ingenious\n\npub fn DotMatrix() {}\n";
const TEST: &str = "#[test]\nfn draws() {}\n";

/// Installs `dev.ingenious.ai-elements` with a `dot-matrix` pattern: a
/// component with a licence header and its test without one.
fn install(dir: &Path) {
    let package = dir.join("dev.ingenious.ai-elements");
    let manifest = json!({
        "name": "@ingenious/ai-elements",
        "id": "dev.ingenious.ai-elements",
        "version": "1.4.0",
        "description": "Agent UI elements",
        "author": "Ingenious",
        "license": "Apache-2.0",
        "capabilities": ["ui"],
        "permissions": [],
        "dependencies": {},
        "entrypoints": { "main": "src/lib.rs" },
        "patterns": {
            "dot-matrix": ["src/dot_matrix.rs", "tests/dot_matrix.rs"],
            "broken": ["src/gone.rs"]
        },
        "compatibility": { "ingenious": ">=2.0.0, <3.0.0" },
        "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
    });
    write(
        &package.join("ingenious.package.json"),
        &manifest.to_string(),
    );
    write(&package.join("src/dot_matrix.rs"), COMPONENT);
    write(&package.join("tests/dot_matrix.rs"), TEST);
}

#[test]
fn a_pattern_copies_its_component_and_tests_with_their_licence() {
    let store = folder("store");
    let project = folder("project");
    install(&store);

    let added = add(&store, &project, "ai-elements/dot-matrix", false).unwrap();
    assert_eq!(added.id, "dev.ingenious.ai-elements");
    assert_eq!(added.version.to_string(), "1.4.0");
    assert_eq!(
        added.files,
        vec![
            PathBuf::from("src/dot_matrix.rs"),
            PathBuf::from("tests/dot_matrix.rs")
        ]
    );
    assert!(added.replaced.is_empty());
    // A file with a licence header is copied as it is.
    assert_eq!(
        std::fs::read_to_string(project.join("src/dot_matrix.rs")).unwrap(),
        COMPONENT
    );
    // One without gets a header naming the package's licence.
    let test = std::fs::read_to_string(project.join("tests/dot_matrix.rs")).unwrap();
    assert!(
        test.starts_with("// SPDX-License-Identifier: Apache-2.0\n"),
        "{test}"
    );
    assert!(test.contains("@ingenious/ai-elements 1.4.0"), "{test}");
    assert!(test.ends_with(TEST), "{test}");

    // The full name and the id name the same package.
    for spec in [
        "@ingenious/ai-elements/dot-matrix",
        "dev.ingenious.ai-elements/dot-matrix",
    ] {
        let other = folder("project-by-name");
        add(&store, &other, spec, false).unwrap();
    }
}

#[test]
fn existing_files_are_replaced_only_with_force() {
    let store = folder("force-store");
    let project = folder("force-project");
    install(&store);
    write(&project.join("src/dot_matrix.rs"), "// mine\n");

    match add(&store, &project, "ai-elements/dot-matrix", false) {
        Err(AddError::Exists(paths)) => {
            assert_eq!(paths, vec![PathBuf::from("src/dot_matrix.rs")])
        }
        other => panic!("{other:?}"),
    }
    // Nothing was written: the test file was not copied either.
    assert_eq!(
        std::fs::read_to_string(project.join("src/dot_matrix.rs")).unwrap(),
        "// mine\n"
    );
    assert!(!project.join("tests/dot_matrix.rs").exists());

    let added = add(&store, &project, "ai-elements/dot-matrix", true).unwrap();
    assert_eq!(added.replaced, vec![PathBuf::from("src/dot_matrix.rs")]);
    assert_eq!(
        std::fs::read_to_string(project.join("src/dot_matrix.rs")).unwrap(),
        COMPONENT
    );
}

#[test]
fn unknown_packages_patterns_and_missing_files_are_refused() {
    let store = folder("refuse-store");
    let project = folder("refuse-project");
    install(&store);

    let err = add(&store, &project, "ai-elements", false).unwrap_err();
    assert!(matches!(err, AddError::Spec(_)), "{err}");
    let err = add(&store, &project, "charts/bar", false).unwrap_err();
    assert!(matches!(err, AddError::NotInstalled(_)), "{err}");
    let err = add(&store, &project, "ai-elements/spinner", false).unwrap_err();
    assert!(
        err.to_string().contains("it offers broken, dot-matrix"),
        "{err}"
    );
    let err = add(&store, &project, "ai-elements/broken", false).unwrap_err();
    assert!(matches!(err, AddError::Missing { .. }), "{err}");
    assert!(std::fs::read_dir(&project).unwrap().next().is_none());
}

#[test]
fn a_file_already_there_unchanged_is_not_in_the_way() {
    let store = folder("same-store");
    let project = folder("same-project");
    install(&store);

    add(&store, &project, "ai-elements/dot-matrix", false).unwrap();
    // Adding it again, or a pattern that shares a file, needs no --force
    // while the files are as copied.
    let again = add(&store, &project, "ai-elements/dot-matrix", false).unwrap();
    assert!(again.replaced.is_empty());

    write(&project.join("src/dot_matrix.rs"), "// mine\n");
    let err = add(&store, &project, "ai-elements/dot-matrix", false).unwrap_err();
    assert!(matches!(err, AddError::Exists(_)), "{err}");
}

/// Copies the files of the package folder `from` into `to`.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy_tree(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

/// The ai-elements package in this repository (#446): every pattern it
/// lists can be copied into one project, one after another.
#[test]
fn the_ai_elements_package_copies_each_pattern_into_a_project() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/ai-elements");
    let store = folder("real-store");
    let project = folder("real-project");
    let package = store.join("dev.ingenious.ai-elements");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::copy(
        source.join("ingenious.package.json"),
        package.join("ingenious.package.json"),
    )
    .unwrap();
    copy_tree(&source.join("src"), &package.join("src"));

    let added = add(&store, &project, "ai-elements/dot-matrix", false).unwrap();
    assert_eq!(
        added.files,
        vec![
            PathBuf::from("src/dot_matrix.rs"),
            PathBuf::from("src/i18n.rs")
        ]
    );
    // The source has its licence line, so it is copied as it is.
    for file in ["src/dot_matrix.rs", "src/i18n.rs"] {
        assert_eq!(
            std::fs::read(project.join(file)).unwrap(),
            std::fs::read(source.join(file)).unwrap(),
            "{file}"
        );
    }

    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(source.join("ingenious.package.json")).unwrap(),
    )
    .unwrap();
    let patterns = manifest["patterns"].as_object().unwrap();
    assert!(patterns.len() > 10, "{patterns:?}");
    for name in patterns.keys() {
        let added = add(&store, &project, &format!("ai-elements/{name}"), false)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(added.replaced.is_empty(), "{name}");
        for file in &added.files {
            assert!(project.join(file).is_file(), "{name}: {}", file.display());
        }
    }
}
