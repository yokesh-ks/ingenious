//! Settings → Rules & Memory (PRD 2.0 §15): edit the global rules, the
//! personal preferences and each repository's own `AGENTS.md` without
//! opening the files, switch each on or off, and set how memory is kept.

use dioxus::prelude::*;
use protocol::types::{
    ImpactSettings, MemoryEntry, MemorySettings, ProjectRules, RuleText, RulesSettings,
    SaveMemoryEntry, SaveRule,
};

use super::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY, SELECT, Toggle, use_load};
use crate::host::use_host;
use crate::i18n::{relative, t, tf};
use crate::messages::host_error;
use crate::shell::encode;

const TEXTAREA: &str = "min-h-40 w-full rounded-md border border-input bg-transparent px-3 py-2 font-mono text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";

/// The longest memory may be kept, in days, as the host allows.
pub const MAX_RETENTION_DAYS: u32 = 3650;

/// The highest impact threshold the host accepts (#510).
pub const MAX_IMPACT_THRESHOLD: u32 = 10_000;

/// The impact threshold typed in the box, when the host accepts it.
pub fn impact_threshold(typed: &str) -> Option<u32> {
    typed
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|n| *n <= MAX_IMPACT_THRESHOLD)
}

/// The retention typed in the box, when it is a whole number of days the
/// host accepts.
pub fn retention(typed: &str) -> Option<u32> {
    typed
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|days| (1..=MAX_RETENTION_DAYS).contains(days))
}

#[component]
pub fn RulesMemorySection() -> Element {
    let (load, again) = use_load::<RulesSettings>("/api/settings/rules");
    let failure = use_signal(|| None::<String>);
    let settings = match load() {
        Load::Reading => {
            return rsx! {
                p { class: "text-sm text-muted-foreground", {t("settings.rules.loading")} }
            };
        }
        Load::Failed(text) => return rsx! { Failure { text } },
        Load::Ready(settings) => settings,
    };
    rsx! {
        p { class: "text-sm text-muted-foreground", {t("settings.rules.intro")} }
        Failure { text: failure() }
        RuleEditor {
            title: t("settings.rules.globalTitle"),
            hint: t("settings.rules.globalHint"),
            rule: settings.global.clone(),
            save_to: "/api/settings/rules/global".to_string(),
            failure,
            again,
        }
        RuleEditor {
            title: t("settings.rules.preferencesTitle"),
            hint: t("settings.rules.preferencesHint"),
            rule: settings.preferences.clone(),
            save_to: "/api/settings/rules/preferences".to_string(),
            failure,
            again,
        }
        RepositoryRules { projects: settings.projects.clone(), failure, again }
        MemoryCard { memory: settings.memory.clone(), failure, again }
        MemoryEntries {}
        ImpactCard { impact: settings.impact.clone(), failure, again }
    }
}

// i18n: not translatable (API path)
const ENTRIES: &str = "/api/settings/memory/entries";

/// Where one entry is changed or deleted.
fn entry_path(id: &str) -> String {
    format!("{ENTRIES}/{}", encode(id))
}

/// What the agent keeps between sessions (#508): read, add, edit, delete.
#[component]
fn MemoryEntries() -> Element {
    let host = use_host();
    let (load, mut again) = use_load::<Vec<MemoryEntry>>(ENTRIES);
    let mut draft = use_signal(String::new);
    let mut failure = use_signal(|| None::<String>);
    let add = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let body = SaveMemoryEntry {
            text: draft().trim().to_string(),
        };
        failure.set(None);
        spawn(async move {
            match host.post::<_, MemoryEntry>(ENTRIES, &body).await {
                Ok(_) => {
                    draft.set(String::new());
                    again += 1;
                }
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        section {
            aria_label: t("settings.rules.entriesTitle"),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            h3 { class: "text-sm font-semibold", {t("settings.rules.entriesTitle")} }
            p { class: "text-xs text-muted-foreground", {t("settings.rules.entriesHint")} }
            form { class: "flex gap-2", onsubmit: add,
                input {
                    class: INPUT,
                    aria_label: t("settings.rules.entryNew"),
                    placeholder: t("settings.rules.entryPlaceholder"),
                    value: "{draft}",
                    oninput: move |e| draft.set(e.value()),
                }
                button {
                    r#type: "submit",
                    class: PRIMARY,
                    disabled: draft().trim().is_empty(),
                    {t("settings.rules.entryAdd")}
                }
            }
            Failure { text: failure() }
            match load() {
                Load::Reading => rsx! { p { class: "text-sm text-muted-foreground", {t("common.loading")} } },
                Load::Failed(text) => rsx! { Failure { text } },
                Load::Ready(entries) if entries.is_empty() => rsx! {
                    p { class: "text-sm text-muted-foreground", {t("settings.rules.entriesNone")} }
                },
                Load::Ready(entries) => rsx! {
                    ul { class: "flex flex-col divide-y",
                        for entry in entries {
                            EntryRow { key: "{entry.id}", entry, failure, again }
                        }
                    }
                },
            }
        }
    }
}

/// Who kept an entry and when.
fn entry_origin(entry: &MemoryEntry) -> String {
    let when = relative(entry.updated_at);
    if entry.session_id.is_some() {
        tf("settings.rules.entryByAgent", &[("when", &when)])
    } else {
        tf("settings.rules.entryByYou", &[("when", &when)])
    }
}

/// One memory entry with Edit and Delete. `base` is where entries are
/// changed, Settings' own list when it is not given.
#[component]
pub(crate) fn EntryRow(
    entry: MemoryEntry,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
    #[props(default)] base: Option<String>,
) -> Element {
    let host = use_host();
    let mut editing = use_signal(|| None::<String>);
    let path = match base {
        Some(base) => format!("{base}/{}", encode(&entry.id)),
        None => entry_path(&entry.id),
    };
    let save_host = host.clone();
    let save_path = path.clone();
    let save = move |e: FormEvent| {
        e.prevent_default();
        let Some(text) = editing() else { return };
        let host = save_host.clone();
        let path = save_path.clone();
        let mut failure = failure;
        let mut again = again;
        failure.set(None);
        spawn(async move {
            let body = SaveMemoryEntry {
                text: text.trim().to_string(),
            };
            match host.put::<_, MemoryEntry>(&path, &body).await {
                Ok(_) => {
                    editing.set(None);
                    again += 1;
                }
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    let remove = move |_| {
        let host = host.clone();
        let path = path.clone();
        let mut failure = failure;
        let mut again = again;
        failure.set(None);
        spawn(async move {
            match host.delete(&path).await {
                Ok(()) => again += 1,
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    let text = entry.text.clone();
    rsx! {
        li { "data-memory-entry": "{entry.id}", class: "flex flex-col gap-2 py-2",
            if let Some(draft) = editing() {
                form { class: "flex gap-2", onsubmit: save,
                    input {
                        class: INPUT,
                        aria_label: t("settings.rules.entryEdit"),
                        value: "{draft}",
                        oninput: move |e| editing.set(Some(e.value())),
                    }
                    button {
                        r#type: "submit",
                        class: PRIMARY,
                        disabled: draft.trim().is_empty(),
                        {t("settings.rules.save")}
                    }
                    button {
                        r#type: "button",
                        class: GHOST,
                        onclick: move |_| editing.set(None),
                        {t("settings.rules.entryCancel")}
                    }
                }
            } else {
                div { class: "flex items-start justify-between gap-3",
                    div { class: "min-w-0",
                        p { class: "text-sm break-words", "{entry.text}" }
                        p { class: "text-xs text-muted-foreground", {entry_origin(&entry)} }
                    }
                    div { class: "flex shrink-0 gap-2",
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            onclick: move |_| editing.set(Some(text.clone())),
                            {t("settings.rules.entryEdit")}
                        }
                        button {
                            r#type: "button",
                            class: DANGER,
                            onclick: remove,
                            {t("settings.rules.entryDelete")}
                        }
                    }
                }
            }
        }
    }
}

/// One instructions file: its text, its switch and Save.
#[component]
fn RuleEditor(
    title: String,
    hint: String,
    rule: RuleText,
    save_to: String,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
) -> Element {
    let host = use_host();
    let mut draft = use_signal(|| rule.text.clone());
    let mut saved = use_signal(|| false);
    let changed = draft() != rule.text;
    let mut save = move |enabled: bool| {
        let host = host.clone();
        let path = save_to.clone();
        let mut failure = failure;
        let mut again = again;
        failure.set(None);
        saved.set(false);
        let body = SaveRule {
            text: draft(),
            enabled,
        };
        spawn(async move {
            match host.put::<_, RulesSettings>(&path, &body).await {
                Ok(_) => {
                    saved.set(true);
                    again += 1;
                }
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    let toggle = save.clone();
    rsx! {
        section {
            aria_label: title.clone(),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            div { class: "flex items-start justify-between gap-3",
                div { class: "min-w-0",
                    h3 { class: "text-sm font-semibold", "{title}" }
                    p { class: "text-xs text-muted-foreground", "{hint}" }
                }
                Toggle {
                    checked: rule.enabled,
                    label: tf("settings.rules.useAria", &[("name", &title)]),
                    onchange: toggle,
                }
            }
            textarea {
                class: TEXTAREA,
                aria_label: title.clone(),
                spellcheck: "false",
                value: "{draft}",
                oninput: move |e| {
                    saved.set(false);
                    draft.set(e.value());
                },
            }
            div { class: "flex items-center justify-between gap-3",
                code { class: "min-w-0 truncate text-xs text-muted-foreground", "{rule.path}" }
                div { class: "flex shrink-0 items-center gap-2",
                    if saved() && !changed {
                        span { class: "text-xs text-muted-foreground", aria_live: "polite",
                            {t("settings.rules.saved")}
                        }
                    }
                    button {
                        r#type: "button",
                        class: PRIMARY,
                        disabled: !changed,
                        onclick: move |_| save(rule.enabled),
                        {t("settings.rules.save")}
                    }
                }
            }
        }
    }
}

/// A repository picker and the chosen repository's own `AGENTS.md`.
#[component]
fn RepositoryRules(
    projects: Vec<ProjectRules>,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
) -> Element {
    let mut chosen = use_signal(|| projects.first().map(|p| p.project_id.clone()));
    let current = chosen()
        .and_then(|id| projects.iter().find(|p| p.project_id == id).cloned())
        .or_else(|| projects.first().cloned());
    rsx! {
        section {
            aria_label: t("settings.rules.repositoriesTitle"),
            class: "flex flex-col gap-3",
            h3 { class: "text-sm font-semibold", {t("settings.rules.repositoriesTitle")} }
            if projects.is_empty() {
                p { class: "text-xs text-muted-foreground", {t("settings.rules.noRepositories")} }
            } else {
                label { class: "flex max-w-sm flex-col gap-1 text-sm",
                    {t("settings.rules.repository")}
                    select {
                        class: SELECT,
                        onchange: move |e| chosen.set(Some(e.value())),
                        for project in projects.iter() {
                            option {
                                key: "{project.project_id}",
                                value: "{project.project_id}",
                                selected: current.as_ref().is_some_and(|c| c.project_id == project.project_id),
                                "{project.name}"
                            }
                        }
                    }
                }
            }
            if let Some(project) = current {
                RuleEditor {
                    key: "{project.project_id}",
                    title: tf("settings.rules.repositoryTitle", &[("name", &project.name)]),
                    hint: t("settings.rules.repositoryHint"),
                    rule: RuleText {
                        text: project.text.clone(),
                        enabled: project.enabled,
                        path: project.path.clone(),
                    },
                    save_to: format!("/api/settings/rules/projects/{}", encode(&project.project_id)),
                    failure,
                    again,
                }
            }
        }
    }
}

/// Memory nudges and how long memory is kept.
#[component]
fn MemoryCard(
    memory: MemorySettings,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
) -> Element {
    let host = use_host();
    let mut days = use_signal(|| memory.retention_days.to_string());
    let valid = retention(&days());
    let save = move |nudges: bool, retention_days: u32| {
        let host = host.clone();
        let mut failure = failure;
        let mut again = again;
        failure.set(None);
        spawn(async move {
            let body = MemorySettings {
                nudges,
                retention_days,
            };
            match host
                .put::<_, RulesSettings>("/api/settings/memory", &body)
                .await
            {
                Ok(_) => again += 1,
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    let nudge = save.clone();
    let kept = memory.retention_days;
    let max = MAX_RETENTION_DAYS.to_string();
    rsx! {
        section {
            aria_label: t("settings.rules.memoryTitle"),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            h3 { class: "text-sm font-semibold", {t("settings.rules.memoryTitle")} }
            div { class: "flex items-start justify-between gap-3",
                div { class: "min-w-0",
                    p { class: "text-sm", {t("settings.rules.nudges")} }
                    p { class: "text-xs text-muted-foreground", {t("settings.rules.nudgesHint")} }
                }
                Toggle {
                    checked: memory.nudges,
                    label: t("settings.rules.nudges"),
                    onchange: move |on| nudge(on, kept),
                }
            }
            form {
                class: "flex flex-col gap-1",
                onsubmit: move |e: FormEvent| {
                    e.prevent_default();
                    if let Some(retention_days) = retention(&days()) {
                        save(memory.nudges, retention_days);
                    }
                },
                label { class: "text-sm", r#for: "memory-retention", {t("settings.rules.retention")} }
                div { class: "flex max-w-xs gap-2",
                    input {
                        id: "memory-retention",
                        class: INPUT,
                        r#type: "number",
                        min: "1",
                        max: "{max}",
                        value: "{days}",
                        oninput: move |e| days.set(e.value()),
                    }
                    button {
                        r#type: "submit",
                        class: PRIMARY,
                        disabled: valid.is_none() || valid == Some(kept),
                        {t("settings.rules.save")}
                    }
                }
                p {
                    class: "text-xs",
                    class: if valid.is_none() { "text-destructive" } else { "text-muted-foreground" },
                    if valid.is_none() {
                        {tf("settings.rules.retentionInvalid", &[("max", &max)])}
                    } else {
                        {t("settings.rules.retentionHint")}
                    }
                }
            }
        }
    }
}

/// How many importing files an edit may touch before the agent lists
/// them and says its plan first (#510).
#[component]
fn ImpactCard(
    impact: ImpactSettings,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
) -> Element {
    let host = use_host();
    let mut typed = use_signal(|| impact.threshold.to_string());
    let valid = impact_threshold(&typed());
    let kept = impact.threshold;
    let max = MAX_IMPACT_THRESHOLD.to_string();
    let save = move |e: FormEvent| {
        e.prevent_default();
        let Some(threshold) = impact_threshold(&typed()) else {
            return;
        };
        let host = host.clone();
        let mut failure = failure;
        let mut again = again;
        failure.set(None);
        spawn(async move {
            let body = ImpactSettings { threshold };
            match host
                .put::<_, RulesSettings>("/api/settings/impact", &body)
                .await
            {
                Ok(_) => again += 1,
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        section {
            aria_label: t("settings.rules.impactTitle"),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            h3 { class: "text-sm font-semibold", {t("settings.rules.impactTitle")} }
            form { class: "flex flex-col gap-1", onsubmit: save,
                label { class: "text-sm", r#for: "impact-threshold", {t("settings.rules.impactThreshold")} }
                div { class: "flex max-w-xs gap-2",
                    input {
                        id: "impact-threshold",
                        class: INPUT,
                        r#type: "number",
                        min: "0",
                        max: "{max}",
                        value: "{typed}",
                        oninput: move |e| typed.set(e.value()),
                    }
                    button {
                        r#type: "submit",
                        class: PRIMARY,
                        disabled: valid.is_none() || valid == Some(kept),
                        {t("settings.rules.save")}
                    }
                }
                p {
                    class: "text-xs",
                    class: if valid.is_none() { "text-destructive" } else { "text-muted-foreground" },
                    if valid.is_none() {
                        {tf("settings.rules.impactInvalid", &[("max", &max)])}
                    } else {
                        {t("settings.rules.impactHint")}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::dioxus_core::NoOpMutations;

    fn render(view: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(view);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn retention_takes_whole_days_in_range() {
        assert_eq!(retention(" 30 "), Some(30));
        assert_eq!(retention("0"), None);
        assert_eq!(retention("3651"), None);
        assert_eq!(retention("1.5"), None);
        assert_eq!(retention(""), None);
    }

    #[test]
    fn an_editor_shows_its_text_switch_and_file() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None);
            let again = use_signal(|| 0);
            rsx! {
                RuleEditor {
                    title: "Global rules".to_string(),
                    hint: String::new(),
                    rule: RuleText {
                        text: "Use British spelling.".into(),
                        enabled: false,
                        path: "/data/AGENTS.md".into(),
                    },
                    save_to: "/api/settings/rules/global".to_string(),
                    failure,
                    again,
                }
            }
        }
        let html = render(view);
        assert!(html.contains("Use British spelling."), "{html}");
        assert!(html.contains("/data/AGENTS.md"));
        assert!(html.contains("aria-checked=\"false\""));
        assert!(html.contains("disabled"), "nothing to save yet");
    }

    #[test]
    fn repositories_are_picked_one_at_a_time() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None);
            let again = use_signal(|| 0);
            let repo = |id: &str, name: &str, text: &str| ProjectRules {
                project_id: id.into(),
                name: name.into(),
                path: format!("/src/{name}/AGENTS.md"),
                text: text.into(),
                enabled: true,
            };
            let projects = vec![
                repo("p1", "shop", "Run the tests."),
                repo("p2", "blog", "Other."),
            ];
            rsx! { RepositoryRules { projects, failure, again } }
        }
        let html = render(view);
        assert!(html.contains("Run the tests."), "{html}");
        assert!(
            !html.contains("Other."),
            "only the chosen repository is shown"
        );
        assert!(html.contains(">blog<"));
    }

    #[test]
    fn an_entry_shows_its_text_and_who_kept_it() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None);
            let again = use_signal(|| 0);
            let entry = MemoryEntry {
                id: "m1".into(),
                text: "Prefers pnpm over npm".into(),
                session_id: Some("s1".into()),
                created_at: 0,
                updated_at: 0,
            };
            rsx! { EntryRow { entry, failure, again } }
        }
        let html = render(view);
        assert!(html.contains("Prefers pnpm over npm"), "{html}");
        assert!(html.contains("data-memory-entry=\"m1\""), "{html}");
        assert!(html.contains(&t("settings.rules.entryDelete")), "{html}");
        assert_eq!(entry_path("a b"), "/api/settings/memory/entries/a%20b");
    }

    #[test]
    fn the_memory_card_shows_nudges_and_retention() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None);
            let again = use_signal(|| 0);
            let memory = MemorySettings {
                nudges: true,
                retention_days: 90,
            };
            rsx! { MemoryCard { memory, failure, again } }
        }
        let html = render(view);
        assert!(html.contains(&t("settings.rules.nudges")), "{html}");
        assert!(html.contains("value=\"90\""));
    }

    #[test]
    fn the_impact_card_shows_the_threshold() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None);
            let again = use_signal(|| 0);
            let impact = ImpactSettings { threshold: 12 };
            rsx! { ImpactCard { impact, failure, again } }
        }
        let html = render(view);
        assert!(
            html.contains(&t("settings.rules.impactThreshold")),
            "{html}"
        );
        assert!(html.contains("value=\"12\""));
        assert_eq!(impact_threshold(" 0 "), Some(0));
        assert_eq!(impact_threshold("10001"), None);
        assert_eq!(impact_threshold("x"), None);
    }
}
