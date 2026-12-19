//! The design tokens match apps/ui's stylesheet, read well in both themes,
//! and are all the components colour themselves with.

use std::{collections::BTreeMap, fs, path::Path};

use agent_ui::tokens::{ALIASES, TOKENS, Theme, contrast, css, token};

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// `--name: value;` declarations of the block that starts at `start`.
fn block(css: &str, start: &str) -> BTreeMap<String, String> {
    let from = css
        .find(start)
        .unwrap_or_else(|| panic!("{start:?} in the stylesheet"));
    let body = &css[from..];
    let body = &body[..body.find('}').expect("the block ends")];
    body.lines()
        .filter_map(|line| line.trim().strip_prefix("--"))
        .filter_map(|line| line.trim_end_matches(';').split_once(": "))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

#[test]
fn the_tokens_are_apps_ui_s_tokens() {
    let sheet = fs::read_to_string(root().join("apps/ui/app/tailwind.css")).unwrap();
    let light = block(&sheet, "\n:root,\n[data-theme=\"light\"]");
    let dark = block(&sheet, "\n.dark,\n");
    let aliases = block(&sheet, "\n:root,\n.dark,");
    let ours = |theme| {
        TOKENS
            .iter()
            .map(|t| (t.name.to_string(), t.value(theme).to_string()))
            .collect::<BTreeMap<_, _>>()
    };
    assert_eq!(ours(Theme::Light), light);
    assert_eq!(ours(Theme::Dark), dark);
    for (alias, target) in ALIASES {
        assert_eq!(
            aliases.get(*alias).map(String::as_str),
            Some(format!("var(--{target})").as_str()),
            "{alias}"
        );
    }
}

#[test]
fn text_reads_against_its_background_in_both_themes() {
    // Text pairs need 4.5:1 (WCAG AA); borders and controls 3:1.
    let text = [
        ("foreground", "background"),
        ("card-foreground", "card"),
        ("popover-foreground", "popover"),
        ("primary-foreground", "primary"),
        ("secondary-foreground", "secondary"),
        ("muted-foreground", "muted"),
        ("muted-foreground", "card"),
        ("destructive-foreground", "destructive"),
        ("destructive", "card"),
        ("success-foreground", "success"),
        ("warning-foreground", "warning"),
        ("warning-dark", "warning-light"),
        ("on-gate", "gate"),
        ("on-iron", "iron"),
        ("on-iron-muted", "iron"),
    ];
    let lines = [("input", "card"), ("ring", "background")];
    for theme in [Theme::Light, Theme::Dark] {
        for (pairs, least) in [(&text[..], 4.5), (&lines[..], 3.0)] {
            for (fg, bg) in pairs {
                let value =
                    |name: &str| token(name).unwrap_or_else(|| panic!("{name}")).value(theme);
                let ratio = contrast(value(fg), value(bg)).unwrap();
                assert!(ratio >= least, "{fg} on {bg} in {theme:?}: {ratio:.2}");
            }
        }
    }
}

#[test]
fn contrast_follows_wcag() {
    assert!((contrast("#000000", "#ffffff").unwrap() - 21.0).abs() < 1e-9);
    assert!((contrast("#777777", "#777777").unwrap() - 1.0).abs() < 1e-9);
    assert_eq!(contrast("black", "#ffffff"), None);
}

#[test]
fn the_css_carries_every_token_in_both_themes() {
    let css = css();
    for token in TOKENS {
        assert!(css.contains(&format!("--{}: {};", token.name, token.light)));
        assert!(css.contains(&format!("--{}: {};", token.name, token.dark)));
    }
    assert!(css.contains("[data-theme=\"dark\"]") && css.contains("--card: var(--surface);"));
}

#[test]
fn components_colour_themselves_only_with_tokens() {
    let named = [
        "black", "white", "slate", "gray", "zinc", "neutral", "stone", "red", "orange", "amber",
        "yellow", "lime", "green", "emerald", "teal", "cyan", "sky", "blue", "indigo", "violet",
        "purple", "fuchsia", "pink", "rose",
    ];
    let utilities = [
        "bg", "text", "border", "ring", "fill", "stroke", "outline", "from", "to",
    ];
    let mut found = Vec::new();
    for entry in fs::read_dir(root().join("packages/agent-ui/src")).unwrap() {
        let path = entry.unwrap().path();
        if path.file_name().is_some_and(|n| n == "tokens.rs") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        for (i, line) in text.lines().enumerate() {
            for word in line.split(|c: char| c.is_whitespace() || c == '"') {
                let word = word.rsplit(':').next().unwrap_or(word);
                let Some((utility, rest)) = word.split_once('-') else {
                    continue;
                };
                if !utilities.contains(&utility) {
                    continue;
                }
                let colour = rest.split(['-', '/']).next().unwrap_or(rest);
                if rest.starts_with("[#") || named.contains(&colour) {
                    found.push(format!("{}:{}: {word}", path.display(), i + 1));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "colours outside the tokens:\n{}",
        found.join("\n")
    );
}
