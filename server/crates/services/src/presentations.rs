//! A scratchpad turned into a slide deck (PRD 2.0 §7, #475): an outline
//! read from its Markdown, which the slide-deck skill's script writes as a
//! `.pptx` (ADR 0022).

use std::{path::Path, time::Duration};

use serde::Serialize;
use tokio::process::Command;

/// The most bullets on one slide; more continue on the next slide.
pub const MAX_BULLETS: usize = 6;
/// The most sub-bullets under one bullet; more go to the speaker notes.
pub const MAX_SUB: usize = 4;
/// How long the script may take.
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outline {
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
    pub slides: Vec<Slide>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Slide {
    pub title: String,
    pub bullets: Vec<Bullet>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bullet {
    pub text: String,
    pub sub: Vec<String>,
}

/// `text` without Markdown's inline marks: emphasis, code, links and
/// images keep their words only.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        // [words](target) and ![alt](target) keep the words.
        if c == '[' || (c == '!' && rest[1..].starts_with('[')) {
            let start = if c == '!' { 2 } else { 1 };
            if let Some(close) = rest[start..].find("](") {
                let after = &rest[start + close + 2..];
                if let Some(end) = after.find(')') {
                    out.push_str(&rest[start..start + close]);
                    rest = &after[end + 1..];
                    continue;
                }
            }
        }
        if !matches!(c, '*' | '_' | '`' | '~') {
            out.push(c);
        }
        rest = &rest[c.len_utf8()..];
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A list item's text and depth, when `line` is one.
fn list_item(line: &str) -> Option<(usize, String)> {
    let indent = line.len() - line.trim_start().len();
    let trimmed = line.trim_start();
    let body = if let Some(rest) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "))
    {
        rest
    } else {
        let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
        let after = &trimmed[digits..];
        if digits == 0 || !(after.starts_with(". ") || after.starts_with(") ")) {
            return None;
        }
        &after[2..]
    };
    let body = body
        .strip_prefix("[ ] ")
        .or_else(|| body.strip_prefix("[x] "))
        .or_else(|| body.strip_prefix("[X] "))
        .unwrap_or(body);
    let text = plain(body);
    (!text.is_empty()).then_some((usize::from(indent >= 2), text))
}

/// A heading's text, when `line` is one.
fn heading(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 || !trimmed[hashes..].starts_with(' ') {
        return None;
    }
    let text = plain(trimmed[hashes..].trim_end_matches('#'));
    (!text.is_empty()).then_some(text)
}

struct Draft {
    title: String,
    bullets: Vec<Bullet>,
    notes: Vec<String>,
}

impl Draft {
    fn new(title: String) -> Self {
        Self {
            title,
            bullets: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.bullets.is_empty() && self.notes.is_empty()
    }

    /// The slides this section makes: one, or more when it has more
    /// bullets than a slide holds.
    fn slides(self) -> Vec<Slide> {
        let mut notes = self.notes;
        let mut bullets = self.bullets;
        for bullet in &mut bullets {
            if bullet.sub.len() > MAX_SUB {
                notes.extend(bullet.sub.drain(MAX_SUB..));
            }
        }
        let notes = notes.join(" ");
        if bullets.is_empty() {
            return vec![Slide {
                title: self.title,
                bullets,
                notes,
            }];
        }
        let parts = bullets.len().div_ceil(MAX_BULLETS);
        bullets
            .chunks(MAX_BULLETS)
            .enumerate()
            .map(|(i, chunk)| Slide {
                title: if i == 0 {
                    self.title.clone()
                } else {
                    format!("{} ({}/{parts})", self.title, i + 1)
                },
                bullets: chunk.to_vec(),
                notes: if i == 0 { notes.clone() } else { String::new() },
            })
            .collect()
    }
}

/// The deck a scratchpad makes: its title on the title slide, a slide for
/// each heading with its list items as bullets and its paragraphs as the
/// speaker notes. Text before the first heading makes a slide under the
/// scratchpad's title. None when nothing in it makes a slide.
pub fn outline(title: &str, body: &str) -> Option<Outline> {
    let title = match plain(title) {
        t if t.is_empty() => "Untitled".to_string(), // i18n: the deck's own fallback title
        t => t,
    };
    let mut sections = vec![Draft::new(title.clone())];
    let mut in_code = false;
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || line.trim().is_empty() {
            continue;
        }
        let current = sections.last_mut().expect("one section at least");
        if let Some(text) = heading(line) {
            sections.push(Draft::new(text));
        } else if let Some((depth, text)) = list_item(line) {
            match current.bullets.last_mut() {
                Some(parent) if depth == 1 => parent.sub.push(text),
                _ => current.bullets.push(Bullet { text, sub: vec![] }),
            }
        } else if !line.trim_start().starts_with('|') && line.trim() != "---" {
            let text = plain(line.trim_start_matches('>'));
            if !text.is_empty() {
                current.notes.push(text);
            }
        }
    }
    let slides: Vec<Slide> = sections
        .into_iter()
        .enumerate()
        .filter(|(i, draft)| *i > 0 || !draft.is_empty())
        .flat_map(|(_, draft)| draft.slides())
        .collect();
    (!slides.is_empty()).then(|| Outline {
        title,
        notes: String::new(),
        slides,
    })
}

/// The `.pptx` the slide-deck skill's script writes for `outline`, with
/// the script at `script` and Node.js from `INGENIOUS_NODE` or `PATH`.
pub async fn build(script: &Path, outline: &Outline) -> Result<Vec<u8>, String> {
    if !script.is_file() {
        return Err(format!(
            "the slide deck writer is missing: {}",
            script.display()
        ));
    }
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ingenious-deck-{}-{}",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result = async {
        let input = dir.join("outline.json");
        let output = dir.join("deck.pptx");
        let json = serde_json::to_vec(outline).map_err(|e| e.to_string())?;
        std::fs::write(&input, json).map_err(|e| e.to_string())?;
        let node = std::env::var_os("INGENIOUS_NODE")
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "node".into());
        let run = Command::new(node)
            .arg(script)
            .arg(&input)
            .arg(&output)
            .kill_on_drop(true)
            .output();
        let out = tokio::time::timeout(TIMEOUT, run)
            .await
            .map_err(|_| "the slide deck writer took too long".to_string())?
            .map_err(|e| format!("Node.js could not run: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        std::fs::read(&output).map_err(|e| e.to_string())
    }
    .await;
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_marks_are_dropped() {
        assert_eq!(
            plain("**Ship** the `web` app, see [the plan](https://x.y) ![x](a.png)"),
            "Ship the web app, see the plan x"
        );
    }

    #[test]
    fn headings_make_slides_with_bullets_and_notes() {
        let body = "Intro paragraph.\n\n# Goals\n- Launch **web**\n  - by May\n- Hire two\n\nWe agreed on this.\n\n## Risks\n1. Budget\n2) Time\n\n```\n# not a heading\n```\n- [x] Done thing\n";
        let deck = outline("Q3 plan", body).unwrap();
        assert_eq!(deck.title, "Q3 plan");
        let titles: Vec<_> = deck.slides.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Q3 plan", "Goals", "Risks"]);
        assert_eq!(deck.slides[0].notes, "Intro paragraph.");
        assert_eq!(deck.slides[1].bullets[0].text, "Launch web");
        assert_eq!(deck.slides[1].bullets[0].sub, ["by May"]);
        assert_eq!(deck.slides[1].notes, "We agreed on this.");
        let risks: Vec<_> = deck.slides[2]
            .bullets
            .iter()
            .map(|b| b.text.as_str())
            .collect();
        assert_eq!(risks, ["Budget", "Time", "Done thing"]);
    }

    #[test]
    fn long_lists_continue_on_the_next_slide() {
        let body: String = (1..=8).map(|i| format!("- item {i}\n")).collect();
        let deck = outline("", &format!("# List\n{body}")).unwrap();
        assert_eq!(deck.title, "Untitled");
        assert_eq!(deck.slides.len(), 2);
        assert_eq!(deck.slides[1].title, "List (2/2)");
        assert_eq!(deck.slides[0].bullets.len(), MAX_BULLETS);
        assert_eq!(deck.slides[1].bullets.len(), 2);
    }

    #[test]
    fn an_empty_scratchpad_makes_no_deck() {
        assert_eq!(outline("Notes", "\n\n```\ncode\n```\n"), None);
    }
}
