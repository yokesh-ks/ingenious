//! Scaffolding, linting and publishing packages.

use std::path::{Path, PathBuf};

use packages::{
    generate_key, init, lint, public_key, publish, AuthorError, Registry, Store, Trust, TrustedKey,
    CAPABILITIES, MANIFEST_FILE, SIGNATURE_FILE,
};
use semver::VersionReq;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pkg-author-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn set_version(dir: &Path, version: &str) {
    let path = dir.join(MANIFEST_FILE);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("\"0.1.0\"", &format!("\"{version}\""))).unwrap();
}

#[test]
fn init_writes_a_valid_package_for_every_type() {
    for kind in CAPABILITIES {
        let dir = folder(&format!("init-{kind}")).join("pkg");
        init(&dir, "@me/hello", kind, None, "Ana").unwrap();
        assert_eq!(lint(&dir), Vec::<String>::new(), "{kind}");
        let manifest = std::fs::read_to_string(dir.join(MANIFEST_FILE)).unwrap();
        assert!(manifest.contains("\"local.hello\""), "{manifest}");
    }
    let dir = folder("init-skill-file").join("pkg");
    init(&dir, "hello", "skill", Some("dev.ana.hello"), "Ana").unwrap();
    let skill = std::fs::read_to_string(dir.join("SKILL.md")).unwrap();
    assert!(skill.starts_with("---\nname: hello\n"));
}

#[test]
fn init_refuses_a_bad_type_name_or_a_used_folder() {
    let dir = folder("init-bad");
    assert!(matches!(
        init(&dir.join("a"), "hello", "widget", None, "Ana"),
        Err(AuthorError::Kind(_))
    ));
    let error = init(&dir.join("b"), "Hello World", "tool", None, "Ana").unwrap_err();
    assert!(error.to_string().contains("name:"), "{error}");
    assert!(!dir.join("b").exists());
    std::fs::write(dir.join("taken.txt"), "x").unwrap();
    assert!(matches!(
        init(&dir, "hello", "tool", None, "Ana"),
        Err(AuthorError::Exists(_))
    ));
}

#[test]
fn lint_reports_manifest_and_layout_problems() {
    let dir = folder("lint").join("pkg");
    init(&dir, "hello", "tool", None, "Ana").unwrap();
    std::fs::remove_file(dir.join("src/lib.rs")).unwrap();
    let path = dir.join(MANIFEST_FILE);
    let text = std::fs::read_to_string(&path).unwrap();
    let mut manifest: serde_json::Value = serde_json::from_str(&text).unwrap();
    manifest["license"] = "".into();
    manifest["patterns"] = serde_json::json!({ "hello": ["src/hello.rs"] });
    std::fs::write(&path, manifest.to_string()).unwrap();
    let problems = lint(&dir);
    assert!(
        problems.iter().any(|p| p.contains("license")),
        "{problems:?}"
    );
    assert!(
        problems.contains(&"entrypoints.main: `src/lib.rs` does not exist".to_owned()),
        "{problems:?}"
    );
    assert!(
        problems.contains(&"patterns.hello: `src/hello.rs` does not exist".to_owned()),
        "{problems:?}"
    );
    std::fs::write(&path, "not json").unwrap();
    assert!(lint(&dir)[0].contains("not valid JSON"));
    assert_eq!(
        lint(&folder("lint-empty")),
        vec![format!("{MANIFEST_FILE} is missing")]
    );
}

#[test]
fn publish_writes_the_archive_signature_and_index_and_installs() {
    let dir = folder("publish").join("pkg");
    init(&dir, "@me/hello", "skill", Some("dev.ana.hello"), "Ana").unwrap();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".git/HEAD"), "ref").unwrap();
    let registry = folder("publish-registry");
    let key = generate_key();

    let published = publish(&dir, &registry, Some(&key)).unwrap();
    assert_eq!(published.id, "dev.ana.hello");
    assert!(published.signed);
    assert_eq!(published.files, 2);
    let version = registry.join("packages/dev.ana.hello/0.1.0");
    assert!(version.join("package.tar.gz").is_file());
    assert!(version.join(SIGNATURE_FILE).is_file());
    let manifest = std::fs::read_to_string(version.join(MANIFEST_FILE)).unwrap();
    assert!(manifest.contains(&published.integrity));

    // The same files give the same archive.
    let again = publish(&dir, &folder("publish-registry-2"), None).unwrap();
    assert_eq!(again.integrity, published.integrity);
    assert!(!again.signed);

    // A published version is never overwritten.
    assert!(matches!(
        publish(&dir, &registry, Some(&key)),
        Err(AuthorError::Published { .. })
    ));

    set_version(&dir, "0.2.0");
    publish(&dir, &registry, Some(&key)).unwrap();
    let index = std::fs::read_to_string(registry.join("index.json")).unwrap();
    assert!(index.contains("\"0.1.0\",\n        \"0.2.0\""), "{index}");

    let opened = Registry::open(&registry).unwrap();
    let installed = folder("publish-installed");
    let store = Store::new(&installed).with_trust(Trust {
        keys: vec![TrustedKey {
            name: "Ana".into(),
            key: public_key(&key).unwrap(),
        }],
        allow_unsigned: false,
    });
    store
        .install(&opened, "dev.ana.hello", &VersionReq::STAR)
        .unwrap();
    let verified = store.verify("dev.ana.hello").unwrap();
    assert_eq!(verified.version.to_string(), "0.2.0");
    assert_eq!(verified.files, 2);
    assert!(!installed.join("dev.ana.hello/.git").exists());
}

#[test]
fn publish_refuses_a_package_with_problems() {
    let dir = folder("publish-bad").join("pkg");
    init(&dir, "hello", "tool", None, "Ana").unwrap();
    std::fs::remove_file(dir.join("src/lib.rs")).unwrap();
    let registry = folder("publish-bad-registry");
    let error = publish(&dir, &registry, None).unwrap_err();
    assert!(error.to_string().contains("does not exist"), "{error}");
    assert!(!registry.join("index.json").exists());
}
