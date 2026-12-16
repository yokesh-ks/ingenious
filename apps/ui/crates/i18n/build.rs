//! Compiles in every catalogue in `locales/` (ADR 0026), so adding a
//! language is adding `locales/<code>.json` and its `<code>.meta.json`,
//! with no change here. Help and plan text is
//! `locales/help/<code>/<topic>.md` (issue #649).

use std::{env, fs, path::Path};

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../locales");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut ids: Vec<String> = fs::read_dir(&dir)
        .expect("locales/ is readable")
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let id = name.strip_suffix(".json")?;
            (!id.contains('.') && id != "glossary").then(|| id.to_owned())
        })
        .collect();
    ids.sort_by_key(|id| (id != "en", id.clone()));
    let mut out = String::from("&[\n");
    for id in &ids {
        let catalogue = dir.join(format!("{id}.json"));
        let meta = dir.join(format!("{id}.meta.json"));
        println!("cargo:rerun-if-changed={}", catalogue.display());
        println!("cargo:rerun-if-changed={}", meta.display());
        let name = fs::read_to_string(&meta)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|value| value.get("name")?.as_str().map(str::to_owned))
            .unwrap_or_else(|| id.clone());
        out.push_str(&format!(
            "    Locale {{ id: {id:?}, name: {name:?}, source: include_str!({path:?}) }},\n",
            path = catalogue
                .canonicalize()
                .expect("the catalogue exists")
                .display()
        ));
    }
    out.push(']');
    let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    fs::write(Path::new(&out_dir).join("catalogues.rs"), out).expect("OUT_DIR is writable");
    fs::write(Path::new(&out_dir).join("help.rs"), help(&dir.join("help")))
        .expect("OUT_DIR is writable");
}

/// `&[(locale, topic, text)]` for every `help/<locale>/<topic>.md`.
fn help(dir: &Path) -> String {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut pages = Vec::new();
    for locale in fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(id) = locale.file_name().into_string() else {
            continue;
        };
        println!("cargo:rerun-if-changed={}", locale.path().display());
        for page in fs::read_dir(locale.path()).into_iter().flatten().flatten() {
            let path = page.path();
            let Some(topic) = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".md"))
            else {
                continue;
            };
            println!("cargo:rerun-if-changed={}", path.display());
            pages.push((id.clone(), topic.to_owned(), path));
        }
    }
    pages.sort();
    let mut out = String::from("&[\n");
    for (id, topic, path) in pages {
        out.push_str(&format!(
            "    ({id:?}, {topic:?}, include_str!({path:?})),\n",
            path = path.canonicalize().expect("the page exists").display()
        ));
    }
    out.push(']');
    out
}
