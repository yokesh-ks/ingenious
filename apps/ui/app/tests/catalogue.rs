//! The views and the shared catalogue agree (Issue #621, ADR 0026): every
//! key the Dioxus app looks up is in `locales/en.json`, and every key in
//! the catalogue is used by the Dioxus app or the React app it replaces.
//! The same rules as `apps/web/scripts/check-i18n.mjs`.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

const PLURALS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn english() -> BTreeSet<String> {
    let text = fs::read_to_string(root().join("locales/en.json")).unwrap();
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text).unwrap();
    map.keys().cloned().collect()
}

/// The source files under `dir` with one of `extensions`, leaving out
/// tests, stories and generated demos.
fn sources(dir: &Path, extensions: &[&str], out: &mut Vec<(PathBuf, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if ![
                "__tests__",
                "node_modules",
                "stories",
                "test",
                "tests",
                "target",
            ]
            .contains(&name.as_str())
            {
                sources(&path, extensions, out);
            }
        } else if extensions.iter().any(|ext| name.ends_with(ext))
            && !name.contains(".test.")
            && !name.contains(".stories.")
            && !name.ends_with(".d.ts")
            && name != "gallery_demos.rs"
        {
            out.push((path.clone(), fs::read_to_string(&path).unwrap()));
        }
    }
}

/// Every quoted literal shaped like a catalogue key: a lower-case word,
/// then dotted parts.
fn key_literals(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let quote = bytes[i];
        if matches!(quote, b'"' | b'\'' | b'`')
            && let Some(len) = text[i + 1..].find([quote as char, '\n'])
        {
            let inner = &text[i + 1..i + 1 + len];
            if text[i + 1 + len..].starts_with(quote as char) && is_key(inner) {
                out.push(inner.to_owned());
                i += len + 2;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn is_key(text: &str) -> bool {
    let mut parts = text.split('.');
    let first = parts.next().unwrap_or("");
    let rest: Vec<_> = parts.collect();
    first.starts_with(|c: char| c.is_ascii_lowercase())
        && first.chars().all(|c| c.is_ascii_alphanumeric())
        && !rest.is_empty()
        && rest
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// The Dioxus calls that look text up: `t("key")`, `tf("key", ..)` and
/// the counted `tn("key", ..)`, with the key each needs in the catalogue.
fn lookups(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (call, counted) in [("t(\"", false), ("tf(\"", false), ("tn(\"", true)] {
        for (at, _) in text.match_indices(call) {
            let before = text[..at].chars().last();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let rest = &text[at + call.len()..];
            if let Some(end) = rest.find('"') {
                let key = &rest[..end];
                out.push(if counted {
                    format!("{key}.other")
                } else {
                    key.to_owned()
                });
            }
        }
    }
    out
}

#[test]
fn every_key_the_app_looks_up_is_in_the_catalogue() {
    let english = english();
    let namespaces: BTreeSet<_> = english
        .iter()
        .filter_map(|key| key.split('.').next())
        .collect();
    let mut files = Vec::new();
    sources(&root().join("apps/ui/app/src"), &[".rs"], &mut files);
    let mut missing = Vec::new();
    for (path, text) in &files {
        let keys = lookups(text).into_iter().chain(
            key_literals(text)
                .into_iter()
                .filter(|key| namespaces.contains(key.split('.').next().unwrap())),
        );
        for key in keys {
            if !english.contains(&key) {
                missing.push(format!("{}: {key}", path.display()));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "not in locales/en.json:\n{}",
        missing.join("\n")
    );
}

#[test]
fn every_key_in_the_catalogue_is_used() {
    let mut files = Vec::new();
    sources(&root().join("apps/ui/app/src"), &[".rs"], &mut files);
    sources(&root().join("apps/web/src"), &[".ts", ".tsx"], &mut files);
    let used: BTreeSet<String> = files
        .iter()
        .flat_map(|(_, text)| key_literals(text))
        .collect();
    let unused: Vec<_> = english()
        .into_iter()
        .filter(|key| {
            let base = PLURALS
                .iter()
                .find_map(|form| key.strip_suffix(&format!(".{form}")))
                .unwrap_or(key);
            !used.contains(key) && !used.contains(base)
        })
        .collect();
    assert!(
        unused.is_empty(),
        "unused keys in locales/en.json:\n{}",
        unused.join("\n")
    );
}

#[test]
fn keys_are_found_in_calls_and_tables() {
    assert_eq!(
        lookups(r#"t("a.b") + tn("c.d", 2, &[]) + at("x.y")"#),
        ["a.b", "c.d.other"]
    );
    assert_eq!(
        key_literals(r#"x = "layout.section.work"; y = "app.rs.x"; z = "A.b""#),
        ["layout.section.work", "app.rs.x"]
    );
}
