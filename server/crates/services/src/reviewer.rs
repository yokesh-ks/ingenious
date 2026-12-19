//! Reviewer's configuration (PRD 2.0 §12, #536): the checks a saved
//! configuration passes, and how its lists are tidied.

use api_types::{ReviewDefaults, ReviewOverride, ReviewProvider, ReviewScope, ReviewerConfig};

/// The settings key the configuration is kept under.
pub const SETTING: &str = "reviewer_config";

/// The settings key memory's settings are kept under (#541).
pub const MEMORY_SETTING: &str = "reviewer_memory";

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

/// True for a GitLab project path: a group, any subgroups and the project,
/// such as `acme/web` or `acme/platform/web` (#544).
pub fn is_project_path(text: &str) -> bool {
    let parts: Vec<&str> = text.split('/').collect();
    (2..=20).contains(&parts.len())
        && text.len() <= 255
        && parts.iter().all(|p| {
            !p.is_empty()
                && *p != "."
                && *p != ".."
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
}

/// True when `text` names a repository on `provider`: `owner/name` on
/// GitHub, a project path on GitLab.
pub fn is_name_for(provider: ReviewProvider, text: &str) -> bool {
    match provider {
        ReviewProvider::Github => is_repo_name(text),
        ReviewProvider::Gitlab => is_project_path(text),
    }
}

pub fn shape(provider: ReviewProvider) -> &'static str {
    match provider {
        ReviewProvider::Github => "an owner/name repository",
        ReviewProvider::Gitlab => "a group/project path",
    }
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

fn repos(list: &[String], what: &str, provider: ReviewProvider) -> Result<Vec<String>, String> {
    let list = tidy(list);
    if let Some(bad) = list.iter().find(|r| !is_name_for(provider, r)) {
        return Err(format!("{what} \"{bad}\" is not {}", shape(provider)));
    }
    if list.len() > MAX_REPOS {
        return Err(format!("{what}: at most {MAX_REPOS} repositories"));
    }
    Ok(list)
}

/// The configuration as it is kept, or why it cannot be saved.
pub fn validate(config: &ReviewerConfig) -> Result<ReviewerConfig, String> {
    let mut out = config.clone();
    let provider = config.provider;
    out.repos = repos(&config.repos, "repository", provider)?;
    if config.enabled && config.scope == ReviewScope::Selected && out.repos.is_empty() {
        return Err("choose at least one repository to review".into());
    }
    out.defaults = defaults(&config.defaults, provider)?;
    out.overrides = Vec::new();
    for change in &config.overrides {
        let repo = change.repo.trim();
        if !is_name_for(provider, repo) {
            return Err(format!("override \"{repo}\" is not {}", shape(provider)));
        }
        if out
            .overrides
            .iter()
            .any(|o| o.repo.eq_ignore_ascii_case(repo))
        {
            return Err(format!("{repo} has two overrides"));
        }
        // Each list is checked as the defaults' would be.
        let checked = defaults(&merged(&out.defaults, change), provider)
            .map_err(|why| format!("{repo}: {why}"))?;
        let kept = ReviewOverride {
            repo: repo.to_string(),
            guideline_repos: change
                .guideline_repos
                .as_ref()
                .map(|_| checked.guideline_repos),
            focus_areas: change.focus_areas.as_ref().map(|_| checked.focus_areas),
            skipped_branches: change
                .skipped_branches
                .as_ref()
                .map(|_| checked.skipped_branches),
            ..change.clone()
        };
        let bare = ReviewOverride {
            repo: kept.repo.clone(),
            ..Default::default()
        };
        // An override that changes nothing is dropped.
        if kept != bare {
            out.overrides.push(kept);
        }
    }
    Ok(out)
}

/// The defaults with each field that `change` sets replaced.
pub fn merged(defaults: &ReviewDefaults, change: &ReviewOverride) -> ReviewDefaults {
    let mut out = defaults.clone();
    if change.model.is_some() {
        out.model.clone_from(&change.model);
    }
    if let Some(gate) = change.gate {
        out.gate = gate;
    }
    if let Some(style) = change.style {
        out.style = style;
    }
    if let Some(on) = change.use_review_md {
        out.use_review_md = on;
    }
    if let Some(list) = &change.guideline_repos {
        out.guideline_repos.clone_from(list);
    }
    if let Some(on) = change.skip_bot_prs {
        out.skip_bot_prs = on;
    }
    if let Some(on) = change.resolve_fixed_threads {
        out.resolve_fixed_threads = on;
    }
    if let Some(list) = &change.focus_areas {
        out.focus_areas.clone_from(list);
    }
    if let Some(list) = &change.skipped_branches {
        out.skipped_branches.clone_from(list);
    }
    out
}

/// What a review of `repo` uses: the defaults with its override applied.
pub fn effective(config: &ReviewerConfig, repo: &str) -> ReviewDefaults {
    match config
        .overrides
        .iter()
        .find(|o| o.repo.eq_ignore_ascii_case(repo))
    {
        Some(change) => merged(&config.defaults, change),
        None => config.defaults.clone(),
    }
}

/// The defaults as they are kept, or why they cannot be.
fn defaults(given: &ReviewDefaults, provider: ReviewProvider) -> Result<ReviewDefaults, String> {
    let mut out = given.clone();
    let defaults = &mut out;
    defaults.guideline_repos = repos(&given.guideline_repos, "guideline repository", provider)?;
    defaults.focus_areas = tidy(&given.focus_areas);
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
    defaults.skipped_branches = tidy(&given.skipped_branches);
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
    use api_types::{ReasoningEffort, ReviewGate, ReviewStyle, SessionModel};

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
    fn gitlab_projects_may_sit_in_subgroups() {
        assert!(is_project_path("acme/web"));
        assert!(is_project_path("acme/platform/team/web"));
        for bad in [
            "web",
            "acme//web",
            "/acme/web",
            "acme/web/",
            "acme/../web",
            "a b/c",
        ] {
            assert!(!is_project_path(bad), "{bad}");
        }
        let config = ReviewerConfig {
            provider: ReviewProvider::Gitlab,
            enabled: true,
            scope: ReviewScope::Selected,
            repos: strings(&["acme/platform/web"]),
            ..Default::default()
        };
        assert_eq!(validate(&config).unwrap().repos, ["acme/platform/web"]);
        let hub = ReviewerConfig {
            provider: ReviewProvider::Github,
            ..config
        };
        assert!(validate(&hub).unwrap_err().contains("owner/name"));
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
    fn a_repository_s_override_replaces_only_what_it_sets() {
        let mut config = ReviewerConfig::default();
        config.defaults.focus_areas = strings(&["security"]);
        config.overrides = vec![
            ReviewOverride {
                repo: " acme/web ".into(),
                style: Some(ReviewStyle::Strict),
                focus_areas: Some(strings(&["tests", " tests "])),
                ..Default::default()
            },
            ReviewOverride {
                repo: "acme/empty".into(),
                ..Default::default()
            },
        ];
        let saved = validate(&config).unwrap();
        assert_eq!(saved.overrides.len(), 1, "an empty override is dropped");
        assert_eq!(saved.overrides[0].repo, "acme/web");
        assert_eq!(saved.overrides[0].focus_areas, Some(strings(&["tests"])));

        let web = effective(&saved, "ACME/web");
        assert_eq!(web.style, ReviewStyle::Strict);
        assert_eq!(web.focus_areas, strings(&["tests"]));
        assert_eq!(
            web.gate, saved.defaults.gate,
            "unset fields follow the default"
        );
        assert_eq!(effective(&saved, "acme/api"), saved.defaults);

        // Clearing an override's field falls back to the default.
        let mut cleared = saved.clone();
        cleared.overrides[0].focus_areas = None;
        assert_eq!(
            effective(&cleared, "acme/web").focus_areas,
            strings(&["security"])
        );
    }

    #[test]
    fn a_bad_override_is_refused() {
        let mut config = ReviewerConfig {
            overrides: vec![ReviewOverride {
                repo: "nope".into(),
                gate: Some(ReviewGate::Low),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(validate(&config).unwrap_err().contains("override"));
        config.overrides[0].repo = "acme/web".into();
        config.overrides.push(config.overrides[0].clone());
        assert!(validate(&config).unwrap_err().contains("two overrides"));
        config.overrides.pop();
        config.overrides[0].skipped_branches = Some(strings(&["a b"]));
        assert!(validate(&config)
            .unwrap_err()
            .starts_with("acme/web: skipped branch"));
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
