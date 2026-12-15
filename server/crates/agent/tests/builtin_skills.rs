//! The skills that ship with Ingenious (PRD §6.1 Skills), from the
//! launcher package's `skills/builtin/` folder: each is found as a built-in
//! skill, and the slide-deck skill's script writes a `.pptx` that the file
//! tab's PowerPoint path can open.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use agent::skills::SkillFolders;
use api_types::SkillSource;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn builtin() -> PathBuf {
    repo().join("packages/launcher/skills/builtin")
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ig-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_slide_deck_skill_ships_as_a_built_in_skill() {
    let folders = SkillFolders {
        builtin: Some(builtin()),
        ..Default::default()
    };
    let skill = folders
        .find(None, "slide-deck")
        .expect("the slide-deck skill is found");
    assert_eq!(skill.source, SkillSource::BuiltIn);
    assert!(skill.description.contains(".pptx"), "{}", skill.description);
    let text = skill.render().unwrap();
    assert!(text.contains("scripts/build-deck.sh"), "{text}");
    assert!(text.contains("present_files"), "{text}");
    assert!(skill.dir.join("scripts/build-deck.sh").is_file());
    assert!(skill.dir.join("scripts/build-deck.mjs").is_file());
}

/// The script's own tests: a three-slide deck with speaker notes, outline
/// errors, and a missing Node.js reported with how to install it.
#[test]
fn the_slide_deck_script_passes_its_tests() {
    let test = repo().join("packages/launcher/test/slide-deck.test.mjs");
    let out = Command::new("node")
        .arg("--test")
        .arg(&test)
        .output()
        .expect("Node.js runs the script's tests");
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The file tab shows a PowerPoint file as a PDF made by LibreOffice (ADR
/// 0015). Where LibreOffice is installed, the deck converts to one page per
/// slide; elsewhere this check is skipped.
#[test]
fn a_built_deck_converts_to_a_pdf_with_a_page_per_slide() {
    let Some(soffice) = ["soffice", "libreoffice"]
        .into_iter()
        .find(|bin| Command::new(bin).arg("--version").output().is_ok())
    else {
        eprintln!("skipped: LibreOffice is not installed");
        return;
    };
    let dir = temp("slide-deck");
    std::fs::write(
        dir.join("outline.json"),
        r#"{
          "title": "Q3 plan",
          "subtitle": "Product team",
          "notes": "Welcome.",
          "slides": [
            { "title": "Goals", "bullets": ["Ship v1", { "text": "Grow", "sub": ["EU"] }], "notes": "Short." },
            { "title": "Risks", "bullets": ["Hiring"] }
          ]
        }"#,
    )
    .unwrap();
    let script = builtin().join("slide-deck/scripts/build-deck.sh");
    let built = Command::new("sh")
        .arg(&script)
        .arg("outline.json")
        .arg("deck.pptx")
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let converted = Command::new(soffice)
        .args(["--headless", "--convert-to", "pdf", "--outdir"])
        .arg(&dir)
        .arg(dir.join("deck.pptx"))
        // A profile of its own, so a running LibreOffice does not take the job.
        .arg(format!(
            "-env:UserInstallation=file://{}",
            dir.join("profile").display()
        ))
        .output()
        .unwrap();
    let pdf = std::fs::read(dir.join("deck.pdf"));
    let _ = std::fs::remove_dir_all(&dir);
    let pdf = pdf.unwrap_or_else(|_| {
        panic!(
            "LibreOffice made no PDF: {}",
            String::from_utf8_lossy(&converted.stderr)
        )
    });
    // Each page object is `/Type /Page`; the page tree is `/Type /Pages`.
    let text = String::from_utf8_lossy(&pdf).replace("/Type /", "/Type/");
    let pages = text
        .match_indices("/Type/Page")
        .filter(|(at, _)| !text[at + 10..].starts_with('s'))
        .count();
    assert_eq!(pages, 3, "one page per slide");
}
