//! How Reviewer memory is fed (PRD 2.0 §12, #542): a repository's
//! REVIEW.md becomes convention entries, and a resolved review thread with
//! a reply becomes a feedback entry.

/// Characters an entry holds at most.
pub const MAX_ENTRY: usize = 2_000;
/// Entries one REVIEW.md becomes at most.
pub const MAX_IMPORTED: usize = 50;

fn cap(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= MAX_ENTRY {
        return text.to_string();
    }
    let mut out: String = text.chars().take(MAX_ENTRY - 1).collect();
    out.push('…');
    out
}

fn list_item(line: &str) -> Option<&str> {
    let line = line.trim_start();
    if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return Some(rest);
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        let rest = &line[digits..];
        if let Some(rest) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some(rest);
        }
    }
    None
}

/// The entries a REVIEW.md becomes: each list item and each paragraph,
/// prefixed with the heading it sits under. Code blocks stay with the
/// entry before them.
pub fn review_md_entries(text: &str) -> Vec<String> {
    let mut entries: Vec<String> = Vec::new();
    let mut heading = String::new();
    let mut current: Option<String> = None;
    let mut in_code = false;
    let flush = |current: &mut Option<String>, entries: &mut Vec<String>, heading: &str| {
        if let Some(text) = current.take() {
            let text = text.trim();
            if !text.is_empty() {
                let full = if heading.is_empty() {
                    text.to_string()
                } else {
                    format!("{heading}: {text}")
                };
                entries.push(cap(&full));
            }
        }
    };
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            current
                .get_or_insert_with(String::new)
                .push_str(&format!("\n{line}"));
            continue;
        }
        if in_code {
            current
                .get_or_insert_with(String::new)
                .push_str(&format!("\n{line}"));
            continue;
        }
        let trimmed = line.trim();
        if let Some(title) = trimmed.strip_prefix('#') {
            flush(&mut current, &mut entries, &heading);
            heading = title.trim_start_matches('#').trim().to_string();
        } else if trimmed.is_empty() {
            flush(&mut current, &mut entries, &heading);
        } else if let Some(item) = list_item(line).filter(|_| !line.starts_with("  ")) {
            flush(&mut current, &mut entries, &heading);
            current = Some(item.trim().to_string());
        } else {
            let text = current.get_or_insert_with(String::new);
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(trimmed);
        }
    }
    flush(&mut current, &mut entries, &heading);
    entries.truncate(MAX_IMPORTED);
    entries
}

/// The review's id at the end of its address, such as
/// `…/pull/7#pullrequestreview-123`.
pub fn review_id(url: &str) -> Option<i64> {
    url.rsplit_once("pullrequestreview-")?.1.parse().ok()
}

/// A finding as an inline comment shows it, `**severity** title`, read
/// back as its title.
fn finding_title(body: &str) -> &str {
    let first = body.lines().next().unwrap_or("").trim();
    match first.strip_prefix("**").and_then(|r| r.split_once("**")) {
        Some((_, title)) if !title.trim().is_empty() => title.trim(),
        _ => first,
    }
}

/// The feedback entry a resolved thread becomes: what the review said and
/// how the team answered. `None` when nobody replied, since a finding that
/// was simply fixed teaches nothing new.
pub fn thread_feedback(
    path: Option<&str>,
    first: &str,
    replies: &[(String, String)],
) -> Option<String> {
    let replies: Vec<String> = replies
        .iter()
        .filter(|(_, body)| !body.trim().is_empty())
        .map(|(author, body)| {
            let body = body.split_whitespace().collect::<Vec<_>>().join(" ");
            format!("{author}: \"{body}\"")
        })
        .collect();
    if replies.is_empty() {
        return None;
    }
    let place = path.map(|p| format!(" on {p}")).unwrap_or_default();
    Some(cap(&format!(
        "A review flagged \"{}\"{place}, and the thread was resolved after this reply: {}",
        finding_title(first),
        replies.join(" ")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_review_md_becomes_one_entry_per_rule() {
        let text = "# Review rules\n\nWe review for safety first.\n\n## Errors\n\
            - Return errors, never unwrap\n  in library code.\n* Log once\n\n\
            1. Name tests after behaviour\n\n```rust\nfn x() {}\n```\n";
        let entries = review_md_entries(text);
        assert_eq!(
            entries,
            vec![
                "Review rules: We review for safety first.".to_string(),
                "Errors: Return errors, never unwrap in library code.".to_string(),
                "Errors: Log once".to_string(),
                "Errors: Name tests after behaviour".to_string(),
                "Errors: ```rust\nfn x() {}\n```".to_string(),
            ]
        );
        let long = format!("- {}\n", "y".repeat(MAX_ENTRY + 5)).repeat(MAX_IMPORTED + 3);
        let many = review_md_entries(&long);
        assert_eq!(many.len(), MAX_IMPORTED);
        assert_eq!(many[0].chars().count(), MAX_ENTRY);
        assert!(review_md_entries("\n\n").is_empty());
    }

    #[test]
    fn a_resolved_thread_with_a_reply_becomes_feedback() {
        assert_eq!(
            review_id("https://github.com/acme/web/pull/7#pullrequestreview-123"),
            Some(123)
        );
        assert_eq!(review_id("https://github.com/acme/web/pull/7"), None);
        let first = "**high** Divides by zero\n\nThis panics; guard it.";
        let replies = vec![("dev".to_string(), "b is checked\nby the caller".to_string())];
        assert_eq!(
            thread_feedback(Some("src/app.rs"), first, &replies).unwrap(),
            "A review flagged \"Divides by zero\" on src/app.rs, and the thread was resolved \
             after this reply: dev: \"b is checked by the caller\""
        );
        assert_eq!(thread_feedback(None, first, &[]), None);
        assert_eq!(
            thread_feedback(None, first, &[("dev".into(), "  ".into())]),
            None
        );
    }
}
