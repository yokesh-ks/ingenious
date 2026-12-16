//! Indic and CJK text has a font that draws it (Multi-Language addendum
//! FR9): every character of a sample in each script falls inside the
//! `unicode-range` of a bundled face whose file and licence are in
//! `public/fonts/`, and Japanese and Chinese name their system faces.

use std::path::{Path, PathBuf};

fn app() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn css() -> String {
    std::fs::read_to_string(app().join("tailwind.css")).expect("tailwind.css")
}

struct Face {
    family: String,
    file: String,
    ranges: Vec<(u32, u32)>,
}

fn field<'a>(block: &'a str, name: &str) -> Option<&'a str> {
    let start = block.find(&format!("{name}:"))? + name.len() + 1;
    let rest = &block[start..];
    Some(rest[..rest.find(';')?].trim())
}

fn faces(css: &str) -> Vec<Face> {
    css.split("@font-face")
        .skip(1)
        .filter_map(|part| {
            let block = &part[..part.find('}')?];
            let family = field(block, "font-family")?.trim_matches('"').to_owned();
            let src = field(block, "src")?;
            let file = src.split('"').nth(1)?.to_owned();
            let ranges = field(block, "unicode-range")
                .map(|ranges| {
                    ranges
                        .split(',')
                        .filter_map(|range| {
                            let range = range.trim().trim_start_matches("U+");
                            let (low, high) = range.split_once('-').unwrap_or((range, range));
                            Some((
                                u32::from_str_radix(low, 16).ok()?,
                                u32::from_str_radix(high, 16).ok()?,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(Face {
                family,
                file,
                ranges,
            })
        })
        .collect()
}

const INDIC: &[(&str, &str)] = &[
    ("hi", "सेटिंग्स सहेजें"),
    ("ta", "அமைப்புகளைச் சேமி"),
    ("te", "సెట్టింగ్‌లను సేవ్ చేయండి"),
    ("kn", "ಸೆಟ್ಟಿಂಗ್‌ಗಳನ್ನು ಉಳಿಸಿ"),
];

#[test]
fn every_indic_character_has_a_bundled_face() {
    let css = css();
    let faces = faces(&css);
    let stack = field(&css, "--font-sans").expect("--font-sans");
    for (id, sample) in INDIC {
        for c in sample.chars().filter(|c| !c.is_ascii()) {
            let code = u32::from(c);
            let face = faces
                .iter()
                .find(|face| {
                    face.ranges
                        .iter()
                        .any(|(low, high)| (*low..=*high).contains(&code))
                })
                .unwrap_or_else(|| panic!("{id}: no face draws U+{code:04X}"));
            assert!(
                stack.contains(&face.family),
                "{id}: {} is not in --font-sans",
                face.family
            );
            let file = app().join("public").join(face.file.trim_start_matches('/'));
            assert!(file.is_file(), "{id}: {} is missing", file.display());
            let folder = file.parent().unwrap_or(Path::new("."));
            assert!(
                folder.join("LICENSE").is_file()
                    || folder.parent().is_some_and(|p| p.join("OFL.txt").is_file()),
                "{id}: {} has no licence",
                folder.display()
            );
        }
    }
}

#[test]
fn bundled_fonts_are_recorded_in_notice() {
    let notice = std::fs::read_to_string(app().join("../../../NOTICE")).expect("NOTICE");
    for folder in [
        "ibm-plex-sans-devanagari",
        "noto-sans-tamil",
        "noto-sans-telugu",
        "noto-sans-kannada",
    ] {
        assert!(notice.contains(folder), "NOTICE does not record {folder}");
    }
}

#[test]
fn japanese_and_chinese_put_their_own_faces_first() {
    let css = css();
    for (lang, face) in [(":lang(ja)", "Hiragino Sans"), (":lang(zh)", "PingFang SC")] {
        let rule = css
            .find(&format!(":root{lang} {{"))
            .unwrap_or_else(|| panic!("no {lang} rule"));
        let block = &css[rule..rule + css[rule..].find('}').unwrap_or(0)];
        assert!(block.contains(face), "{lang}: {block}");
    }
    assert!(css.contains("line-break: strict"));
}

#[test]
fn indic_text_gets_room_for_stacked_signs() {
    let css = css();
    let rule = css.find(":lang(ta)").expect("an Indic rule");
    let block = &css[rule..rule + css[rule..].find('}').unwrap_or(0)];
    assert!(
        block.contains("line-height: 1.6") && block.contains("letter-spacing: normal"),
        "{block}"
    );
}
