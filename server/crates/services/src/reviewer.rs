//! Reviewer's configuration (PRD 2.0 §12, #536): the checks a saved
//! configuration passes, and how its lists are tidied.

use api_types::{ReviewScope, ReviewerConfig};

/// The settings key the configuration is kept under.
pub const SETTING: &str = "reviewer_config";

const MAX_FOCUS: usize = 20;
const MAX_FOCUS_LEN: usize = 40;
const MAX_BRANCH_LEN: usize = 200;
const MAX_REPOS: usize = 500;

/// True for an `owner/name` GitHub repository name.
pub fn is_repo_name(text: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.len() <= 100
            && p != "."
            && p != ".."
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    matches!(text.split_once('/'), Some((owner, name)) if part(owner) && part(name))
}

/// Trims each entry, drops blanks and repeats (ignoring case), and keeps
/// the first spelling.
fn tidy(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in list {
        let item = item.trim();
        if !item.is_empty() && !out.iter().any(|seen| seen.eq_ignore_ascii_case(item)) {
            out.push(item.to_string());
        }
    }
    out
}

fn repos(list: &[String], what: &str) -> Result<Vec<String>, String> {
    let list = tidy(list);
    if let Some(bad) = list.iter().find(|r| !is_repo_name(r)) {
        return Err(format!("{what} \"{bad}\" is not an owner/name repository"));
    }
    if list.len() > MAX_REPOS {
        return Err(format!("{what}: at most {MAX_REPOS} repositories"));
    }
    Ok(list)
}

/// The configuration as it is kept, or why it cannot be saved.
pub fn validate(config: &ReviewerConfig) -> Result<ReviewerConfig, String> {
    let mut out = config.clone();
    out.repos = repos(&config.repos, "repository")?;
    if config.enabled && config.scope == ReviewScope::Selected && out.repos.is_empty() {
        return Err("choose at least one repository to review".into());
    }
    let defaults = &mut out.defaults;
    defaults.guideline_repos = repos(&config.defaults.guideline_repos, "guideline repository")?;
    defaults.focus_areas = tidy(&config.defaults.focus_areas);
    if defaults.focus_areas.len() > MAX_FOCUS {
        return Err(format!("at most {MAX_FOCUS} focus areas"));
    }
    if let Some(long) = defaults
        .focus_areas
        .iter()
        .find(|f| f.chars().count() > MAX_FOCUS_LEN)
    {
        return Err(format!(
            "focus area \"{long}\" is longer than {MAX_FOCUS_LEN} characters"
        ));
    }
    defaults.skipped_branches = tidy(&config.defaults.skipped_branches);
    if let Some(bad) = defaults.skipped_branches.iter().find(|b| {
        b.len() > MAX_BRANCH_LEN || b.chars().any(|c| c.is_whitespace() || c.is_control())
    }) {
        return Err(format!(
            "skipped branch \"{bad}\" is not a branch name or pattern"
        ));
    }
    if let Some(model) = &defaults.model {
        if model.provider.trim().is_empty() || model.model.trim().is_empty() {
            return Err("the review model needs a provider and a model".into());
        }
    }
    Ok(out)
}

/// True when `branch` matches `pattern`, where `*` stands for any run of
/// characters.
pub fn branch_matches(pattern: &str, branch: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == branch;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !branch.starts_with(first) || branch.len() < first.len() + last.len() {
        return false;
    }
    let mut rest = &branch[first.len()..branch.len() - last.len()];
    if !branch.ends_with(last) {
        return false;
    }
    for middle in &parts[1..parts.len() - 1] {
        match rest.find(middle) {
            Some(at) => rest = &rest[at + middle.len()..],
            None => return false,
        }
    }
    true
}

/// True when pull requests from `branch` are skipped.
pub fn branch_skipped(patterns: &[String], branch: &str) -> bool {
    patterns.iter().any(|p| branch_matches(p, branch))
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{ReasoningEffort, SessionModel};

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn repository_names_are_owner_slash_name() {
        assert!(is_repo_name("yokesh-ks/ingenious"));
        assert!(is_repo_name("a_b/c.d-e"));
        for bad in ["ingenious", "a/b/c", "/b", "a/", "a b/c", "../x", "a/.."] {
            assert!(!is_repo_name(bad), "{bad}");
        }
    }

    #[test]
    fn a_saved_configuration_has_its_lists_tidied() {
        let mut config = ReviewerConfig {
            repos: strings(&[" acme/web ", "ACME/web", "acme/api", ""]),
            ..Default::default()
        };
        config.defaults.focus_areas = strings(&["security", " Security", "tests"]);
        config.defaults.skipped_branches = strings(&["release/*", "", "release/*"]);
        let saved = validate(&config).unwrap();
        assert_eq!(saved.repos, strings(&["acme/web", "acme/api"]));
        assert_eq!(saved.defaults.focus_areas, strings(&["security", "tests"]));
        assert_eq!(saved.defaults.skipped_branches, strings(&["release/*"]));
    }

    #[test]
    fn a_configuration_with_a_bad_field_is_refused() {
        let selected_none = ReviewerConfig {
            enabled: true,
            scope: ReviewScope::Selected,
            ..Default::default()
        };
        assert!(validate(&selected_none)
            .unwrap_err()
            .contains("at least one"));
        // Off, an empty selection may be saved.
        let off = ReviewerConfig {
            enabled: false,
            ..selected_none.clone()
        };
        assert!(validate(&off).is_ok());

        let mut bad_repo = ReviewerConfig::default();
        bad_repo.defaults.guideline_repos = strings(&["just-a-name"]);
        assert!(validate(&bad_repo)
            .unwrap_err()
            .contains("guideline repository"));

        let mut bad_branch = ReviewerConfig::default();
        bad_branch.defaults.skipped_branches = strings(&["two words"]);
        assert!(validate(&bad_branch)
            .unwrap_err()
            .contains("skipped branch"));

        let mut long_focus = ReviewerConfig::default();
        long_focus.defaults.focus_areas = vec!["x".repeat(41)];
        assert!(validate(&long_focus).is_err());

        let mut no_model = ReviewerConfig::default();
        no_model.defaults.model = Some(SessionModel {
            provider: "anthropic".into(),
            model: " ".into(),
            effort: ReasoningEffort::High,
        });
        assert!(validate(&no_model).unwrap_err().contains("model"));
    }

    #[test]
    fn skipped_branches_match_names_and_star_patterns() {
        let patterns = strings(&["main", "release/*", "*-wip", "dep*bot/*"]);
        for skipped in ["main", "release/1.2", "feature-wip", "dependabot/npm/x"] {
            assert!(branch_skipped(&patterns, skipped), "{skipped}");
        }
        for kept in ["mainline", "releases/1", "wip-feature", "feat/x"] {
            assert!(!branch_skipped(&patterns, kept), "{kept}");
        }
        assert!(branch_matches("*", "anything"));
        assert!(!branch_matches("ab*ba", "aba"));
    }
}
