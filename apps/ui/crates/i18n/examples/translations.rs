//! Keeps each translation's review record (issue #644).
//!
//! ```sh
//! # Report reviewed, draft, stale and missing strings; fail on a
//! # translation with no record.
//! cargo run -q -p i18n --example translations -- check
//! # Record keys of `es` as drafts made from today's English: the keys
//! # named, or every translated key without a current record.
//! cargo run -q -p i18n --example translations -- stamp es [keys..]
//! # Record keys as reviewed by a native speaker.
//! cargo run -q -p i18n --example translations -- stamp es --reviewed [keys..]
//! ```

use std::{collections::BTreeMap, fs, path::PathBuf, process::ExitCode};

use i18n::review::{self, Status};
use serde_json::Value;

fn locales() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../locales")
}

fn texts(id: &str) -> BTreeMap<String, String> {
    let text = fs::read_to_string(locales().join(format!("{id}.json"))).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

fn meta(id: &str) -> Value {
    let text = fs::read_to_string(locales().join(format!("{id}.meta.json"))).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or(Value::Object(Default::default()))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let english = texts(i18n::SOURCE);
    match args.first().map(String::as_str) {
        Some("check") => {
            let mut failed = false;
            let mut lines = Vec::new();
            for locale in i18n::CATALOGUES.iter().filter(|l| l.id != i18n::SOURCE) {
                let out = review::report(&english, &texts(locale.id), &meta(locale.id));
                lines.push(format!(
                    "{} {} reviewed, {} draft, {} stale, {} missing",
                    locale.id,
                    out.reviewed.len(),
                    out.draft.len(),
                    out.stale.len(),
                    out.missing.len()
                ));
                for key in &out.stale {
                    eprintln!("stale: {} {key}", locale.id);
                }
                for key in &out.unrecorded {
                    eprintln!("no review record: {} {key}", locale.id);
                    failed = true;
                }
            }
            println!("i18n review: {}", lines.join("; "));
            if failed {
                eprintln!(
                    "record them with: cargo run -q -p i18n --example translations -- stamp <code>"
                );
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Some("stamp") if args.len() >= 2 => {
            let id = &args[1];
            let reviewed = args.iter().any(|a| a == "--reviewed");
            let named: Vec<String> = args[2..]
                .iter()
                .filter(|a| !a.starts_with("--"))
                .cloned()
                .collect();
            let status = if reviewed {
                Status::Reviewed
            } else {
                Status::Draft
            };
            let theirs = texts(id);
            let current = meta(id);
            let keys = if named.is_empty() {
                let out = review::report(&english, &theirs, &current);
                if reviewed {
                    [out.draft, out.stale, out.unrecorded].concat()
                } else {
                    [out.stale, out.unrecorded].concat()
                }
            } else {
                named
            };
            let updated = review::stamp(&english, &current, &keys, status);
            let text = serde_json::to_string_pretty(&updated).unwrap_or_default() + "\n";
            if fs::write(locales().join(format!("{id}.meta.json")), text).is_err() {
                eprintln!("cannot write locales/{id}.meta.json");
                return ExitCode::FAILURE;
            }
            println!(
                "recorded {} strings of {id} as {}",
                keys.len(),
                status.as_str()
            );
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: translations check | stamp <code> [--reviewed] [keys..]");
            ExitCode::FAILURE
        }
    }
}
