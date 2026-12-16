//! The installed skills: each with its source, a switch that turns it on
//! or off, its files, its saved versions, and a delete that asks first. A
//! built-in skill cannot be deleted.

use dioxus::prelude::*;
use protocol::types::{
    FileContent, FileList, SetSkillEnabledRequest, Skill, SkillSource, SkillVersion,
    SkillVersionDetail,
};

use super::{Failure, GHOST, OUTLINE, Toggle};
use crate::host::use_host;
use crate::i18n::{date_time, t, tf};
use crate::markdown::{CodeCard, Markdown};
use crate::messages::host_error;
use crate::shell::encode;
use crate::views::diff::DiffView;
use crate::views::modal::{BUTTON, DANGER, Modal};

/// Where a skill comes from, as its row names it.
pub fn source_label(skill: &Skill) -> String {
    match (skill.source, &skill.project) {
        (SkillSource::Project, Some(project)) => tf(
            "settings.skillsSection.projectSource",
            &[("project", project)],
        ),
        (SkillSource::Project, None) => t("settings.skillSource.project"),
        (SkillSource::User, _) => t("settings.skillSource.user"),
        (SkillSource::BuiltIn, _) => t("settings.skillSource.builtIn"),
    }
}

/// The shade of the version that is open.
const PICKED: &str = "bg-muted";

fn skill_path(id: &str) -> String {
    format!("/api/skills/{}", encode(id))
}

#[component]
pub fn SkillsSection() -> Element {
    let host = use_host();
    let mut skills = use_signal(|| None::<Result<Vec<Skill>, String>>);
    let mut failure = use_signal(|| None::<String>);
    let mut opened = use_signal(|| None::<Skill>);
    let mut versions_of = use_signal(|| None::<Skill>);
    let mut deleting = use_signal(|| None::<Skill>);
    let mut busy = use_signal(|| false);
    let _read = use_resource({
        let host = host.clone();
        move || {
            let host = host.clone();
            async move {
                let found = host.get::<Vec<Skill>>("/api/skills").await;
                skills.set(Some(found.map_err(|e| host_error(&e))));
            }
        }
    });
    let all = match skills() {
        None => {
            return rsx! {
                p { class: "text-sm text-muted-foreground", {t("settings.skillsSection.loadingSkills")} }
            };
        }
        Some(Err(e)) => return rsx! { Failure { text: Some(e) } },
        Some(Ok(all)) => all,
    };
    if all.is_empty() {
        return rsx! {
            p { class: "text-sm text-muted-foreground", {t("settings.skillsSection.noSkillsYetAddA")} }
        };
    }
    let set_enabled = {
        let host = host.clone();
        move |id: String, enabled: bool| {
            let host = host.clone();
            failure.set(None);
            spawn(async move {
                let body = SetSkillEnabledRequest { enabled };
                match host.patch::<_, Skill>(&skill_path(&id), &body).await {
                    Ok(saved) => {
                        if let Some(Ok(list)) = skills.write().as_mut() {
                            for s in list.iter_mut().filter(|s| s.id == saved.id) {
                                *s = saved.clone();
                            }
                        }
                    }
                    Err(e) => failure.set(Some(host_error(&e))),
                }
            });
        }
    };
    let remove = move |skill: Skill| {
        let host = host.clone();
        busy.set(true);
        failure.set(None);
        spawn(async move {
            match host.delete(&skill_path(&skill.id)).await {
                Ok(()) => {
                    if let Some(Ok(list)) = skills.write().as_mut() {
                        list.retain(|s| s.id != skill.id);
                    }
                    if opened.peek().as_ref().is_some_and(|s| s.id == skill.id) {
                        opened.set(None);
                    }
                    if versions_of
                        .peek()
                        .as_ref()
                        .is_some_and(|s| s.id == skill.id)
                    {
                        versions_of.set(None);
                    }
                }
                Err(e) => failure.set(Some(host_error(&e))),
            }
            busy.set(false);
            deleting.set(None);
        });
    };
    rsx! {
        Failure { text: failure() }
        ul { aria_label: t("settings.skillsSection.skills"), class: "flex flex-col gap-2",
            for skill in all {
                li { key: "{skill.id}", class: "flex items-center gap-3 rounded-lg border p-3",
                    div { class: "min-w-0 flex-1",
                        p { class: "flex items-center gap-2 text-sm font-medium",
                            span { class: "truncate font-mono", "{skill.name}" }
                            span { class: "rounded-md bg-secondary px-1.5 py-0.5 text-xs font-normal text-secondary-foreground",
                                {source_label(&skill)}
                            }
                        }
                        p { class: "line-clamp-2 text-xs text-muted-foreground", "{skill.description}" }
                        p { class: "truncate text-xs text-muted-foreground", "{skill.path}" }
                    }
                    Toggle {
                        checked: skill.enabled,
                        label: tf("settings.skillsSection.useTheSkill", &[("name", &skill.name)]),
                        onchange: {
                            let mut set_enabled = set_enabled.clone();
                            let id = skill.id.clone();
                            move |on| set_enabled(id.clone(), on)
                        },
                    }
                    button {
                        class: OUTLINE,
                        onclick: {
                            let skill = skill.clone();
                            move |_| opened.set(Some(skill.clone()))
                        },
                        {t("common.open")}
                    }
                    if skill.source != SkillSource::BuiltIn {
                        button {
                            class: OUTLINE,
                            aria_label: tf("settings.skillsSection.versionsOfTheSkill", &[("name", &skill.name)]),
                            onclick: {
                                let skill = skill.clone();
                                move |_| versions_of.set(Some(skill.clone()))
                            },
                            {t("settings.skillsSection.versions")}
                        }
                        button {
                            class: OUTLINE,
                            aria_label: tf("settings.skillsSection.deleteTheSkill", &[("name", &skill.name)]),
                            onclick: {
                                let skill = skill.clone();
                                move |_| deleting.set(Some(skill.clone()))
                            },
                            {t("common.delete")}
                        }
                    }
                }
            }
        }
        if let Some(skill) = opened() {
            SkillFiles { key: "{skill.id}", skill, onclose: move |_| opened.set(None) }
        }
        if let Some(skill) = versions_of() {
            SkillVersions { key: "{skill.id}", skill, onclose: move |_| versions_of.set(None) }
        }
        if let Some(skill) = deleting() {
            Modal {
                title: tf("settings.skillsSection.deleteTheSkill2", &[("name", &skill.name)]),
                description: Some(tf("settings.skillsSection.thisRemovesItsFolderAnd", &[("path", &skill.path)])),
                onclose: move |_| deleting.set(None),
                footer: rsx! {
                    button { class: BUTTON, onclick: move |_| deleting.set(None), {t("common.cancel")} }
                    button {
                        class: DANGER,
                        disabled: busy(),
                        onclick: {
                            let mut remove = remove.clone();
                            move |_| remove(skill.clone())
                        },
                        {t("common.delete")}
                    }
                },
            }
        }
    }
}

/// The extension a path's code card colours by.
fn extension(path: &str) -> String {
    path.rsplit_once('.')
        .map(|(_, ext)| ext.to_owned())
        .unwrap_or_default()
}

/// A skill's files, `SKILL.md` first, the chosen one shown as Markdown or
/// code.
#[component]
fn SkillFiles(skill: Skill, onclose: EventHandler<()>) -> Element {
    let host = use_host();
    let mut path = use_signal(|| "SKILL.md".to_owned());
    let id = skill.id.clone();
    let files = use_resource({
        let host = host.clone();
        let id = id.clone();
        move || {
            let host = host.clone();
            let id = id.clone();
            async move {
                host.get::<FileList>(&format!("{}/files", skill_path(&id)))
                    .await
            }
        }
    });
    let content = use_resource(move || {
        let host = host.clone();
        let id = id.clone();
        let file = path();
        async move {
            host.get::<FileContent>(&format!("{}/file?path={}", skill_path(&id), encode(&file)))
                .await
                .map(|f| f.content)
                .map_err(|e| host_error(&e))
        }
    });
    let list = match &*files.read() {
        Some(Ok(list)) => list.files.clone(),
        _ => vec![],
    };
    let shown = path();
    let heading = format!("{}/{}", skill.path, shown);
    rsx! {
        section {
            aria_label: tf("settings.skillsSection.filesOfTheSkill", &[("name", &skill.name)]),
            class: "flex flex-col gap-2 rounded-lg border p-3",
            div { class: "flex items-center justify-between gap-2",
                h3 { class: "truncate font-mono text-sm", "{heading}" }
                button { class: GHOST, onclick: move |_| onclose.call(()), {t("common.close")} }
            }
            if list.len() > 1 {
                div { role: "tablist", aria_label: t("settings.skillsSection.skillFiles"), class: "flex flex-wrap gap-1",
                    for file in list {
                        button {
                            key: "{file}",
                            role: "tab",
                            aria_selected: file == shown,
                            class: if file == shown { "{GHOST} bg-secondary font-mono" } else { "{GHOST} font-mono" },
                            onclick: {
                                let file = file.clone();
                                move |_| path.set(file.clone())
                            },
                            "{file}"
                        }
                    }
                }
            }
            if let Some(Err(e)) = &*files.read() {
                Failure { text: Some(host_error(e)) }
            }
            match &*content.read() {
                Some(Err(e)) => rsx! { Failure { text: Some(e.clone()) } },
                Some(Ok(text)) => rsx! {
                    div { class: "max-h-[60vh] min-h-0 overflow-auto",
                        if shown.to_lowercase().ends_with(".md") {
                            Markdown { text: text.clone() }
                        } else {
                            CodeCard { code: text.clone(), lang: extension(&shown), default_wrap: true }
                        }
                    }
                },
                None => rsx! {},
            }
        }
    }
}

/// What saved a version, as its row says it.
pub fn origin(version: &SkillVersion, all: &[SkillVersion]) -> String {
    if let Some(from) = &version.restored_from {
        return match all.iter().find(|v| v.id == *from) {
            Some(from) => tf(
                "settings.skillVersions.restoredFrom",
                &[("when", &date_time(from.saved_at))],
            ),
            None => t("settings.skillVersions.restored"),
        };
    }
    if version.session_id.is_some() {
        let session = version
            .session_title
            .clone()
            .unwrap_or_else(|| t("settings.skillVersions.aDeletedSession"));
        return tf("settings.skillVersions.savedIn", &[("session", &session)]);
    }
    t("settings.skillVersions.original")
}

/// A skill's saved versions, newest first, each shown as a diff from the
/// one before it or from another the user picks. Restoring an earlier one
/// saves it as a new version.
#[component]
fn SkillVersions(skill: Skill, onclose: EventHandler<()>) -> Element {
    let host = use_host();
    let mut versions = use_signal(|| None::<Vec<SkillVersion>>);
    let mut chosen = use_signal(|| None::<String>);
    let mut against = use_signal(|| None::<String>);
    let mut failure = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut reload = use_signal(|| None::<String>);
    let mut again = use_signal(|| 0u32);
    let id = skill.id.clone();
    let _list = use_resource({
        let host = host.clone();
        let id = id.clone();
        move || {
            let _ = again();
            let host = host.clone();
            let id = id.clone();
            async move {
                match host
                    .get::<Vec<SkillVersion>>(&format!("{}/versions", skill_path(&id)))
                    .await
                {
                    Ok(found) => {
                        let select = reload
                            .peek()
                            .clone()
                            .or_else(|| found.last().map(|v| v.id.clone()));
                        chosen.set(select);
                        against.set(None);
                        versions.set(Some(found));
                    }
                    Err(e) => failure.set(Some(host_error(&e))),
                }
            }
        }
    });
    let detail = use_resource({
        let host = host.clone();
        let id = id.clone();
        move || {
            let host = host.clone();
            let id = id.clone();
            let version = chosen();
            let other = against();
            async move {
                let version = version?;
                let mut path = format!("{}/versions/{}", skill_path(&id), encode(&version));
                if let Some(other) = other {
                    path.push_str(&format!("?against={}", encode(&other)));
                }
                Some(
                    host.get::<SkillVersionDetail>(&path)
                        .await
                        .map_err(|e| host_error(&e)),
                )
            }
        }
    });
    let restore = move |version: String| {
        let host = host.clone();
        let id = id.clone();
        busy.set(true);
        failure.set(None);
        spawn(async move {
            let path = format!("{}/versions/{}/restore", skill_path(&id), encode(&version));
            match host
                .post::<_, SkillVersion>(&path, &serde_json::json!({}))
                .await
            {
                Ok(saved) => {
                    reload.set(Some(saved.id));
                    *again.write() += 1;
                }
                Err(e) => failure.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let all = versions().unwrap_or_default();
    let current = all.last().map(|v| v.id.clone());
    let newest_first: Vec<SkillVersion> = all.iter().rev().cloned().collect();
    let picked = chosen();
    let others: Vec<SkillVersion> = newest_first
        .iter()
        .filter(|v| Some(&v.id) != picked.as_ref())
        .cloned()
        .collect();
    let found = detail.read().clone().flatten();
    let compared = match (&against(), &found) {
        (Some(a), _) => a.clone(),
        (None, Some(Ok(d))) => d.compared_with.clone().unwrap_or_default(),
        _ => String::new(),
    };
    rsx! {
        section {
            aria_label: tf("settings.skillVersions.versionsOfTheSkill", &[("name", &skill.name)]),
            class: "flex flex-col gap-2 rounded-lg border p-3",
            div { class: "flex items-center justify-between gap-2",
                h3 { class: "truncate text-sm font-medium", {tf("settings.skillVersions.versionsOf", &[("name", &skill.name)])} }
                button { class: GHOST, onclick: move |_| onclose.call(()), {t("common.close")} }
            }
            Failure { text: failure() }
            if versions().is_some_and(|v| v.is_empty()) {
                p { class: "text-sm text-muted-foreground", {t("settings.skillVersions.noSavedVersionsYetEach")} }
            }
            if !all.is_empty() {
                div { class: "flex min-h-0 flex-col gap-3 md:flex-row",
                    ul { aria_label: t("settings.skillVersions.skillVersions"), class: "flex shrink-0 flex-col gap-1 md:w-64",
                        for version in newest_first.clone() {
                            {
                                let selected = picked.as_deref() == Some(version.id.as_str());
                                let shade = if selected { PICKED } else { "" };
                                let saved = date_time(version.saved_at);
                                let is_current = current.as_deref() == Some(version.id.as_str());
                                let came = origin(&version, &all);
                                let vid = version.id.clone();
                                let rid = version.id.clone();
                                let restore = restore.clone();
                                rsx! {
                                    li { key: "{version.id}",
                                        div { class: "flex items-center gap-2 rounded-md p-2 {shade}",
                                            button {
                                                r#type: "button",
                                                class: "min-w-0 flex-1 text-left",
                                                aria_current: selected,
                                                onclick: move |_| {
                                                    chosen.set(Some(vid.clone()));
                                                    against.set(None);
                                                },
                                                span { class: "flex items-center gap-2 text-sm",
                                                    "{saved}"
                                                    if is_current {
                                                        span { class: "rounded-md bg-secondary px-1.5 text-xs", {t("settings.skillVersions.current")} }
                                                    }
                                                }
                                                span { class: "block truncate text-xs text-muted-foreground", "{came}" }
                                            }
                                            if !is_current && skill.source != SkillSource::BuiltIn {
                                                button {
                                                    class: OUTLINE,
                                                    disabled: busy(),
                                                    aria_label: tf("settings.skillVersions.restoreTheVersionFrom", &[("value", &saved)]),
                                                    onclick: move |_| {
                                                        let mut restore = restore.clone();
                                                        restore(rid.clone())
                                                    },
                                                    {t("settings.skillVersions.restore")}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "flex min-w-0 flex-1 flex-col gap-2",
                        if !others.is_empty() {
                            label { class: "flex items-center gap-2 text-xs text-muted-foreground",
                                {t("settings.skillVersions.compareWith")}
                                select {
                                    class: "rounded-md border bg-background px-2 py-1 text-xs",
                                    value: "{compared}",
                                    onchange: move |e| {
                                        let value = e.value();
                                        against.set((!value.is_empty()).then_some(value));
                                    },
                                    if compared.is_empty() {
                                        option { value: "", {t("settings.skillVersions.nothing")} }
                                    }
                                    for v in others {
                                        option { key: "{v.id}", value: "{v.id}", selected: v.id == compared, {date_time(v.saved_at)} }
                                    }
                                }
                            }
                        }
                        match found {
                            Some(Ok(d)) => rsx! {
                                div { class: "max-h-[60vh] min-h-0 overflow-auto", DiffView { diff: d.diff } }
                            },
                            Some(Err(e)) => rsx! { Failure { text: Some(e) } },
                            None => rsx! {},
                        }
                    }
                }
            }
        }
    }
}
