//! Which translations are current and reviewed (issue #644). Each
//! `locales/<code>.meta.json` records, for every translated key, a
//! fingerprint of the English text it was made from and its status:
//!
//! ```json
//! { "name": "Español",
//!   "strings": { "api.requestFailed": { "source": "1f0c…", "status": "draft" } } }
//! ```
//!
//! A translation whose English has changed since is stale; one with no
//! record is unrecorded, which the check refuses.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

/// A translation's review status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Written, by a person or a tool, and not yet checked by a native
    /// speaker.
    Draft,
    /// Checked by a native speaker.
    Reviewed,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Reviewed => "reviewed",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "draft" => Some(Self::Draft),
            "reviewed" => Some(Self::Reviewed),
            _ => None,
        }
    }
}

/// A stable fingerprint of an English text: FNV-1a, 64 bits, in hex.
pub fn fingerprint(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// What a language's translations look like against English.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub reviewed: Vec<String>,
    pub draft: Vec<String>,
    /// Translated from an English text that has changed since.
    pub stale: Vec<String>,
    /// Translated with no record of its source or status.
    pub unrecorded: Vec<String>,
    /// English keys with no translation; they show in English.
    pub missing: Vec<String>,
}

type Texts = BTreeMap<String, String>;

fn record(meta: &Value, key: &str) -> Option<(String, Status)> {
    let entry = meta.get("strings")?.get(key)?;
    let source = entry.get("source")?.as_str()?.to_owned();
    let status = Status::parse(entry.get("status")?.as_str()?)?;
    Some((source, status))
}

/// Compares a translation and its metadata with English.
pub fn report(english: &Texts, translation: &Texts, meta: &Value) -> Report {
    let mut out = Report::default();
    for (key, text) in english {
        let translated = translation.get(key).is_some_and(|t| !t.is_empty());
        if !translated {
            out.missing.push(key.clone());
            continue;
        }
        match record(meta, key) {
            None => out.unrecorded.push(key.clone()),
            Some((source, _)) if source != fingerprint(text) => out.stale.push(key.clone()),
            Some((_, Status::Reviewed)) => out.reviewed.push(key.clone()),
            Some((_, Status::Draft)) => out.draft.push(key.clone()),
        }
    }
    out
}

/// Records `keys` as translated from today's English with `status`, and
/// drops records for keys English no longer has. Returns the new metadata.
pub fn stamp(english: &Texts, meta: &Value, keys: &[String], status: Status) -> Value {
    let mut strings: Map<String, Value> = meta
        .get("strings")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    strings.retain(|key, _| english.contains_key(key));
    for key in keys {
        if let Some(text) = english.get(key) {
            strings.insert(
                key.clone(),
                json!({ "source": fingerprint(text), "status": status.as_str() }),
            );
        }
    }
    let sorted: BTreeMap<String, Value> = strings.into_iter().collect();
    let mut out = meta.as_object().cloned().unwrap_or_default();
    out.insert(
        "strings".into(),
        serde_json::to_value(sorted).unwrap_or_default(),
    );
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(pairs: &[(&str, &str)]) -> Texts {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn the_fingerprint_is_stable_and_tells_texts_apart() {
        assert_eq!(fingerprint(""), "cbf29ce484222325");
        assert_eq!(fingerprint("a"), "af63dc4c8601ec8c");
        assert_ne!(fingerprint("Save"), fingerprint("Save "));
    }

    #[test]
    fn a_changed_english_string_makes_its_translation_stale() {
        let before = texts(&[("a.save", "Save"), ("a.open", "Open")]);
        let theirs = texts(&[("a.save", "Guardar"), ("a.open", "Abrir")]);
        let keys: Vec<String> = before.keys().cloned().collect();
        let meta = stamp(&before, &json!({ "name": "Español" }), &keys, Status::Draft);
        assert_eq!(meta["name"], "Español");
        assert_eq!(report(&before, &theirs, &meta).draft.len(), 2);

        let after = texts(&[("a.save", "Save all"), ("a.open", "Open")]);
        let now = report(&after, &theirs, &meta);
        assert_eq!(now.stale, ["a.save"]);
        assert_eq!(now.draft, ["a.open"]);

        let reviewed = stamp(&after, &meta, &["a.save".into()], Status::Reviewed);
        let fixed = report(&after, &theirs, &reviewed);
        assert_eq!(fixed.reviewed, ["a.save"]);
        assert!(fixed.stale.is_empty());
    }

    #[test]
    fn unrecorded_and_missing_translations_are_told_apart() {
        let english = texts(&[("a.one", "One"), ("a.two", "Two")]);
        let theirs = texts(&[("a.one", "Uno"), ("a.two", "")]);
        let out = report(&english, &theirs, &json!({}));
        assert_eq!(out.unrecorded, ["a.one"]);
        assert_eq!(out.missing, ["a.two"]);
    }

    #[test]
    fn stamping_drops_keys_english_no_longer_has() {
        let english = texts(&[("a.one", "One")]);
        let meta = json!({ "strings": { "a.gone": { "source": "x", "status": "draft" } } });
        let out = stamp(&english, &meta, &[], Status::Draft);
        assert_eq!(out["strings"], json!({}));
    }
}
