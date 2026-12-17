//! Settings → Diagnostics (#574): the host's recent log lines, filtered by
//! level, module and text. The host redacts secrets before it writes them.

use dioxus::prelude::*;
use protocol::types::{LogEntry, LogPage};

use super::{Failure, INPUT, Load, OUTLINE, SELECT, use_load};
use crate::i18n::{t, tf};

// i18n: not translatable (log levels as the host writes them)
const LEVELS: [&str; 5] = ["ERROR", "WARN", "INFO", "DEBUG", "TRACE"];

/// The log address for these filters.
pub fn path(level: &str, module: &str, q: &str) -> String {
    let mut path = String::from("/api/logs?limit=300");
    for (key, value) in [("level", level), ("module", module), ("q", q)] {
        if !value.is_empty() {
            path.push_str(&format!("&{key}={}", encode(value)));
        }
    }
    path
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The badge colour of a level.
fn tone(level: &str) -> &'static str {
    match level {
        "ERROR" => "bg-destructive/15 text-destructive",
        "WARN" => "bg-amber-500/15 text-amber-700 dark:text-amber-400",
        _ => "bg-muted text-muted-foreground",
    }
}

#[component]
pub fn DiagnosticsSection() -> Element {
    let mut level = use_signal(String::new);
    let mut module = use_signal(String::new);
    let mut query = use_signal(String::new);
    let mut applied = use_signal(String::new);
    let address = use_memo(move || path(&level(), &module(), &applied()));
    rsx! {
        section { "aria-labelledby": "diagnostics-logs", class: "flex flex-col gap-3",
            h3 { id: "diagnostics-logs", class: "font-medium", {t("settings.diagnostics.logs")} }
            p { class: "text-sm text-muted-foreground", {t("settings.diagnostics.description")} }
            form {
                class: "flex flex-wrap items-end gap-3",
                onsubmit: move |e: FormEvent| {
                    e.prevent_default();
                    applied.set(query());
                },
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.diagnostics.level")}
                    select {
                        class: "{SELECT} w-36",
                        value: "{level}",
                        onchange: move |e| level.set(e.value()),
                        option { value: "", {t("settings.diagnostics.allLevels")} }
                        for name in LEVELS {
                            option { value: name, {tf("settings.diagnostics.atLeast", &[("level", name)])} }
                        }
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.diagnostics.module")}
                    input {
                        class: "{INPUT} w-48",
                        list: "diagnostics-modules",
                        placeholder: t("settings.diagnostics.allModules"),
                        value: "{module}",
                        onchange: move |e| module.set(e.value().trim().to_string()),
                    }
                }
                label { class: "flex flex-1 flex-col gap-1 text-sm",
                    {t("settings.diagnostics.search")}
                    input {
                        class: INPUT,
                        r#type: "search",
                        value: "{query}",
                        oninput: move |e| query.set(e.value()),
                    }
                }
                button { class: OUTLINE, r#type: "submit", {t("settings.diagnostics.apply")} }
            }
            LogView { key: "{address}", address: address() }
        }
    }
}

/// Reads and shows one filtered page of the log.
#[component]
fn LogView(address: String) -> Element {
    let (page, mut again) = use_load::<LogPage>(address);
    match &*page.read() {
        Load::Reading => rsx! {
            p { class: "text-sm text-muted-foreground", {t("common.loading")} }
        },
        Load::Failed(why) => rsx! { Failure { text: Some(why.clone()) } },
        Load::Ready(page) => rsx! {
            datalist { id: "diagnostics-modules",
                for name in page.modules.iter() {
                    option { value: "{name}" }
                }
            }
            div { class: "flex items-center justify-between gap-3 text-xs text-muted-foreground",
                span { {tf("settings.diagnostics.folder", &[("dir", &page.dir)])} }
                button {
                    class: OUTLINE,
                    r#type: "button",
                    onclick: move |_| again += 1,
                    {t("settings.diagnostics.refresh")}
                }
            }
            LogLines { entries: page.entries.clone(), truncated: page.truncated }
        },
    }
}

#[component]
fn LogLines(entries: Vec<LogEntry>, truncated: bool) -> Element {
    if entries.is_empty() {
        return rsx! {
            p { class: "text-sm text-muted-foreground", {t("settings.diagnostics.empty")} }
        };
    }
    rsx! {
        ol { class: "flex max-h-[32rem] flex-col divide-y overflow-auto rounded-md border font-mono text-xs",
            for (i, entry) in entries.iter().enumerate() {
                li { key: "{i}", class: "flex flex-wrap items-baseline gap-x-2 px-3 py-1.5",
                    time { class: "text-muted-foreground", datetime: "{entry.ts}", {short_time(&entry.ts)} }
                    span { class: "rounded px-1 font-semibold {tone(&entry.level)}", "{entry.level}" }
                    span { class: "text-muted-foreground", "{entry.target}" }
                    span { class: "whitespace-pre-wrap break-all", "{entry.message}" }
                    if !entry.fields.is_empty() {
                        span { class: "w-full break-all text-muted-foreground", {fields(entry)} }
                    }
                }
            }
        }
        if truncated {
            p { class: "text-xs text-muted-foreground", {t("settings.diagnostics.more")} }
        }
    }
}

/// `2026-12-17T10:00:00.123456Z` as `12-17 10:00:00`.
fn short_time(ts: &str) -> String {
    match (ts.get(5..10), ts.get(11..19)) {
        (Some(day), Some(time)) => format!("{day} {time}"),
        _ => ts.to_string(),
    }
}

fn fields(entry: &LogEntry) -> String {
    entry
        .fields
        .iter()
        .map(|(k, v)| match v {
            serde_json::Value::String(s) => format!("{k}={s}"),
            other => format!("{k}={other}"),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(level: &str, message: &str) -> LogEntry {
        LogEntry {
            ts: "2026-12-17T10:00:00.5Z".into(),
            level: level.into(),
            target: "services::agent".into(),
            message: message.into(),
            fields: serde_json::from_str(r#"{"provider":"ollama","ms":12}"#).unwrap(),
        }
    }

    fn render(entries: Vec<LogEntry>, truncated: bool) -> String {
        let mut dom = VirtualDom::new_with_props(
            move |(entries, truncated): (Vec<LogEntry>, bool)| {
                crate::capabilities::use_platform_provider();
                crate::i18n::use_language_provider();
                rsx! { LogLines { entries, truncated } }
            },
            (entries, truncated),
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_filters_become_the_log_address() {
        assert_eq!(path("", "", ""), "/api/logs?limit=300");
        assert_eq!(
            path("WARN", "services::agent", "rate limit"),
            "/api/logs?limit=300&level=WARN&module=services%3A%3Aagent&q=rate%20limit"
        );
    }

    #[test]
    fn lines_show_time_level_module_message_and_fields() {
        let html = render(vec![entry("WARN", "slow provider")], true);
        assert!(html.contains("12-17 10:00:00"), "{html}");
        assert!(html.contains("WARN"), "{html}");
        assert!(html.contains("services::agent"), "{html}");
        assert!(html.contains("slow provider"), "{html}");
        assert!(html.contains("ms=12 provider=ollama"), "{html}");
        assert!(html.contains("Showing the newest lines"), "{html}");
        assert!(render(vec![], false).contains("No log lines match"));
    }
}
