//! The playbook gallery (#612): bundled playbooks and those of installed
//! packages, with search. Each one can be started in a repository.

use dioxus::prelude::*;
use protocol::types::{GalleryPlaybook, PlaybookRun, Project};

use super::runner::{BADGE, NOTE, SMALL, StartRun};
use crate::i18n::{t, tn};
use crate::settings::{GHOST, INPUT, OUTLINE};

/// True when every word of `query` is in the playbook's title, name,
/// description, tags or package name, ignoring case. An empty query
/// matches everything.
pub fn matches(entry: &GalleryPlaybook, query: &str) -> bool {
    let p = &entry.playbook;
    let haystack = format!(
        "{} {} {} {} {}",
        p.title,
        p.name,
        p.description,
        p.tags.join(" "),
        entry.package_name.as_deref().unwrap_or_default()
    )
    .to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| haystack.contains(word))
}

/// A gallery entry's key: its package and name.
pub fn key_of(entry: &GalleryPlaybook) -> String {
    format!(
        "{}/{}",
        entry.package_id.as_deref().unwrap_or_default(),
        entry.playbook.name
    )
}

#[component]
pub fn Gallery(
    playbooks: Vec<GalleryPlaybook>,
    projects: Vec<Project>,
    on_start: EventHandler<PlaybookRun>,
) -> Element {
    let mut query = use_signal(String::new);
    let mut open = use_signal(|| None::<String>);
    let shown: Vec<GalleryPlaybook> = playbooks
        .iter()
        .filter(|p| matches(p, &query()))
        .cloned()
        .collect();
    rsx! {
        section { "aria-labelledby": "gallery-title", class: "flex flex-col gap-3",
            div { class: "flex flex-wrap items-center gap-3",
                h2 { id: "gallery-title", class: "text-lg font-semibold", {t("playbooks.gallery")} }
                input {
                    class: "{INPUT} ml-auto max-w-xs",
                    r#type: "search",
                    "aria-label": t("playbooks.search"),
                    placeholder: t("playbooks.search"),
                    value: "{query}",
                    oninput: move |e| query.set(e.value()),
                }
            }
            if shown.is_empty() {
                p { class: NOTE, {t("playbooks.noMatch")} }
            }
            ul { class: "grid gap-3 sm:grid-cols-2",
                for entry in shown {
                    li { key: "{key_of(&entry)}", class: "flex flex-col gap-2 rounded-md border p-3",
                        div { class: "flex flex-wrap items-center gap-2",
                            span { class: "font-medium", {entry.playbook.title.clone()} }
                            span { class: "{BADGE} bg-secondary text-secondary-foreground",
                                {entry.package_name.clone().unwrap_or_else(|| t("playbooks.bundled"))}
                            }
                        }
                        p { class: "text-sm", {entry.playbook.description.clone()} }
                        div { class: "flex flex-wrap items-center gap-2",
                            span { class: SMALL, {tn("playbooks.steps", entry.playbook.steps.len() as i64, &[])} }
                            if entry.playbook.steps.iter().any(|s| s.risky) {
                                span { class: SMALL,
                                    {tn("playbooks.riskySteps", entry.playbook.steps.iter().filter(|s| s.risky).count() as i64, &[])}
                                }
                            }
                            for tag in entry.playbook.tags.iter() {
                                span { key: "{tag}", class: "{BADGE} bg-muted text-muted-foreground", {tag.clone()} }
                            }
                        }
                        if open() == Some(key_of(&entry)) {
                            StartRun {
                                name: entry.playbook.name.clone(),
                                package_id: entry.package_id.clone(),
                                projects: projects.clone(),
                                on_start: move |run| {
                                    open.set(None);
                                    on_start.call(run);
                                },
                            }
                            button { class: GHOST, r#type: "button", onclick: move |_| open.set(None),
                                {t("common.cancel")}
                            }
                        } else {
                            div {
                                button {
                                    class: OUTLINE,
                                    r#type: "button",
                                    onclick: {
                                        let key = key_of(&entry);
                                        move |_| open.set(Some(key.clone()))
                                    },
                                    {t("playbooks.run")}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::Playbook;

    fn entry(title: &str, tags: &[&str], package: Option<&str>) -> GalleryPlaybook {
        GalleryPlaybook {
            playbook: Playbook {
                name: title.to_lowercase().replace(' ', "-"),
                title: title.into(),
                description: "Reads the overnight mail.".into(),
                version: 1,
                tags: tags.iter().map(|t| (*t).into()).collect(),
                overview: String::new(),
                steps: Vec::new(),
            },
            package_id: package.map(|p| format!("local.{p}")),
            package_name: package.map(str::to_string),
        }
    }

    #[test]
    fn search_matches_every_word_in_any_field() {
        let triage = entry("Morning Triage", &["daily"], None);
        let notes = entry("Release Notes", &["git"], Some("acme-tools"));
        assert!(matches(&triage, ""));
        assert!(matches(&triage, "  "));
        assert!(matches(&triage, "MORNING"));
        assert!(matches(&triage, "daily overnight"));
        assert!(!matches(&triage, "daily git"));
        assert!(matches(&notes, "acme"));
        assert!(matches(&notes, "release-notes"));
        assert!(!matches(&notes, "morning"));
        assert_eq!(key_of(&triage), "/morning-triage");
        assert_eq!(key_of(&notes), "local.acme-tools/release-notes");
    }
}
