//! Playbooks (PRD 2.0 §21, #610): a Markdown file the agent runs step by
//! step. The file opens with front matter, then optional overview text,
//! then one `## ` heading per step whose body is the step's prompt. A step
//! heading that ends in `[risky]` needs the user's approval before it runs.
//!
//! ```text
//! ---
//! name: bug-fix-loop
//! title: Bug Fix Loop
//! description: Reproduce a bug, patch it, test it and open a pull request.
//! version: 1
//! tags: code, git
//! ---
//!
//! Overview text.
//!
//! ## Reproduce the bug
//! The prompt for this step.
//!
//! ## Open a pull request [risky]
//! The prompt for this step.
//! ```
//!
//! `docs/onboarding/README.md` documents the schema.

use api_types::{Playbook, PlaybookProblem, PlaybookStep};

/// The front matter keys a playbook may use.
pub const KEYS: [&str; 5] = ["name", "title", "description", "version", "tags"];
/// The marker that makes a step risky.
pub const RISKY: &str = "[risky]";
pub const MAX_NAME: usize = 64;
pub const MAX_STEPS: usize = 50;

/// The playbooks Ingenious ships with, as `(file name, text)`.
pub const BUNDLED: [(&str, &str); 3] = [
    (
        "morning-triage.md",
        include_str!("../playbooks/morning-triage.md"),
    ),
    (
        "bug-fix-loop.md",
        include_str!("../playbooks/bug-fix-loop.md"),
    ),
    (
        "release-notes.md",
        include_str!("../playbooks/release-notes.md"),
    ),
];

fn problem(line: usize, message: impl Into<String>) -> PlaybookProblem {
    PlaybookProblem {
        line: line as i64,
        message: message.into(),
    }
}

/// True for a name of lowercase letters, digits and single hyphens.
fn good_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Reads a playbook, or every problem with it.
pub fn parse(text: &str) -> Result<Playbook, Vec<PlaybookProblem>> {
    let mut problems = Vec::new();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = text.lines().collect();
    if lines.first().map(|l| l.trim_end()) != Some("---") {
        return Err(vec![problem(
            1,
            "a playbook starts with front matter between --- lines",
        )]);
    }
    let Some(close) = lines.iter().skip(1).position(|l| l.trim_end() == "---") else {
        return Err(vec![problem(1, "the front matter has no closing --- line")]);
    };
    let close = close + 1;
    let Some(fields) = crate::skills::frontmatter(text) else {
        return Err(vec![problem(1, "the front matter cannot be read")]);
    };
    let line_of = |key: &str| {
        lines[1..close]
            .iter()
            .position(|l| l.split_once(':').is_some_and(|(k, _)| k.trim() == key))
            .map_or(1, |i| i + 2)
    };
    let mut seen: Vec<&str> = Vec::new();
    for (key, _) in &fields {
        if !KEYS.contains(&key.as_str()) {
            problems.push(problem(
                line_of(key),
                format!("unknown key {key:?}; use {}", KEYS.join(", ")),
            ));
        } else if seen.contains(&key.as_str()) {
            problems.push(problem(line_of(key), format!("{key} is given twice")));
        }
        seen.push(key);
    }
    let field = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let name = field("name").unwrap_or_default();
    if name.is_empty() {
        problems.push(problem(1, "name is required"));
    } else if !good_name(&name) {
        problems.push(problem(
            line_of("name"),
            format!(
                "name {name:?} must be lowercase letters, digits and hyphens, at most \
                 {MAX_NAME} characters"
            ),
        ));
    }
    let description = field("description").unwrap_or_default();
    if description.is_empty() {
        problems.push(problem(1, "description is required"));
    }
    let version = match field("version") {
        None => 1,
        Some(v) => match v.parse::<i64>() {
            Ok(n) if n > 0 => n,
            _ => {
                problems.push(problem(
                    line_of("version"),
                    format!("version {v:?} must be a whole number above 0"),
                ));
                1
            }
        },
    };
    let tags: Vec<String> = field("tags")
        .map(|t| {
            t.trim_matches(['[', ']'])
                .split(',')
                .map(|s| s.trim().trim_matches(['"', '\'']).to_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    // The body: overview, then steps.
    let mut overview = Vec::new();
    let mut steps: Vec<(usize, String, bool, Vec<&str>)> = Vec::new();
    let mut fence = false;
    for (i, line) in lines.iter().enumerate().skip(close + 1) {
        if line.trim_start().starts_with("```") {
            fence = !fence;
        }
        if !fence {
            if let Some(heading) = line.strip_prefix("## ") {
                let heading = heading.trim();
                let (title, risky) = match heading.strip_suffix(RISKY) {
                    Some(t) => (t.trim(), true),
                    None => (heading, false),
                };
                steps.push((i + 1, title.to_string(), risky, Vec::new()));
                continue;
            }
            // A top-level title before the steps repeats the title.
            if steps.is_empty() && line.starts_with("# ") {
                continue;
            }
        }
        match steps.last_mut() {
            Some((.., body)) => body.push(line),
            None => overview.push(*line),
        }
    }
    if steps.is_empty() {
        problems.push(problem(
            0,
            "a playbook needs at least one step: a ## heading with a prompt under it",
        ));
    }
    if steps.len() > MAX_STEPS {
        problems.push(problem(
            steps[MAX_STEPS].0,
            format!("a playbook has at most {MAX_STEPS} steps"),
        ));
    }
    let mut out = Vec::new();
    for (line, title, risky, body) in &steps {
        if title.is_empty() {
            problems.push(problem(*line, "a step needs a title after ##"));
        } else if out
            .iter()
            .any(|s: &PlaybookStep| s.title.eq_ignore_ascii_case(title))
        {
            problems.push(problem(*line, format!("step {title:?} is given twice")));
        }
        let prompt = body.join("\n").trim().to_string();
        if prompt.is_empty() {
            problems.push(problem(
                *line,
                format!("step {title:?} needs a prompt under its heading"),
            ));
        }
        out.push(PlaybookStep {
            title: title.clone(),
            prompt,
            risky: *risky,
        });
    }
    if !problems.is_empty() {
        problems.sort_by_key(|p| p.line);
        return Err(problems);
    }
    Ok(Playbook {
        title: field("title").unwrap_or_else(|| name.clone()),
        name,
        description,
        version,
        tags,
        overview: overview.join("\n").trim().to_string(),
        steps: out,
    })
}

/// The bundled playbooks, read.
pub fn bundled() -> Vec<Playbook> {
    BUNDLED
        .iter()
        .filter_map(|(_, text)| parse(text).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_playbooks_pass() {
        for (file, text) in BUNDLED {
            let found = parse(text).unwrap_or_else(|p| panic!("{file}: {p:?}"));
            assert_eq!(format!("{}.md", found.name), file);
            assert!(!found.steps.is_empty());
        }
        assert_eq!(bundled().len(), BUNDLED.len());
        let fix = parse(BUNDLED[1].1).unwrap();
        assert_eq!(fix.title, "Bug Fix Loop");
        assert_eq!(fix.tags, ["code", "git"]);
        let last = fix.steps.last().unwrap();
        assert_eq!(
            (last.title.as_str(), last.risky),
            ("Open a pull request", true)
        );
        assert!(!fix.steps[0].risky);
        assert!(fix.steps[0].prompt.starts_with("Write the smallest test"));
    }

    #[test]
    fn a_small_playbook_reads_with_defaults() {
        let found = parse("---\nname: hi\ndescription: Says hi.\n---\n# Hi\n\nIntro.\n\n## Greet\nSay hi.\n```\n## not a step\n```\n").unwrap();
        assert_eq!((found.title.as_str(), found.version), ("hi", 1));
        assert_eq!(found.overview, "Intro.");
        assert_eq!(found.steps.len(), 1);
        assert_eq!(found.steps[0].prompt, "Say hi.\n```\n## not a step\n```");
    }

    #[test]
    fn the_validator_reports_each_problem_with_its_line() {
        assert_eq!(parse("# no front matter").unwrap_err()[0].line, 1);
        assert!(parse("---\nname: a\n").unwrap_err()[0]
            .message
            .contains("closing"));
        let problems = parse(
            "---\nname: Bad Name\nversion: zero\nauthor: me\n---\n\n## One\nDo it.\n\n## one\n\n## [risky]\nx\n",
        )
        .unwrap_err();
        let found: Vec<(i64, &str)> = problems
            .iter()
            .map(|p| (p.line, p.message.as_str()))
            .collect();
        assert!(found
            .iter()
            .any(|(l, m)| *l == 1 && m.contains("description")));
        assert!(found
            .iter()
            .any(|(l, m)| *l == 2 && m.contains("lowercase")));
        assert!(found
            .iter()
            .any(|(l, m)| *l == 3 && m.contains("whole number")));
        assert!(found
            .iter()
            .any(|(l, m)| *l == 4 && m.contains("unknown key")));
        assert!(found.iter().any(|(l, m)| *l == 10 && m.contains("twice")));
        assert!(found
            .iter()
            .any(|(l, m)| *l == 10 && m.contains("needs a prompt")));
        assert!(found
            .iter()
            .any(|(l, m)| *l == 12 && m.contains("needs a title")));
        let lines: Vec<i64> = problems.iter().map(|p| p.line).collect();
        let mut sorted = lines.clone();
        sorted.sort();
        assert_eq!(lines, sorted);
        assert!(
            parse("---\nname: a\ndescription: b\n---\nno steps\n").unwrap_err()[0]
                .message
                .contains("at least one step")
        );
    }
}
