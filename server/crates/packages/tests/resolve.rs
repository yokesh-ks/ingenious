use std::collections::BTreeMap;

use packages::resolve::check_unchanged;
use packages::{resolve, LockError, LockedPackage, Lockfile, MemoryIndex, Release, ResolveError};
use semver::{Version, VersionReq};

fn release(version: &str, deps: &[(&str, &str)]) -> Release {
    Release {
        version: Version::parse(version).unwrap(),
        integrity: format!("sha256-{version}"),
        dependencies: deps
            .iter()
            .map(|(id, req)| (id.to_string(), VersionReq::parse(req).unwrap()))
            .collect(),
    }
}

fn wants(deps: &[(&str, &str)]) -> BTreeMap<String, VersionReq> {
    deps.iter()
        .map(|(id, req)| (id.to_string(), VersionReq::parse(req).unwrap()))
        .collect()
}

fn versions(lock: &Lockfile) -> Vec<(String, String)> {
    lock.packages
        .iter()
        .map(|p| (p.id.clone(), p.version.to_string()))
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn picks_the_highest_version_each_range_allows() {
    let mut index = MemoryIndex::default();
    for v in ["1.0.0", "1.4.2", "2.0.0"] {
        index.publish("a", release(v, &[]));
    }
    let lock = resolve(&wants(&[("a", "^1.0")]), &index, None).unwrap();
    assert_eq!(versions(&lock), pairs(&[("a", "1.4.2")]));
    assert_eq!(lock.packages[0].integrity, "sha256-1.4.2");
}

#[test]
fn resolves_dependencies_of_dependencies() {
    let mut index = MemoryIndex::default();
    index.publish("a", release("1.0.0", &[("b", "^2")]));
    index.publish("b", release("2.1.0", &[("c", "~0.3")]));
    index.publish("b", release("3.0.0", &[]));
    index.publish("c", release("0.3.9", &[]));
    index.publish("c", release("0.4.0", &[]));
    let lock = resolve(&wants(&[("a", "1")]), &index, None).unwrap();
    assert_eq!(
        versions(&lock),
        pairs(&[("a", "1.0.0"), ("b", "2.1.0"), ("c", "0.3.9")])
    );
}

#[test]
fn shared_dependencies_meet_every_range() {
    let mut index = MemoryIndex::default();
    index.publish("a", release("1.0.0", &[("c", ">=1.2")]));
    index.publish("b", release("1.0.0", &[("c", "<1.5")]));
    for v in ["1.1.0", "1.3.0", "1.6.0"] {
        index.publish("c", release(v, &[]));
    }
    let lock = resolve(&wants(&[("a", "1"), ("b", "1")]), &index, None).unwrap();
    assert_eq!(lock.get("c").unwrap().version.to_string(), "1.3.0");
}

#[test]
fn a_later_range_moves_an_earlier_pick_and_drops_what_it_needed() {
    let mut index = MemoryIndex::default();
    index.publish("a", release("1.0.0", &[]));
    index.publish("a", release("2.0.0", &[("old", "1")]));
    index.publish("old", release("1.0.0", &[]));
    index.publish("z", release("1.0.0", &[("a", "<2")]));
    let lock = resolve(&wants(&[("a", "*"), ("z", "1")]), &index, None).unwrap();
    assert_eq!(versions(&lock), pairs(&[("a", "1.0.0"), ("z", "1.0.0")]));
}

#[test]
fn a_conflict_names_every_range_and_who_asked() {
    let mut index = MemoryIndex::default();
    index.publish("a", release("1.0.0", &[("c", "^1")]));
    index.publish("b", release("1.0.0", &[("c", "^2")]));
    index.publish("c", release("1.0.0", &[]));
    index.publish("c", release("2.0.0", &[]));
    let err = resolve(&wants(&[("a", "1"), ("b", "1")]), &index, None).unwrap_err();
    let ResolveError::Conflict { id, wanted } = &err else {
        panic!("expected a conflict, got {err:?}");
    };
    assert_eq!(id, "c");
    let text = err.to_string();
    assert!(
        text.contains("no version of `c` meets every range"),
        "{text}"
    );
    assert!(text.contains("a 1.0.0 needs ^1"), "{text}");
    assert!(text.contains("b 1.0.0 needs ^2"), "{text}");
    assert_eq!(wanted.len(), 2);
}

#[test]
fn an_unknown_package_is_an_error() {
    let index = MemoryIndex::default();
    let err = resolve(&wants(&[("ghost", "1")]), &index, None).unwrap_err();
    assert_eq!(
        err.to_string(),
        "no package `ghost` is published (needed by this package)"
    );
}

#[test]
fn a_range_nothing_meets_is_a_conflict() {
    let mut index = MemoryIndex::default();
    index.publish("a", release("1.0.0", &[]));
    let err = resolve(&wants(&[("a", "^3")]), &index, None).unwrap_err();
    assert!(matches!(err, ResolveError::Conflict { .. }));
}

#[test]
fn a_published_version_cannot_change_its_integrity() {
    let mut index = MemoryIndex::default();
    index.publish("a", release("1.0.0", &[]));
    let first = resolve(&wants(&[("a", "1")]), &index, None).unwrap();

    let mut changed = MemoryIndex::default();
    changed.publish(
        "a",
        Release {
            integrity: "sha256-other".into(),
            ..release("1.0.0", &[])
        },
    );
    let err = resolve(&wants(&[("a", "1")]), &changed, Some(&first)).unwrap_err();
    assert_eq!(
        err,
        ResolveError::Changed {
            id: "a".into(),
            version: Version::new(1, 0, 0),
            locked: "sha256-1.0.0".into(),
            found: "sha256-other".into(),
        }
    );

    // A newer version is a new release, not a change.
    index.publish("a", release("1.1.0", &[]));
    let next = resolve(&wants(&[("a", "1")]), &index, Some(&first)).unwrap();
    assert_eq!(next.get("a").unwrap().version, Version::new(1, 1, 0));
}

#[test]
fn check_unchanged_allows_a_new_package() {
    let package = LockedPackage {
        id: "new".into(),
        version: Version::new(1, 0, 0),
        integrity: "sha256-x".into(),
    };
    assert!(check_unchanged(&Lockfile::default(), &package).is_ok());
}

#[test]
fn the_lockfile_round_trips_sorted_by_id() {
    let lock = Lockfile {
        packages: vec![
            LockedPackage {
                id: "zeta".into(),
                version: Version::new(2, 0, 1),
                integrity: "sha256-z".into(),
            },
            LockedPackage {
                id: "alpha".into(),
                version: Version::parse("1.0.0-beta.1").unwrap(),
                integrity: "sha256-a".into(),
            },
        ],
    };
    let text = lock.to_text();
    assert!(text.starts_with("{\n  \"lockfileVersion\": 1,"), "{text}");
    assert!(text.find("alpha").unwrap() < text.find("zeta").unwrap());
    let back = Lockfile::parse(&text).unwrap();
    assert_eq!(back.packages[0].id, "alpha");
    assert_eq!(back.to_text(), text);
}

#[test]
fn the_lockfile_refuses_bad_files() {
    assert!(matches!(
        Lockfile::parse("nope"),
        Err(LockError::Invalid(_))
    ));
    assert_eq!(
        Lockfile::parse(r#"{"lockfileVersion": 9, "packages": []}"#),
        Err(LockError::Format(9))
    );
    let twice = r#"{"lockfileVersion": 1, "packages": [
        {"id": "a", "version": "1.0.0", "integrity": "x"},
        {"id": "a", "version": "1.1.0", "integrity": "y"}]}"#;
    assert_eq!(
        Lockfile::parse(twice),
        Err(LockError::Duplicate("a".into()))
    );
}
