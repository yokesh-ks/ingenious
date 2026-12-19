//! Installing, updating and removing packages from a fixture registry.

use std::path::{Path, PathBuf};

use std::sync::OnceLock;

use packages::{
    digest, generate_key, installed, public_key, sign, Change, InstallError, Lockfile, Registry,
    SignError, Store, Trust, TrustedKey, LOCK_FILE, SIGNATURE_FILE,
};
use semver::{Version, VersionReq};
use serde_json::json;

const CORE: &str = "dev.ingenious.agent-ui-core";
const DOTS: &str = "dev.ingenious.dot-matrix";

/// The publisher's key every fixture package is signed with.
fn key() -> &'static [u8] {
    static KEY: OnceLock<Vec<u8>> = OnceLock::new();
    KEY.get_or_init(generate_key)
}

/// A trust that knows the fixture publisher.
fn trust() -> Trust {
    Trust {
        keys: vec![TrustedKey {
            name: "Ingenious".into(),
            key: public_key(key()).unwrap(),
        }],
        allow_unsigned: false,
    }
}

fn store(dir: &Path) -> Store {
    Store::new(dir).with_trust(trust())
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pkg-install-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A gzipped tar holding `files`.
fn archive(files: &[(&str, &str)]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut builder = tar::Builder::new(gz);
    for (path, text) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, path, text.as_bytes())
            .unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

/// Publishes `id` `version` into the registry at `root` with `bytes` as its
/// archive, its manifest carrying the archive's integrity.
fn publish(root: &Path, id: &str, version: &str, deps: serde_json::Value, bytes: &[u8]) {
    let dir = root.join("packages").join(id).join(version);
    write(&dir.join("package.tar.gz"), bytes);
    let manifest = json!({
        "name": format!("@ingenious/{}", id.rsplit('.').next().unwrap()),
        "id": id,
        "version": version,
        "description": format!("{id} {version}"),
        "author": "Ingenious",
        "license": "Apache-2.0",
        "capabilities": ["ui"],
        "permissions": [],
        "dependencies": deps,
        "entrypoints": { "main": "dist/index.js" },
        "compatibility": { "ingenious": ">=2.0.0, <3.0.0" },
        "integrity": digest("sha256-", bytes).unwrap()
    });
    let text = manifest.to_string();
    write(&dir.join("ingenious.package.json"), text.as_bytes());
    let signature = sign(key(), text.as_bytes()).unwrap();
    write(
        &dir.join(SIGNATURE_FILE),
        serde_json::to_string(&signature).unwrap().as_bytes(),
    );
}

/// dot-matrix 1.0.0, 1.2.0 and 2.0.0; agent-ui-core 2.0.0 needing
/// dot-matrix ^1.
fn registry(name: &str) -> PathBuf {
    let root = folder(&format!("{name}-registry"));
    write(
        &root.join("index.json"),
        json!({
            "format": 1,
            "packages": [
                { "id": DOTS, "name": "@ingenious/dot-matrix", "description": "Loaders",
                  "versions": ["1.0.0", "1.2.0", "2.0.0"] },
                { "id": CORE, "name": "@ingenious/agent-ui-core", "description": "State",
                  "versions": ["2.0.0"] }
            ]
        })
        .to_string()
        .as_bytes(),
    );
    for version in ["1.0.0", "1.2.0", "2.0.0"] {
        let js = format!("export const version = '{version}';");
        publish(
            &root,
            DOTS,
            version,
            json!({}),
            &archive(&[("dist/index.js", &js)]),
        );
    }
    publish(
        &root,
        CORE,
        "2.0.0",
        json!({ DOTS: "^1" }),
        &archive(&[("dist/index.js", "export {};"), ("README.md", "core")]),
    );
    root
}

fn any() -> VersionReq {
    VersionReq::STAR
}

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn lock(store: &Store) -> Lockfile {
    store.lockfile().unwrap()
}

#[test]
fn install_verifies_unpacks_and_locks_with_dependencies() {
    let registry = Registry::open(&registry("ok")).unwrap();
    let dir = folder("ok-store");
    let store = store(&dir);

    let changes = store.install(&registry, CORE, &any()).unwrap();
    assert_eq!(
        changes,
        vec![
            Change::Added {
                id: CORE.into(),
                version: v("2.0.0")
            },
            Change::Added {
                id: DOTS.into(),
                version: v("1.2.0")
            },
        ]
    );
    assert_eq!(
        std::fs::read_to_string(dir.join(DOTS).join("dist/index.js")).unwrap(),
        "export const version = '1.2.0';"
    );
    assert!(dir.join(CORE).join("README.md").is_file());
    let ids: Vec<_> = installed(&dir).unwrap().into_iter().map(|m| m.id).collect();
    assert_eq!(ids, vec![CORE, DOTS]);
    let locked = lock(&store);
    assert_eq!(locked.get(DOTS).unwrap().version, v("1.2.0"));
    assert!(locked.get(CORE).unwrap().integrity.starts_with("sha256-"));
    assert!(dir.join(LOCK_FILE).is_file());

    // Installing again changes nothing.
    assert_eq!(store.install(&registry, CORE, &any()).unwrap(), vec![]);
}

#[test]
fn a_tampered_archive_is_refused_and_nothing_is_installed() {
    let root = registry("tampered");
    let archive = root
        .join("packages")
        .join(DOTS)
        .join("1.2.0/package.tar.gz");
    let mut bytes = std::fs::read(&archive).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    std::fs::write(&archive, bytes).unwrap();
    let registry = Registry::open(&root).unwrap();
    let dir = folder("tampered-store");
    let store = store(&dir);

    let error = store.install(&registry, CORE, &any()).unwrap_err();
    assert!(
        matches!(&error, InstallError::Integrity { id, .. } if id == DOTS),
        "{error}"
    );
    assert!(error
        .to_string()
        .contains("does not match its published integrity"));
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn an_archive_with_a_link_or_an_escaping_path_is_refused() {
    let root = registry("unsafe");
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    header.set_link_name("/etc/passwd").unwrap();
    header.set_path("dist/index.js").unwrap();
    header.set_cksum();
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut builder = tar::Builder::new(gz);
    builder.append(&header, std::io::empty()).unwrap();
    let link = builder.into_inner().unwrap().finish().unwrap();
    publish(&root, DOTS, "1.2.0", json!({}), &link);

    let mut header = tar::Header::new_old();
    let name = b"../escaped.txt";
    header.as_old_mut().name[..name.len()].copy_from_slice(name);
    header.set_size(2);
    header.set_mode(0o644);
    header.set_cksum();
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut builder = tar::Builder::new(gz);
    builder.append(&header, &b"hi"[..]).unwrap();
    let escaping = builder.into_inner().unwrap().finish().unwrap();
    publish(&root, DOTS, "1.0.0", json!({}), &escaping);

    let registry = Registry::open(&root).unwrap();
    let dir = folder("unsafe-store");
    let store = store(&dir);
    let error = store
        .install(&registry, DOTS, &VersionReq::parse("=1.2.0").unwrap())
        .unwrap_err();
    assert!(
        error.to_string().contains("link or special file"),
        "{error}"
    );
    let error = store
        .install(&registry, DOTS, &VersionReq::parse("=1.0.0").unwrap())
        .unwrap_err();
    assert!(
        error.to_string().contains("not a plain relative path"),
        "{error}"
    );
    assert!(!dir.parent().unwrap().join("escaped.txt").exists());
    assert!(installed(&dir).unwrap().is_empty());
    assert!(lock(&store).packages.is_empty());
}

#[test]
fn update_picks_the_newest_compatible_version() {
    let registry = Registry::open(&registry("update")).unwrap();
    let store = store(&folder("update-store"));
    store
        .install(&registry, DOTS, &VersionReq::parse("=1.0.0").unwrap())
        .unwrap();

    let changes = store.update(&registry, Some(DOTS)).unwrap();
    assert_eq!(
        changes,
        vec![Change::Updated {
            id: DOTS.into(),
            from: v("1.0.0"),
            to: v("1.2.0")
        }]
    );
    assert_eq!(lock(&store).get(DOTS).unwrap().version, v("1.2.0"));
    // 2.0.0 is not compatible with 1.x, so nothing more moves.
    assert_eq!(store.update(&registry, None).unwrap(), vec![]);
    assert!(matches!(
        store.update(&registry, Some(CORE)),
        Err(InstallError::NotInstalled(_))
    ));
}

#[test]
fn remove_deletes_the_package_and_its_lock_entry_unless_needed() {
    let registry = Registry::open(&registry("remove")).unwrap();
    let dir = folder("remove-store");
    let store = store(&dir);
    store.install(&registry, CORE, &any()).unwrap();

    let error = store.remove(DOTS).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("`{DOTS}` is still needed by {CORE}")
    );

    assert_eq!(
        store.remove(CORE).unwrap(),
        vec![Change::Removed {
            id: CORE.into(),
            version: v("2.0.0")
        }]
    );
    assert!(!dir.join(CORE).exists());
    assert!(lock(&store).get(CORE).is_none());
    store.remove(DOTS).unwrap();
    assert!(lock(&store).packages.is_empty());
    assert!(matches!(
        store.remove(DOTS),
        Err(InstallError::NotInstalled(_))
    ));
}

#[test]
fn verify_reports_the_signer_and_checks_every_file() {
    let registry = Registry::open(&registry("verify")).unwrap();
    let dir = folder("verify-store");
    let store = store(&dir);
    store.install(&registry, CORE, &any()).unwrap();

    let verified = store.verify(CORE).unwrap();
    assert_eq!(verified.version, v("2.0.0"));
    assert_eq!(verified.signer.unwrap().name, "Ingenious");
    assert_eq!(verified.files, 2);

    std::fs::write(dir.join(CORE).join("README.md"), "changed").unwrap();
    let error = store.verify(CORE).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!(
            "`{CORE}` has changed since it was installed: `README.md` differs from the archive"
        )
    );
    std::fs::write(dir.join(CORE).join("README.md"), "core").unwrap();
    std::fs::write(dir.join(CORE).join("dist/extra.js"), "x").unwrap();
    assert!(store
        .verify(CORE)
        .unwrap_err()
        .to_string()
        .contains("`dist/extra.js` was added after install"));
    assert!(matches!(
        store.verify("dev.ingenious.none"),
        Err(InstallError::NotInstalled(_))
    ));
}

#[test]
fn an_unknown_signer_needs_explicit_trust() {
    let registry = Registry::open(&registry("unknown")).unwrap();
    let store = Store::new(&folder("unknown-store"));
    let error = store.install(&registry, DOTS, &any()).unwrap_err();
    let key = public_key(key()).unwrap();
    assert!(
        matches!(&error, InstallError::UnknownSigner { key: k, .. } if *k == key),
        "{error}"
    );
    assert!(error
        .to_string()
        .contains(&format!("ingenious trust {key} --name <publisher>")));
}

#[test]
fn a_manifest_changed_after_signing_is_refused() {
    let root = registry("resigned");
    let path = root
        .join("packages")
        .join(DOTS)
        .join("2.0.0/ingenious.package.json");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        text.replace("\"permissions\":[]", "\"permissions\":[\"network\"]"),
    )
    .unwrap();
    let registry = Registry::open(&root).unwrap();
    let error = store(&folder("resigned-store"))
        .install(&registry, DOTS, &any())
        .unwrap_err();
    assert!(
        matches!(
            &error,
            InstallError::Signature {
                error: SignError::Mismatch(_),
                ..
            }
        ),
        "{error}"
    );
}

#[test]
fn unsigned_packages_install_only_when_allowed() {
    let root = registry("unsigned");
    std::fs::remove_file(
        root.join("packages")
            .join(DOTS)
            .join("2.0.0")
            .join(SIGNATURE_FILE),
    )
    .unwrap();
    let registry = Registry::open(&root).unwrap();
    let dir = folder("unsigned-store");
    let error = store(&dir).install(&registry, DOTS, &any()).unwrap_err();
    assert!(matches!(error, InstallError::Unsigned { .. }), "{error}");
    assert!(error.to_string().contains("--allow-unsigned"));

    let loose = Store::new(&dir).with_trust(Trust {
        allow_unsigned: true,
        ..trust()
    });
    loose.install(&registry, DOTS, &any()).unwrap();
    assert_eq!(loose.verify(DOTS).unwrap().signer, None);
}

#[test]
fn trusted_keys_are_kept_in_the_data_folder() {
    let data = folder("trust-data");
    assert!(packages::load_trusted(&data).unwrap().is_empty());
    let key = public_key(key()).unwrap();
    packages::add_trusted(&data, "Ingenious", &key).unwrap();
    packages::add_trusted(&data, "Ingenious team", &key).unwrap();
    let keys = packages::load_trusted(&data).unwrap();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].name, "Ingenious team");
    assert!(matches!(
        packages::add_trusted(&data, "x", "not-a-key"),
        Err(SignError::Key(_))
    ));
}
