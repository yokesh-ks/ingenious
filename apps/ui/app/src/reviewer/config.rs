//! Reviewer → Config (#536): the provider, the master toggle, all or
//! selected repositories, and the defaults every review uses.

use dioxus::prelude::*;
use protocol::types::{
    ModelCatalog, ReviewGate, ReviewProvider, ReviewRepo, ReviewRepos, ReviewScope, ReviewStyle,
    ReviewerConfig,
};

use super::overrides::OverridesEditor;
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::models::ModelFields;
use crate::settings::{Failure, INPUT, Load, OUTLINE, PRIMARY, SELECT, use_load};

// i18n: not translatable (host paths).
const CONFIG: &str = "/api/reviewer/config";
// i18n: not translatable (host paths).
const REPOS: &str = "/api/reviewer/repos";
// i18n: not translatable (host paths).
const MODELS: &str = "/api/models";
// i18n: not translatable (a settings page's address).
const GITHUB_SETTINGS: &str = "github";
// i18n: not translatable (a settings page's address).
const GITLAB_SETTINGS: &str = "gitlab";
const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const CHECK: &str = "flex items-center gap-2 text-sm";
const TEXTAREA: &str = "min-h-20 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";

// i18n: not translatable (form values)
pub(super) const GATES: [(ReviewGate, &str, &str); 5] = [
    (ReviewGate::Off, "off", "reviewer.gate.off"),
    (ReviewGate::Critical, "critical", "reviewer.gate.critical"),
    (ReviewGate::High, "high", "reviewer.gate.high"),
    (ReviewGate::Medium, "medium", "reviewer.gate.medium"),
    (ReviewGate::Low, "low", "reviewer.gate.low"),
];

// i18n: not translatable (form values)
pub(super) const STYLES: [(ReviewStyle, &str, &str); 4] = [
    (ReviewStyle::Strict, "strict", "reviewer.style.strict"),
    (ReviewStyle::Balanced, "balanced", "reviewer.style.balanced"),
    (ReviewStyle::Lenient, "lenient", "reviewer.style.lenient"),
    (ReviewStyle::Roast, "roast", "reviewer.style.roast"),
];

/// The non-blank lines of `text`, trimmed.
pub fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The non-blank comma-separated items of `text`, trimmed.
pub fn commas(text: &str) -> Vec<String> {
    text.split([',', '\n'])
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// True for an `owner/name` repository.
pub fn is_repo_name(text: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    matches!(text.split_once('/'), Some((owner, name)) if part(owner) && part(name))
}

/// True for a GitLab project path: a group, any subgroups and the project.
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

/// True when `text` names a repository on `provider`.
pub fn is_name_for(provider: ReviewProvider, text: &str) -> bool {
    match provider {
        ReviewProvider::Github => is_repo_name(text),
        ReviewProvider::Gitlab => is_project_path(text),
    }
}

/// A provider as the host's query names it.
fn provider_key(provider: ReviewProvider) -> &'static str {
    match provider {
        ReviewProvider::Github => "github",
        ReviewProvider::Gitlab => "gitlab",
    }
}

/// The repositories whose names contain `query`, ignoring case.
pub fn matching<'a>(repos: &'a [ReviewRepo], query: &str) -> Vec<&'a ReviewRepo> {
    let query = query.trim().to_lowercase();
    repos
        .iter()
        .filter(|r| query.is_empty() || r.full_name.to_lowercase().contains(&query))
        .collect()
}

/// Why the form cannot be saved as it stands, as a message.
pub fn problem(config: &ReviewerConfig, branches: &[String]) -> Option<String> {
    if config.enabled && config.scope == ReviewScope::Selected && config.repos.is_empty() {
        return Some(t("reviewer.config.needRepo"));
    }
    if let Some(bad) = config
        .defaults
        .guideline_repos
        .iter()
        .find(|r| !is_name_for(config.provider, r))
    {
        return Some(tf("reviewer.config.badRepo", &[("name", bad)]));
    }
    let override_repos = config
        .overrides
        .iter()
        .flat_map(|o| o.guideline_repos.iter().flatten());
    if let Some(bad) = override_repos
        .clone()
        .find(|r| !is_name_for(config.provider, r))
    {
        return Some(tf("reviewer.config.badRepo", &[("name", bad)]));
    }
    let override_branches = config
        .overrides
        .iter()
        .flat_map(|o| o.skipped_branches.iter().flatten());
    if let Some(bad) = branches
        .iter()
        .chain(override_branches)
        .find(|b| b.chars().any(char::is_whitespace))
    {
        return Some(tf("reviewer.config.badBranch", &[("name", bad)]));
    }
    None
}

#[component]
pub fn ReviewerConfigSection() -> Element {
    let (saved, _) = use_load::<ReviewerConfig>(CONFIG);
    let (catalog, _) = use_load::<ModelCatalog>(MODELS);
    let saved = saved();
    let catalog = catalog();
    match (&saved, &catalog) {
        (Load::Failed(e), _) => rsx! { Failure { text: Some(e.clone()) } },
        (Load::Ready(config), Load::Ready(catalog)) => rsx! {
            ConfigForm { config: config.clone(), catalog: catalog.clone() }
        },
        (Load::Ready(config), Load::Failed(_)) => rsx! {
            ConfigForm { config: config.clone(), catalog: ModelCatalog { providers: Vec::new(), default: None } }
        },
        _ => rsx! { p { class: NOTE, {t("common.loading")} } },
    }
}

#[component]
fn ConfigForm(config: ReviewerConfig, catalog: ModelCatalog) -> Element {
    let host = use_host();
    let mut draft = use_signal(|| config.clone());
    let mut guidelines = use_signal(|| config.defaults.guideline_repos.join("\n"));
    let mut focus = use_signal(|| config.defaults.focus_areas.join(", "));
    let mut branches = use_signal(|| config.defaults.skipped_branches.join("\n"));
    let mut busy = use_signal(|| false);
    let mut note = use_signal(|| None::<Result<(), String>>);

    let save = move |e: FormEvent| {
        e.prevent_default();
        let mut body = draft();
        body.defaults.guideline_repos = lines(&guidelines());
        body.defaults.focus_areas = commas(&focus());
        let skipped = lines(&branches());
        if let Some(why) = problem(&body, &skipped) {
            note.set(Some(Err(why)));
            return;
        }
        body.defaults.skipped_branches = skipped;
        let host = host.clone();
        busy.set(true);
        note.set(None);
        spawn(async move {
            match host.put::<_, ReviewerConfig>(CONFIG, &body).await {
                Ok(kept) => {
                    // Show the lists as the host keeps them.
                    guidelines.set(kept.defaults.guideline_repos.join("\n"));
                    focus.set(kept.defaults.focus_areas.join(", "));
                    branches.set(kept.defaults.skipped_branches.join("\n"));
                    draft.set(kept);
                    note.set(Some(Ok(())));
                }
                Err(err) => note.set(Some(Err(host_error(&err)))),
            }
            busy.set(false);
        });
    };

    let current = draft();
    let gate = GATES
        .iter()
        .find(|(g, ..)| *g == current.defaults.gate)
        .map_or("high", |(_, value, _)| *value);
    let style = STYLES
        .iter()
        .find(|(s, ..)| *s == current.defaults.style)
        .map_or("balanced", |(_, value, _)| *value);
    let selected = current.scope == ReviewScope::Selected;
    let default_model = catalog.default.clone();
    // What each override inherits, with the lists as typed so far.
    let mut inherited = current.defaults.clone();
    inherited.guideline_repos = lines(&guidelines());
    inherited.focus_areas = commas(&focus());
    inherited.skipped_branches = lines(&branches());
    let failure = match note() {
        Some(Err(why)) => Some(why),
        _ => None,
    };

    rsx! {
        form { "aria-label": t("reviewer.config.title"), class: "flex flex-col gap-5 rounded-lg border p-4", onsubmit: save,
            div {
                h3 { class: "font-medium", {t("reviewer.config.title")} }
                p { class: NOTE, {t("reviewer.config.about")} }
            }
            label { class: "flex flex-col gap-1.5",
                span { class: "text-sm font-medium", {t("reviewer.config.provider")} }
                select {
                    class: "{SELECT} w-48",
                    onchange: move |e| {
                        let provider = if e.value() == "gitlab" {
                            ReviewProvider::Gitlab
                        } else {
                            ReviewProvider::Github
                        };
                        let mut config = draft.write();
                        if config.provider != provider {
                            // Repository names belong to one provider.
                            config.provider = provider;
                            config.repos.clear();
                        }
                    },
                    // i18n: not translatable (form values)
                    option { value: "github", selected: current.provider == ReviewProvider::Github, {t("reviewer.config.github")} }
                    // i18n: not translatable (form values)
                    option { value: "gitlab", selected: current.provider == ReviewProvider::Gitlab, {t("reviewer.config.gitlab")} }
                }
            }
            label { class: CHECK,
                input {
                    r#type: "checkbox",
                    checked: current.enabled,
                    onchange: move |e| draft.write().enabled = e.checked(),
                }
                span { class: "font-medium", {t("reviewer.config.enabled")} }
            }
            fieldset { class: "flex flex-col gap-2",
                legend { class: "mb-1 text-sm font-medium", {t("reviewer.config.repositories")} }
                label { class: CHECK,
                    input {
                        r#type: "radio",
                        name: "reviewer-scope",
                        checked: !selected,
                        onchange: move |_| draft.write().scope = ReviewScope::All,
                    }
                    {t("reviewer.config.all")}
                }
                label { class: CHECK,
                    input {
                        r#type: "radio",
                        name: "reviewer-scope",
                        checked: selected,
                        onchange: move |_| draft.write().scope = ReviewScope::Selected,
                    }
                    {t("reviewer.config.selected")}
                }
                RepoPicker { key: "{provider_key(current.provider)}", draft }
            }
            fieldset { class: "flex flex-col gap-4",
                legend { class: "mb-1 font-medium", {t("reviewer.config.defaults")} }
                div { class: "flex flex-col gap-1.5",
                    span { class: "text-sm font-medium", {t("reviewer.config.model")} }
                    match (current.defaults.model.clone(), default_model) {
                        (Some(model), _) => rsx! {
                            ModelFields {
                                catalog: catalog.clone(),
                                value: model,
                                onchange: move |m| draft.write().defaults.model = Some(m),
                            }
                            button {
                                r#type: "button",
                                class: "{OUTLINE} self-start",
                                onclick: move |_| draft.write().defaults.model = None,
                                {t("reviewer.config.useDefault")}
                            }
                        },
                        (None, Some(start)) => rsx! {
                            p { class: NOTE, {t("reviewer.config.defaultModel")} }
                            button {
                                r#type: "button",
                                class: "{OUTLINE} self-start",
                                onclick: move |_| draft.write().defaults.model = Some(start.clone()),
                                {t("reviewer.config.chooseModel")}
                            }
                        },
                        (None, None) => rsx! {
                            p { class: NOTE, {t("reviewer.config.defaultModel")} }
                        },
                    }
                }
                label { class: "flex flex-col gap-1.5",
                    span { class: "text-sm font-medium", {t("reviewer.config.gate")} }
                    select {
                        class: "{SELECT} w-56",
                        value: gate,
                        onchange: move |e| {
                            if let Some((g, ..)) = GATES.iter().find(|(_, v, _)| *v == e.value()) {
                                draft.write().defaults.gate = *g;
                            }
                        },
                        for (_ , value , key) in GATES {
                            option { value, selected: value == gate, {t(key)} }
                        }
                    }
                }
                label { class: "flex flex-col gap-1.5",
                    span { class: "text-sm font-medium", {t("reviewer.config.style")} }
                    select {
                        class: "{SELECT} w-56",
                        value: style,
                        onchange: move |e| {
                            if let Some((s, ..)) = STYLES.iter().find(|(_, v, _)| *v == e.value()) {
                                draft.write().defaults.style = *s;
                            }
                        },
                        for (_ , value , key) in STYLES {
                            option { value, selected: value == style, {t(key)} }
                        }
                    }
                }
                label { class: CHECK,
                    input {
                        r#type: "checkbox",
                        checked: current.defaults.use_review_md,
                        onchange: move |e| draft.write().defaults.use_review_md = e.checked(),
                    }
                    {t("reviewer.config.reviewMd")}
                }
                label { class: CHECK,
                    input {
                        r#type: "checkbox",
                        checked: current.defaults.skip_bot_prs,
                        onchange: move |e| draft.write().defaults.skip_bot_prs = e.checked(),
                    }
                    {t("reviewer.config.skipBots")}
                }
                label { class: CHECK,
                    input {
                        r#type: "checkbox",
                        checked: current.defaults.resolve_fixed_threads,
                        onchange: move |e| draft.write().defaults.resolve_fixed_threads = e.checked(),
                    }
                    {t("reviewer.config.resolveFixed")}
                }
                label { class: "flex flex-col gap-1.5",
                    span { class: "text-sm font-medium", {t("reviewer.config.guidelines")} }
                    span { class: SMALL, {t("reviewer.config.guidelinesHint")} }
                    textarea {
                        class: TEXTAREA,
                        value: "{guidelines}",
                        oninput: move |e| guidelines.set(e.value()),
                    }
                }
                label { class: "flex flex-col gap-1.5",
                    span { class: "text-sm font-medium", {t("reviewer.config.focus")} }
                    span { class: SMALL, {t("reviewer.config.focusHint")} }
                    input {
                        class: INPUT,
                        value: "{focus}",
                        oninput: move |e| focus.set(e.value()),
                    }
                }
                label { class: "flex flex-col gap-1.5",
                    span { class: "text-sm font-medium", {t("reviewer.config.skipped")} }
                    span { class: SMALL, {t("reviewer.config.skippedHint")} }
                    textarea {
                        class: TEXTAREA,
                        value: "{branches}",
                        oninput: move |e| branches.set(e.value()),
                    }
                }
            }
            OverridesEditor { draft, inherited, catalog: catalog.clone() }
            Failure { text: failure }
            div { class: "flex items-center gap-3",
                button { r#type: "submit", class: PRIMARY, disabled: busy(),
                    if busy() {
                        {t("reviewer.config.saving")}
                    } else {
                        {t("reviewer.config.save")}
                    }
                }
                if note() == Some(Ok(())) {
                    span { role: "status", class: NOTE, {t("reviewer.config.saved")} }
                }
            }
        }
    }
}

/// The repositories GitHub reaches, to pick from when the scope is
/// Selected, with a note to connect GitHub when it is not.
#[component]
fn RepoPicker(draft: Signal<ReviewerConfig>) -> Element {
    let mut draft = draft;
    let provider = draft.peek().provider;
    let gitlab = provider == ReviewProvider::Gitlab;
    let (found, _) =
        use_load::<ReviewRepos>(format!("{REPOS}?provider={}", provider_key(provider)));
    let mut query = use_signal(String::new);
    let current = draft();
    let selected = current.scope == ReviewScope::Selected;
    let found = found();
    let connect = matches!(&found, Load::Ready(r) if !r.connected);
    let error = match &found {
        Load::Ready(r) => r.error.clone(),
        Load::Failed(e) => Some(e.clone()),
        Load::Reading => None,
    };
    let repos = match &found {
        Load::Ready(r) => r.repos.clone(),
        _ => Vec::new(),
    };
    // Chosen repositories GitHub no longer lists stay visible, so they can
    // be taken off.
    let unlisted: Vec<String> = current
        .repos
        .iter()
        .filter(|name| !repos.iter().any(|r| &r.full_name == *name))
        .cloned()
        .collect();
    let shown: Vec<ReviewRepo> = matching(&repos, &query()).into_iter().cloned().collect();
    let count = current.repos.len().to_string();
    rsx! {
        if connect {
            div { class: "flex flex-wrap items-center gap-2 rounded-md border border-dashed p-3",
                if gitlab {
                    p { class: NOTE, {t("reviewer.config.connectGitlab")} }
                    Link {
                        class: OUTLINE,
                        to: Route::Settings { section: GITLAB_SETTINGS.into() },
                        {t("reviewer.config.connectGitlabLink")}
                    }
                } else {
                    p { class: NOTE, {t("reviewer.config.connect")} }
                    Link {
                        class: OUTLINE,
                        to: Route::Settings { section: GITHUB_SETTINGS.into() },
                        {t("reviewer.config.connectLink")}
                    }
                }
            }
        }
        if let Some(why) = error {
            p { role: "alert", class: "text-sm text-destructive",
                {tf("reviewer.config.reposFailed", &[("why", &why)])}
            }
        }
        if selected {
            div { class: "flex flex-col gap-2",
                div { class: "flex items-center justify-between gap-2",
                    input {
                        class: "{INPUT} max-w-xs",
                        r#type: "search",
                        "aria-label": t("reviewer.config.filter"),
                        placeholder: t("reviewer.config.filter"),
                        value: "{query}",
                        oninput: move |e| query.set(e.value()),
                    }
                    span { class: SMALL, {tf("reviewer.config.selectedCount", &[("count", &count)])} }
                }
                ul { class: "flex max-h-64 flex-col gap-1 overflow-y-auto rounded-md border p-2",
                    for name in unlisted {
                        li { key: "{name}",
                            label { class: CHECK,
                                input {
                                    r#type: "checkbox",
                                    checked: true,
                                    onchange: {
                                        let name = name.clone();
                                        move |_| draft.write().repos.retain(|r| r != &name)
                                    },
                                }
                                span { class: "font-mono text-xs", {name.clone()} }
                            }
                        }
                    }
                    for repo in shown {
                        li { key: "{repo.full_name}",
                            label { class: CHECK,
                                input {
                                    r#type: "checkbox",
                                    checked: current.repos.contains(&repo.full_name),
                                    onchange: {
                                        let name = repo.full_name.clone();
                                        move |e: FormEvent| {
                                            let mut config = draft.write();
                                            config.repos.retain(|r| r != &name);
                                            if e.checked() {
                                                config.repos.push(name.clone());
                                            }
                                        }
                                    },
                                }
                                span { class: "font-mono text-xs", {repo.full_name.clone()} }
                                if repo.private {
                                    span { class: SMALL, {t("reviewer.config.private")} }
                                }
                            }
                        }
                    }
                }
                if repos.is_empty() && !connect {
                    p { class: NOTE, {t("reviewer.config.noRepos")} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str) -> ReviewRepo {
        ReviewRepo {
            full_name: name.into(),
            private: false,
        }
    }

    #[test]
    fn lists_are_read_from_lines_and_commas() {
        assert_eq!(lines(" a/b \n\n c/d"), vec!["a/b", "c/d"]);
        assert_eq!(
            commas("security, tests,,\nperf"),
            vec!["security", "tests", "perf"]
        );
    }

    #[test]
    fn the_repository_filter_ignores_case() {
        let repos = [repo("acme/Web"), repo("acme/api")];
        let found: Vec<&str> = matching(&repos, "WEB")
            .iter()
            .map(|r| r.full_name.as_str())
            .collect();
        assert_eq!(found, vec!["acme/Web"]);
        assert_eq!(matching(&repos, " ").len(), 2);
    }

    #[test]
    fn the_form_says_what_stops_a_save() {
        let mut config = ReviewerConfig {
            enabled: true,
            scope: ReviewScope::Selected,
            ..Default::default()
        };
        assert_eq!(problem(&config, &[]), Some(t("reviewer.config.needRepo")));
        config.repos = vec!["acme/web".into()];
        assert_eq!(problem(&config, &[]), None);
        config.defaults.guideline_repos = vec!["handbook".into()];
        assert!(problem(&config, &[]).unwrap().contains("handbook"));
        config.defaults.guideline_repos.clear();
        assert!(problem(&config, &["a b".into()]).unwrap().contains("a b"));
        assert!(is_repo_name("a-b/c.d") && !is_repo_name("a/b/c"));
        assert!(is_name_for(ReviewProvider::Gitlab, "acme/team/web"));
        assert!(!is_name_for(ReviewProvider::Github, "acme/team/web"));
        assert!(!is_name_for(ReviewProvider::Gitlab, "acme//web"));
        config.overrides = vec![protocol::types::ReviewOverride {
            repo: "acme/web".into(),
            skipped_branches: Some(vec!["x y".into()]),
            ..Default::default()
        }];
        assert!(problem(&config, &[]).unwrap().contains("x y"));
    }
}
