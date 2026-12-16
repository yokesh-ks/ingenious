//! Compiles in every catalogue in `locales/` (ADR 0026), so adding a
//! language is adding `locales/<code>.json` and its `<code>.meta.json`,
//! with no change here.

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
    let target = Path::new(&env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("catalogues.rs");
    fs::write(target, out).expect("OUT_DIR is writable");
}
