//! Reviewer → Memory (#541): entries by type and source, for every
//! repository or one, with create, edit, delete, bulk clear, search,
//! filters, whether reviews use memory, and retention limits.

use dioxus::prelude::*;
use protocol::types::{
    ReviewImport, ReviewImportState, ReviewMemory, ReviewMemoryClear, ReviewMemoryCleared,
    ReviewMemoryInput, ReviewMemoryKind, ReviewMemorySettings, ReviewMemorySource,
    ReviewMemorySync, ReviewRepos,
};

use crate::host::use_host;
use crate::i18n::{count, relative, t, tf, tn};
use crate::messages::host_error;
use crate::settings::{
    DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY, SELECT, Toggle, use_load,
};
use crate::shell::encode;

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const AREA: &str = "min-h-20 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";
const MEMORY: &str = "/api/reviewer/memory";
const SETTINGS: &str = "/api/reviewer/memory/settings";
const SYNC: &str = "/api/reviewer/memory/sync";
/// The scope value for entries that apply to every repository.
pub const GLOBAL: &str = "global";

pub const KINDS: [(ReviewMemoryKind, &str, &str); 3] = [
    (
        ReviewMemoryKind::Convention,
        "convention",
        "reviewer.memory.kind.convention",
    ),
    (
        ReviewMemoryKind::Architecture,
        "architecture",
        "reviewer.memory.kind.architecture",
    ),
    (
        ReviewMemoryKind::Feedback,
        "feedback",
        "reviewer.memory.kind.feedback",
    ),
];

pub const SOURCES: [(ReviewMemorySource, &str, &str); 3] = [
    (
        ReviewMemorySource::Human,
        "human",
        "reviewer.memory.source.human",
    ),
    (
        ReviewMemorySource::Thread,
        "thread",
        "reviewer.memory.source.thread",
    ),
    (
        ReviewMemorySource::ReviewMd,
        "review_md",
        "reviewer.memory.source.reviewMd",
    ),
];

pub fn kind_key(kind: ReviewMemoryKind) -> &'static str {
    KINDS
        .iter()
        .find(|(k, _, _)| *k == kind)
        .map_or("", |(_, _, key)| key)
}

pub fn source_key(source: ReviewMemorySource) -> &'static str {
    SOURCES
        .iter()
        .find(|(s, _, _)| *s == source)
        .map_or("", |(_, _, key)| key)
}

fn kind_of(value: &str) -> Option<ReviewMemoryKind> {
    KINDS
        .iter()
        .find(|(_, v, _)| *v == value)
        .map(|(k, _, _)| *k)
}

fn source_of(value: &str) -> Option<ReviewMemorySource> {
    SOURCES
        .iter()
        .find(|(_, v, _)| *v == value)
        .map(|(s, _, _)| *s)
}

/// The filters the list and a bulk clear use; empty matches any.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filters {
    /// Empty for every entry, [`GLOBAL`], or `owner/name`.
    pub scope: String,
    pub kind: String,
    pub source: String,
    pub query: String,
}

impl Filters {
    /// The list's path with these filters.
    pub fn path(&self) -> String {
        let parts: Vec<String> = [
            ("scope", self.scope.trim()),
            ("kind", self.kind.as_str()),
            ("source", self.source.as_str()),
            ("q", self.query.trim()),
        ]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| format!("{name}={}", encode(value)))
        .collect();
        if parts.is_empty() {
            MEMORY.to_string()
        } else {
            format!("{MEMORY}?{}", parts.join("&"))
        }
    }

    /// The bulk clear that deletes what the list shows.
    pub fn clear(&self) -> ReviewMemoryClear {
        let some = |text: &str| Some(text.trim().to_string()).filter(|t| !t.is_empty());
        ReviewMemoryClear {
            scope: some(&self.scope),
            kind: kind_of(&self.kind),
            source: source_of(&self.source),
            query: some(&self.query),
        }
    }

    pub fn any(&self) -> bool {
        *self != Self::default()
    }
}

/// The repositories to offer as scopes: those GitHub lists and those
/// entries already use, sorted, once each.
pub fn scope_choices(listed: &[String], entries: &[ReviewMemory]) -> Vec<String> {
    let mut all: Vec<String> = listed
        .iter()
        .cloned()
        .chain(entries.iter().filter_map(|e| e.repo.clone()))
        .collect();
    all.sort_by_key(|name| name.to_lowercase());
    all.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    all
}

pub fn import_key(state: ReviewImportState) -> &'static str {
    match state {
        ReviewImportState::Imported => "reviewer.memory.sync.imported",
        ReviewImportState::Unchanged => "reviewer.memory.sync.unchanged",
        ReviewImportState::Missing => "reviewer.memory.sync.missing",
        ReviewImportState::Failed => "reviewer.memory.sync.failed",
    }
}

/// One import as its row reads: its state, then how many entries it made.
pub fn import_text(import: &ReviewImport) -> String {
    let state = t(import_key(import.state));
    match import.state {
        ReviewImportState::Imported | ReviewImportState::Unchanged => tf(
            "reviewer.memory.sync.withEntries",
            &[
                ("state", &state),
                (
                    "entries",
                    &tn(
                        "reviewer.memory.sync.entries",
                        i64::from(import.entries),
                        &[("count", &count(u64::from(import.entries)))],
                    ),
                ),
            ],
        ),
        _ => state,
    }
}

fn scope_text(repo: &Option<String>) -> String {
    repo.clone()
        .unwrap_or_else(|| t("reviewer.memory.everyRepo"))
}

#[component]
pub fn MemorySection() -> Element {
    let host = use_host();
    let mut filters = use_signal(Filters::default);
    let mut again = use_signal(|| 0u32);
    let mut entries = use_signal(|| Load::<Vec<ReviewMemory>>::Reading);
    let mut confirm = use_signal(|| false);
    let mut notice = use_signal(|| None::<String>);
    let mut failure = use_signal(|| None::<String>);
    let (repos, _) = use_load::<ReviewRepos>("/api/reviewer/repos");
    {
        let host = host.clone();
        let _read = use_resource(move || {
            let _ = again();
            let path = filters().path();
            let host = host.clone();
            async move {
                entries.set(match host.get::<Vec<ReviewMemory>>(&path).await {
                    Ok(found) => Load::Ready(found),
                    Err(e) => Load::Failed(host_error(&e)),
                });
            }
        });
    }
    let listed: Vec<String> = match repos() {
        Load::Ready(found) => found.repos.into_iter().map(|r| r.full_name).collect(),
        _ => Vec::new(),
    };
    let shown = match entries() {
        Load::Ready(found) => found,
        _ => Vec::new(),
    };
    let choices = scope_choices(&listed, &shown);
    let changed = move |_: ()| {
        notice.set(None);
        again.set(again() + 1);
    };
    let current = filters();
    let clear_label = if current.any() {
        tn(
            "reviewer.memory.clearMatching",
            shown.len() as i64,
            &[("count", &count(shown.len() as u64))],
        )
    } else {
        tn(
            "reviewer.memory.clearAll",
            shown.len() as i64,
            &[("count", &count(shown.len() as u64))],
        )
    };

    rsx! {
        section { "aria-label": t("reviewer.memory.title"), class: "flex flex-col gap-4",
            MemorySettingsForm {}
            SyncPanel { onsynced: changed }
            div { class: "flex flex-col gap-2 rounded-md border p-3",
                h3 { class: "text-sm font-medium", {t("reviewer.memory.add")} }
                EntryForm {
                    initial: ReviewMemoryInput::default(),
                    choices: choices.clone(),
                    submit: t("reviewer.memory.addButton"),
                    onsubmit: {
                        let host = host.clone();
                        move |input: ReviewMemoryInput| {
                            let host = host.clone();
                            async move {
                                match host.post::<_, ReviewMemory>(MEMORY, &input).await {
                                    Ok(_) => {
                                        failure.set(None);
                                        notice.set(None);
                                        again.set(again() + 1);
                                    }
                                    Err(e) => failure.set(Some(host_error(&e))),
                                }
                            }
                        }
                    },
                    oncancel: None,
                }
            }
            div { class: "flex flex-wrap items-end gap-3",
                label { class: "flex min-w-48 flex-1 flex-col gap-1",
                    span { class: SMALL, {t("reviewer.memory.search")} }
                    input {
                        class: INPUT,
                        r#type: "search",
                        value: "{current.query}",
                        oninput: move |e| filters.with_mut(|f| f.query = e.value()),
                    }
                }
                label { class: "flex flex-col gap-1",
                    span { class: SMALL, {t("reviewer.memory.scope")} }
                    select {
                        class: "{SELECT} w-48",
                        onchange: move |e| filters.with_mut(|f| f.scope = e.value()),
                        option { value: "", selected: current.scope.is_empty(), {t("reviewer.memory.allScopes")} }
                        option { value: GLOBAL, selected: current.scope == GLOBAL, {t("reviewer.memory.everyRepo")} }
                        for name in choices.clone() {
                            option { value: "{name}", selected: current.scope == name, {name.clone()} }
                        }
                    }
                }
                label { class: "flex flex-col gap-1",
                    span { class: SMALL, {t("reviewer.memory.kind")} }
                    select {
                        class: "{SELECT} w-40",
                        onchange: move |e| filters.with_mut(|f| f.kind = e.value()),
                        option { value: "", selected: current.kind.is_empty(), {t("reviewer.memory.allKinds")} }
                        for (_ , value , key) in KINDS {
                            option { value, selected: current.kind == value, {t(key)} }
                        }
                    }
                }
                label { class: "flex flex-col gap-1",
                    span { class: SMALL, {t("reviewer.memory.source")} }
                    select {
                        class: "{SELECT} w-44",
                        onchange: move |e| filters.with_mut(|f| f.source = e.value()),
                        option { value: "", selected: current.source.is_empty(), {t("reviewer.memory.allSources")} }
                        for (_ , value , key) in SOURCES {
                            option { value, selected: current.source == value, {t(key)} }
                        }
                    }
                }
            }
            div { class: "flex flex-wrap items-center gap-2",
                if confirm() {
                    span { class: "text-sm", {t("reviewer.memory.clearConfirm")} }
                    button {
                        r#type: "button",
                        class: DANGER,
                        onclick: {
                            let host = host.clone();
                            move |_| {
                                let host = host.clone();
                                let body = filters().clear();
                                async move {
                                    confirm.set(false);
                                    match host
                                        .post::<_, ReviewMemoryCleared>(&format!("{MEMORY}/clear"), &body)
                                        .await
                                    {
                                        Ok(done) => {
                                            failure.set(None);
                                            again.set(again() + 1);
                                            notice.set(Some(tn(
                                                "reviewer.memory.cleared",
                                                done.removed as i64,
                                                &[("count", &count(done.removed))],
                                            )));
                                        }
                                        Err(e) => failure.set(Some(host_error(&e))),
                                    }
                                }
                            }
                        },
                        {clear_label.clone()}
                    }
                    button {
                        r#type: "button",
                        class: GHOST,
                        onclick: move |_| confirm.set(false),
                        {t("common.cancel")}
                    }
                } else {
                    button {
                        r#type: "button",
                        class: OUTLINE,
                        disabled: shown.is_empty(),
                        onclick: move |_| confirm.set(true),
                        {clear_label.clone()}
                    }
                }
                if let Some(text) = notice() {
                    span { class: NOTE, {text} }
                }
            }
            Failure { text: failure() }
            match entries() {
                Load::Reading => rsx! {
                    p { class: NOTE, {t("reviewer.memory.reading")} }
                },
                Load::Failed(why) => rsx! {
                    Failure { text: Some(why) }
                },
                Load::Ready(found) if found.is_empty() => rsx! {
                    p { class: NOTE,
                        if current.any() {
                            {t("reviewer.memory.noMatch")}
                        } else {
                            {t("reviewer.memory.none")}
                        }
                    }
                },
                Load::Ready(found) => rsx! {
                    ul { class: "flex flex-col gap-2",
                        for entry in found {
                            EntryItem {
                                key: "{entry.id}",
                                entry: entry.clone(),
                                choices: choices.clone(),
                                onchanged: changed,
                            }
                        }
                    }
                },
            }
        }
    }
}

/// Whether reviews use memory, and how much is kept.
#[component]
fn MemorySettingsForm() -> Element {
    let host = use_host();
    let (saved, _) = use_load::<ReviewMemorySettings>(SETTINGS);
    let mut draft = use_signal(|| None::<ReviewMemorySettings>);
    let mut note = use_signal(|| None::<String>);
    let mut failure = use_signal(|| None::<String>);
    let value = match (draft(), saved()) {
        (Some(d), _) => d,
        (None, Load::Ready(s)) => s,
        (None, Load::Failed(why)) => return rsx! { Failure { text: Some(why) } },
        (None, Load::Reading) => return rsx! {},
    };
    let mut set = move |change: &dyn Fn(&mut ReviewMemorySettings)| {
        let mut next = value;
        change(&mut next);
        note.set(None);
        draft.set(Some(next));
    };
    rsx! {
        div { class: "flex flex-col gap-3 rounded-md border p-3",
            div { class: "flex items-center justify-between gap-3",
                div {
                    p { class: "text-sm font-medium", {t("reviewer.memory.useInReviews")} }
                    p { class: SMALL, {t("reviewer.memory.useInReviewsAbout")} }
                }
                Toggle {
                    checked: value.use_in_reviews,
                    label: t("reviewer.memory.useInReviews"),
                    onchange: move |on| set(&move |s| s.use_in_reviews = on),
                }
            }
            div { class: "flex items-center justify-between gap-3",
                div {
                    p { class: "text-sm font-medium", {t("reviewer.memory.captureThreads")} }
                    p { class: SMALL, {t("reviewer.memory.captureThreadsAbout")} }
                }
                Toggle {
                    checked: value.capture_threads,
                    label: t("reviewer.memory.captureThreads"),
                    onchange: move |on| set(&move |s| s.capture_threads = on),
                }
            }
            div { class: "flex items-center justify-between gap-3",
                div {
                    p { class: "text-sm font-medium", {t("reviewer.memory.importReviewMd")} }
                    p { class: SMALL, {t("reviewer.memory.importReviewMdAbout")} }
                }
                Toggle {
                    checked: value.import_review_md,
                    label: t("reviewer.memory.importReviewMd"),
                    onchange: move |on| set(&move |s| s.import_review_md = on),
                }
            }
            div { class: "flex flex-wrap items-end gap-3",
                label { class: "flex flex-col gap-1",
                    span { class: SMALL, {t("reviewer.memory.retentionDays")} }
                    input {
                        class: "{INPUT} w-32",
                        r#type: "number",
                        min: "0",
                        max: "3650",
                        value: "{value.retention_days}",
                        oninput: move |e| {
                            let days = e.value().trim().parse().unwrap_or(0);
                            set(&move |s| s.retention_days = days)
                        },
                    }
                }
                label { class: "flex flex-col gap-1",
                    span { class: SMALL, {t("reviewer.memory.maxEntries")} }
                    input {
                        class: "{INPUT} w-32",
                        r#type: "number",
                        min: "0",
                        max: "100000",
                        value: "{value.max_entries}",
                        oninput: move |e| {
                            let most = e.value().trim().parse().unwrap_or(0);
                            set(&move |s| s.max_entries = most)
                        },
                    }
                }
                button {
                    r#type: "button",
                    class: PRIMARY,
                    disabled: draft().is_none(),
                    onclick: move |_| {
                        let host = host.clone();
                        async move {
                            match host.put::<_, ReviewMemorySettings>(SETTINGS, &value).await {
                                Ok(_) => {
                                    failure.set(None);
                                    draft.set(None);
                                    note.set(Some(t("reviewer.memory.settingsSaved")));
                                }
                                Err(e) => failure.set(Some(host_error(&e))),
                            }
                        }
                    },
                    {t("reviewer.memory.saveSettings")}
                }
            }
            p { class: SMALL, {t("reviewer.memory.retentionAbout")} }
            if let Some(text) = note() {
                p { class: NOTE, {text} }
            }
            Failure { text: failure() }
        }
    }
}

/// Where feeding memory stands: each REVIEW.md import and the last look
/// at resolved threads, with Sync now.
#[component]
fn SyncPanel(onsynced: EventHandler<()>) -> Element {
    let host = use_host();
    let (read, _) = use_load::<ReviewMemorySync>(SYNC);
    let mut fresh = use_signal(|| None::<ReviewMemorySync>);
    let mut busy = use_signal(|| false);
    let mut failure = use_signal(|| None::<String>);
    let status = match (fresh(), read()) {
        (Some(s), _) => s,
        (None, Load::Ready(s)) => s,
        (None, Load::Failed(why)) => return rsx! { Failure { text: Some(why) } },
        (None, Load::Reading) => return rsx! {},
    };
    let threads = match status.threads_checked_at {
        Some(at) => tf(
            "reviewer.memory.sync.threads",
            &[
                ("when", &relative(at)),
                ("pulls", &count(u64::from(status.threads_pulls))),
                (
                    "entries",
                    &tn(
                        "reviewer.memory.sync.entries",
                        i64::from(status.threads_captured),
                        &[("count", &count(u64::from(status.threads_captured)))],
                    ),
                ),
            ],
        ),
        None => t("reviewer.memory.sync.threadsNever"),
    };
    rsx! {
        div { class: "flex flex-col gap-2 rounded-md border p-3",
            div { class: "flex items-center justify-between gap-3",
                h3 { class: "text-sm font-medium", {t("reviewer.memory.sync.title")} }
                button {
                    r#type: "button",
                    class: OUTLINE,
                    disabled: busy(),
                    onclick: move |_| {
                        let host = host.clone();
                        async move {
                            busy.set(true);
                            match host.post::<_, ReviewMemorySync>(SYNC, &serde_json::json!({})).await {
                                Ok(done) => {
                                    failure.set(None);
                                    fresh.set(Some(done));
                                    onsynced.call(());
                                }
                                Err(e) => failure.set(Some(host_error(&e))),
                            }
                            busy.set(false);
                        }
                    },
                    if busy() {
                        {t("reviewer.memory.sync.running")}
                    } else {
                        {t("reviewer.memory.sync.now")}
                    }
                }
            }
            if let Some(why) = status.error.clone() {
                p { class: "text-sm text-destructive", {why} }
            }
            if status.imports.is_empty() {
                p { class: NOTE, {t("reviewer.memory.sync.noImports")} }
            }
            ul { class: "flex flex-col divide-y text-sm",
                for import in status.imports.clone() {
                    li { key: "{import.repo}", class: "flex flex-wrap items-center gap-2 py-1.5",
                        span { class: "font-mono text-xs", {import.repo.clone()} }
                        span {
                            class: if import.state == ReviewImportState::Failed { "text-xs text-destructive" } else { SMALL },
                            {import_text(&import)}
                        }
                        span { class: "{SMALL} ms-auto",
                            {tf("reviewer.memory.sync.checked", &[("when", &relative(import.checked_at))])}
                        }
                        if let Some(why) = import.error.clone() {
                            p { class: "w-full text-xs text-destructive", {why} }
                        }
                    }
                }
            }
            p { class: SMALL, {threads} }
            if let Some(why) = status.threads_error.clone() {
                p { class: "text-xs text-destructive", {why} }
            }
            Failure { text: failure() }
        }
    }
}

/// The scope, kind and text of a new or changed entry.
#[component]
fn EntryForm(
    initial: ReviewMemoryInput,
    choices: Vec<String>,
    submit: String,
    onsubmit: EventHandler<ReviewMemoryInput>,
    oncancel: Option<EventHandler<()>>,
) -> Element {
    let mut scope = use_signal(|| initial.repo.clone().unwrap_or_default());
    let mut kind = use_signal(|| initial.kind);
    let mut content = use_signal(|| initial.content.clone());
    let mut choices = choices;
    if !scope().is_empty() && !choices.iter().any(|c| c.eq_ignore_ascii_case(&scope())) {
        choices.push(scope());
    }
    let blank = content().trim().is_empty();
    rsx! {
        div { class: "flex flex-col gap-2",
            div { class: "flex flex-wrap gap-3",
                label { class: "flex flex-col gap-1",
                    span { class: SMALL, {t("reviewer.memory.scope")} }
                    select {
                        class: "{SELECT} w-56",
                        onchange: move |e| scope.set(e.value()),
                        option { value: "", selected: scope().is_empty(), {t("reviewer.memory.everyRepo")} }
                        for name in choices {
                            option { value: "{name}", selected: scope() == name, {name.clone()} }
                        }
                    }
                }
                label { class: "flex flex-col gap-1",
                    span { class: SMALL, {t("reviewer.memory.kind")} }
                    select {
                        class: "{SELECT} w-40",
                        onchange: move |e| {
                            if let Some(k) = kind_of(&e.value()) {
                                kind.set(k);
                            }
                        },
                        for (k , value , key) in KINDS {
                            option { value, selected: kind() == k, {t(key)} }
                        }
                    }
                }
            }
            label { class: "flex flex-col gap-1",
                span { class: SMALL, {t("reviewer.memory.content")} }
                textarea {
                    class: AREA,
                    maxlength: "2000",
                    value: "{content}",
                    oninput: move |e| content.set(e.value()),
                }
            }
            div { class: "flex gap-2",
                button {
                    r#type: "button",
                    class: PRIMARY,
                    disabled: blank,
                    onclick: move |_| {
                        let repo = Some(scope()).filter(|s| !s.is_empty());
                        onsubmit.call(ReviewMemoryInput {
                            repo,
                            kind: kind(),
                            content: content().trim().to_string(),
                        });
                        if oncancel.is_none() {
                            content.set(String::new());
                        }
                    },
                    {submit}
                }
                if let Some(cancel) = oncancel {
                    button {
                        r#type: "button",
                        class: GHOST,
                        onclick: move |_| cancel.call(()),
                        {t("common.cancel")}
                    }
                }
            }
        }
    }
}

#[component]
fn EntryItem(entry: ReviewMemory, choices: Vec<String>, onchanged: EventHandler<()>) -> Element {
    let host = use_host();
    let mut editing = use_signal(|| false);
    let mut failure = use_signal(|| None::<String>);
    let path = format!("{MEMORY}/{}", encode(&entry.id));
    let initial = ReviewMemoryInput {
        repo: entry.repo.clone(),
        kind: entry.kind,
        content: entry.content.clone(),
    };
    rsx! {
        li { class: "flex flex-col gap-2 rounded-md border p-3",
            div { class: "flex flex-wrap items-center gap-2 text-xs",
                span { class: "rounded bg-muted px-1.5 py-0.5 font-medium", {t(kind_key(entry.kind))} }
                span { class: "rounded border px-1.5 py-0.5", {t(source_key(entry.source))} }
                span { class: "font-mono", {scope_text(&entry.repo)} }
                span { class: "{SMALL} ms-auto",
                    {tf("reviewer.memory.updated", &[("when", &relative(entry.updated_at))])}
                }
            }
            if editing() {
                EntryForm {
                    initial,
                    choices,
                    submit: t("reviewer.memory.save"),
                    onsubmit: {
                        let host = host.clone();
                        let path = path.clone();
                        move |input: ReviewMemoryInput| {
                            let host = host.clone();
                            let path = path.clone();
                            async move {
                                match host.put::<_, ReviewMemory>(&path, &input).await {
                                    Ok(_) => {
                                        failure.set(None);
                                        editing.set(false);
                                        onchanged.call(());
                                    }
                                    Err(e) => failure.set(Some(host_error(&e))),
                                }
                            }
                        }
                    },
                    oncancel: Some(EventHandler::new(move |_| editing.set(false))),
                }
            } else {
                p { class: "text-sm whitespace-pre-wrap", {entry.content.clone()} }
                if let Some(origin) = entry.source_ref.clone() {
                    p { class: "{SMALL} font-mono break-all", {origin} }
                }
                div { class: "flex gap-2",
                    button {
                        r#type: "button",
                        class: GHOST,
                        onclick: move |_| editing.set(true),
                        {t("reviewer.memory.edit")}
                    }
                    button {
                        r#type: "button",
                        class: GHOST,
                        onclick: move |_| {
                            let host = host.clone();
                            let path = path.clone();
                            async move {
                                match host.delete(&path).await {
                                    Ok(()) => onchanged.call(()),
                                    Err(e) => failure.set(Some(host_error(&e))),
                                }
                            }
                        },
                        {t("reviewer.memory.delete")}
                    }
                }
            }
            Failure { text: failure() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_make_the_list_path_and_the_bulk_clear() {
        assert_eq!(Filters::default().path(), "/api/reviewer/memory");
        assert!(!Filters::default().any());
        let filters = Filters {
            scope: "acme/web".into(),
            kind: "feedback".into(),
            source: String::new(),
            query: " early returns ".into(),
        };
        assert_eq!(
            filters.path(),
            "/api/reviewer/memory?scope=acme%2Fweb&kind=feedback&q=early%20returns"
        );
        let clear = filters.clear();
        assert_eq!(clear.scope.as_deref(), Some("acme/web"));
        assert_eq!(clear.kind, Some(ReviewMemoryKind::Feedback));
        assert_eq!(clear.source, None);
        assert_eq!(clear.query.as_deref(), Some("early returns"));
        assert!(filters.any());
    }

    #[test]
    fn scope_choices_join_listed_and_used_repositories_once() {
        let entry = ReviewMemory {
            repo: Some("Acme/Web".into()),
            ..Default::default()
        };
        let global = ReviewMemory::default();
        let choices = scope_choices(&["acme/web".into(), "acme/api".into()], &[entry, global]);
        assert_eq!(
            choices,
            vec!["acme/api".to_string(), "acme/web".to_string()]
        );
    }

    #[test]
    fn an_import_row_says_how_many_entries_it_made() {
        let import = ReviewImport {
            repo: "acme/web".into(),
            state: ReviewImportState::Missing,
            entries: 3,
            ..Default::default()
        };
        assert_eq!(import_text(&import), t("reviewer.memory.sync.missing"));
        assert_ne!(
            import_key(ReviewImportState::Imported),
            import_key(ReviewImportState::Unchanged)
        );
    }

    #[test]
    fn every_kind_and_source_has_a_label() {
        for (kind, value, key) in KINDS {
            assert_eq!(kind_key(kind), key);
            assert_eq!(kind_of(value), Some(kind));
        }
        for (source, value, key) in SOURCES {
            assert_eq!(source_key(source), key);
            assert_eq!(source_of(value), Some(source));
        }
    }
}
