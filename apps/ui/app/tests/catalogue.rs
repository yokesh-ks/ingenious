//! The views and the shared catalogue agree (Issue #621, ADR 0026): every
//! key the Dioxus app looks up is in `locales/en.json`, and every key in
//! the catalogue is used by the Dioxus app or the React app it replaces.
//! Every translation keeps the English placeholders, and no view writes
//! words in place of a key (Issue #643). The Chrome extension's keys are
//! checked here too (Issue #654), and so are the Android app's, which it
//! names as `R.string.android_…` resources (Issue #653). The same rules as
//! `apps/web/scripts/check-i18n.mjs`, plus the hard-coded text check.
//!
//! A view literal that must stay as written (a product name, a tool for
//! developers) is marked with a `// i18n: not translatable` comment on the
//! line above, or for a whole file with `//! i18n: not translatable`.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

const PLURALS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

type Catalogue = serde_json::Map<String, serde_json::Value>;

fn catalogue(id: &str) -> Catalogue {
    let text = fs::read_to_string(root().join(format!("locales/{id}.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn english() -> BTreeSet<String> {
    catalogue("en").keys().cloned().collect()
}

/// The ids of the translations in `locales/`, English left out.
fn translations() -> Vec<String> {
    fs::read_dir(root().join("locales"))
        .unwrap()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let id = name.strip_suffix(".json")?;
            (!id.contains('.') && id != "glossary" && id != "en").then(|| id.to_owned())
        })
        .collect()
}

/// A message's placeholders and marked parts, sorted: `{name}`, `<b>`.
fn marks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (open, close) in [('{', '}'), ('<', '>')] {
        let mut rest = text;
        while let Some(start) = rest.find(open) {
            let Some(len) = rest[start..].find(close) else {
                break;
            };
            let inner = &rest[start + 1..start + len];
            if !inner.is_empty()
                && inner
                    .trim_start_matches('/')
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_')
            {
                out.push(rest[start..=start + len].to_owned());
            }
            rest = &rest[start + len + 1..];
        }
    }
    out.sort();
    out
}

/// Attributes a person reads or hears, whose values must come from the
/// catalogue.
const READ_ATTRIBUTES: [&str; 6] = [
    "title",
    "alt",
    "placeholder",
    "label",
    "aria-label",
    "aria-description",
];

/// The words written in place inside `rsx!` in `text`: text nodes and
/// read attributes, with their line numbers.
fn hard_coded(text: &str) -> Vec<(usize, String)> {
    if text.contains("//! i18n: not translatable") {
        return Vec::new();
    }
    let text = text.split("#[cfg(test)]").next().unwrap_or(text);
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("rsx!") {
        let start = from + at;
        let Some(open) = text[start..].find('{') else {
            break;
        };
        let end = scan_rsx(text, start + open, &mut out);
        from = end.max(start + 4);
    }
    out
}

/// Scan the `rsx!` body opening at `open`; returns where it closes.
fn scan_rsx(text: &str, open: usize, out: &mut Vec<(usize, String)>) -> usize {
    let bytes = text.as_bytes();
    let line_of = |at: usize| text[..at].matches('\n').count() + 1;
    let mut depth = 0usize;
    let mut parens = 0usize;
    let mut attribute: Option<(String, usize)> = None;
    let mut exempt_line = 0;
    let mut i = open;
    while i < bytes.len() {
        let c = bytes[i] as char;
        match c {
            '/' if bytes.get(i + 1) == Some(&b'/') => {
                let end = text[i..].find('\n').map_or(text.len(), |n| i + n);
                if text[i..end].contains("i18n: not translatable") {
                    exempt_line = line_of(i) + 1;
                }
                i = end;
                continue;
            }
            '"' => {
                let mut j = i + 1;
                while j < bytes.len() && bytes[j] != b'"' {
                    j += if bytes[j] == b'\\' { 2 } else { 1 };
                }
                let literal = &text[i + 1..j.min(text.len())];
                let after = text[j + 1..].trim_start();
                if after.starts_with(':') && !after.starts_with("::") && parens == 0 {
                    attribute = Some((literal.to_owned(), depth));
                } else {
                    let read = match &attribute {
                        Some((name, _)) => parens == 0 && READ_ATTRIBUTES.contains(&name.as_str()),
                        None => parens == 0,
                    };
                    if read && has_words(literal) && line_of(i) != exempt_line {
                        out.push((line_of(i), literal.to_owned()));
                    }
                }
                i = j + 1;
                continue;
            }
            '{' => depth += 1,
            '}' => {
                if attribute.as_ref().is_some_and(|(_, d)| *d == depth) {
                    attribute = None;
                }
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            '(' | '[' => parens += 1,
            ')' | ']' => parens = parens.saturating_sub(1),
            ',' if parens == 0 && attribute.as_ref().is_some_and(|(_, d)| *d == depth) => {
                attribute = None;
            }
            c if c.is_alphabetic() || c == '_' => {
                let mut j = i;
                while j < bytes.len()
                    && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_' || bytes[j] == b'#')
                {
                    j += 1;
                }
                let after = text[j..].trim_start();
                if parens == 0 && after.starts_with(':') && !after.starts_with("::") {
                    let name = text[i..j].trim_start_matches("r#").replace('_', "-");
                    attribute = Some((name, depth));
                }
                i = j.max(i + 1);
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    text.len()
}

/// Whether a literal has words once its `{placeholders}` are taken out.
fn has_words(literal: &str) -> bool {
    let mut depth = 0;
    literal.chars().any(|c| {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => return depth == 0 && c.is_alphabetic(),
        }
        false
    })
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

/// The Android app's lookups: `R.string.android_pair_title` names the key
/// `android.pair.title`, and `R.plurals.android_inbox_unread` the counted
/// `android.inbox.unread` (apps/android/tools/strings.mjs).
fn android_lookups(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (prefix, counted) in [("R.string.android_", false), ("R.plurals.android_", true)] {
        for (at, _) in text.match_indices(prefix) {
            let rest = &text[at + prefix.len() - "android_".len()..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            let key = name.replace('_', ".");
            out.push(if counted { format!("{key}.other") } else { key });
        }
    }
    out
}

/// The Android app's Kotlin sources.
fn android_sources() -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    sources(
        &root().join("apps/android/app/src/main"),
        &[".kt"],
        &mut files,
    );
    files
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
    sources(&root().join("packages/agent-ui/src"), &[".rs"], &mut files);
    sources(
        &root().join("packages/ai-elements/src"),
        &[".rs"],
        &mut files,
    );
    sources(
        &root().join("packages/agent-bridge/src"),
        &[".rs"],
        &mut files,
    );
    // The Chrome extension's strings come from the same catalogue (#654).
    sources(
        &root().join("apps/extension/src"),
        &[".ts", ".html"],
        &mut files,
    );
    // The manifest's strings, which it names as __MSG_…__.
    let manifest_keys = root().join("apps/extension/tools/locales.ts");
    files.push((
        manifest_keys.clone(),
        fs::read_to_string(&manifest_keys).unwrap(),
    ));
    let mut missing = Vec::new();
    for (path, text) in &files {
        let keys = lookups(text).into_iter().chain(
            key_literals(text)
                .into_iter()
                .filter(|key| namespaces.contains(key.split('.').next().unwrap())),
        );
        for key in keys {
            // A counted key's base names its `.one`/`.other` forms.
            if !english.contains(&key) && !english.contains(&format!("{key}.other")) {
                missing.push(format!("{}: {key}", path.display()));
            }
        }
    }
    for (path, text) in android_sources() {
        for key in android_lookups(&text) {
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
    sources(&root().join("packages/agent-ui/src"), &[".rs"], &mut files);
    sources(
        &root().join("packages/ai-elements/src"),
        &[".rs"],
        &mut files,
    );
    sources(
        &root().join("packages/agent-bridge/src"),
        &[".rs"],
        &mut files,
    );
    // The Chrome extension's strings come from the same catalogue (#654).
    sources(
        &root().join("apps/extension/src"),
        &[".ts", ".html"],
        &mut files,
    );
    // The manifest's strings, which it names as __MSG_…__.
    let manifest_keys = root().join("apps/extension/tools/locales.ts");
    files.push((
        manifest_keys.clone(),
        fs::read_to_string(&manifest_keys).unwrap(),
    ));
    sources(&root().join("apps/web/src"), &[".ts", ".tsx"], &mut files);
    let mut used: BTreeSet<String> = files
        .iter()
        .flat_map(|(_, text)| key_literals(text))
        .collect();
    // The Android app's resources (#653); a counted key's base covers its
    // forms.
    for (_, text) in android_sources() {
        for key in android_lookups(&text) {
            used.insert(key.strip_suffix(".other").unwrap_or(&key).to_owned());
            used.insert(key);
        }
    }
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
fn translations_keep_the_english_placeholders() {
    let english = catalogue("en");
    let mut wrong = Vec::new();
    for id in translations() {
        for (key, text) in catalogue(&id) {
            let (Some(text), Some(source)) =
                (text.as_str(), english.get(&key).and_then(|v| v.as_str()))
            else {
                continue;
            };
            if marks(text) != marks(source) {
                wrong.push(format!("{id}.json: {key}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "placeholders differ from English:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn views_write_no_words_in_place() {
    let mut files = Vec::new();
    sources(&root().join("apps/ui/app/src"), &[".rs"], &mut files);
    sources(&root().join("packages/agent-ui/src"), &[".rs"], &mut files);
    sources(
        &root().join("packages/ai-elements/src"),
        &[".rs"],
        &mut files,
    );
    sources(
        &root().join("packages/agent-bridge/src"),
        &[".rs"],
        &mut files,
    );
    let mut found = Vec::new();
    for (path, text) in &files {
        for (line, literal) in hard_coded(text) {
            found.push(format!("{}:{line}: {literal:?}", path.display()));
        }
    }
    assert!(
        found.is_empty(),
        "text written in place; look it up with t(\"key\") or mark it `// i18n: not translatable`:\n{}",
        found.join("\n")
    );
}

/// Places that write a number or a date the English way instead of with
/// the language's own formats.
fn english_formatting(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let rounded = line.match_indices(":.").any(|(at, _)| {
            let before = &line[..at];
            before.rfind('{').is_some_and(|open| {
                before[open + 1..]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
        });
        if rounded
            || line.contains(".format(\"%")
            || line.contains("chrono::")
            || line.contains("jiff::")
        {
            found.push((index + 1, line.trim().to_owned()));
        }
    }
    found
}

#[test]
fn views_format_numbers_and_dates_through_i18n() {
    let mut files = Vec::new();
    sources(&root().join("apps/ui/app/src"), &[".rs"], &mut files);
    sources(&root().join("packages/agent-ui/src"), &[".rs"], &mut files);
    sources(
        &root().join("packages/ai-elements/src"),
        &[".rs"],
        &mut files,
    );
    sources(
        &root().join("packages/agent-bridge/src"),
        &[".rs"],
        &mut files,
    );
    let mut found = Vec::new();
    for (path, text) in &files {
        if path.ends_with("i18n.rs") {
            continue;
        }
        for (line, code) in english_formatting(text) {
            found.push(format!("{}:{line}: {code}", path.display()));
        }
    }
    assert!(
        found.is_empty(),
        "format numbers and dates with i18n::number, date, relative and the rest:\n{}",
        found.join("\n")
    );
    assert_eq!(
        english_formatting("let a = format!(\"{ratio:.1}\");").len(),
        1
    );
    assert_eq!(
        english_formatting("let a = format!(\"{:.2}\", x);").len(),
        1
    );
    assert!(english_formatting("let a = b.c(); let d = \"{name}\";").is_empty());
}

#[test]
fn the_hard_coded_check_finds_text_and_read_attributes_only() {
    let view = r#"
        rsx! {
            div { class: "flex gap-2", key: "{id}",
                span { "Hello" }
                img { alt: "A logo", src: asset!("/a.svg") }
                button { title: t("common.copy"), "aria-label": "Close", {t("common.copy")} }
                a { "aria-current": if on { "page" } else { "false" }, "{name}" }
                if x { "Yes" } else { "/" }
                // i18n: not translatable
                b { "Ingenious" }
            }
        }
    "#;
    let found: Vec<_> = hard_coded(view).into_iter().map(|(_, s)| s).collect();
    assert_eq!(found, ["Hello", "A logo", "Close", "Yes"]);
    assert_eq!(
        marks("Open {name} in <b>{app}</b>"),
        ["</b>", "<b>", "{app}", "{name}"]
    );
}

#[test]
fn android_resources_name_their_keys() {
    let text = "Text(tr(R.string.android_pair_title)); trn(R.plurals.android_inbox_unread, n)";
    assert_eq!(
        android_lookups(text),
        ["android.pair.title", "android.inbox.unread.other"]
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
