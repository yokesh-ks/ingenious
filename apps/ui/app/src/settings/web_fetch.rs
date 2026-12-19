//! Settings → WebFetch (PRD 2.0 §8.5, #515): which sites the agent's
//! web_fetch may read, which ask first, how long pages are kept and how
//! large they may be, and the audit of recent fetches.

use dioxus::prelude::*;
use protocol::types::{WebFetchMode, WebFetchOutcome, WebFetchPolicy, WebFetchRecord};

use super::{Failure, INPUT, Load, PRIMARY, use_load};
use crate::host::use_host;
use crate::i18n::{relative, t};
use crate::messages::host_error;

// i18n: not translatable (API path)
const PATH: &str = "/api/settings/web-fetch";
// i18n: not translatable (API path)
const AUDIT: &str = "/api/settings/web-fetch/audit?limit=50";

/// One domain a line, blank lines dropped.
fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect()
}

/// A whole number typed into a field, or None.
fn number(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

fn outcome_label(outcome: WebFetchOutcome) -> String {
    t(match outcome {
        WebFetchOutcome::Fetched => "settings.webfetch.outcome.fetched",
        WebFetchOutcome::Cached => "settings.webfetch.outcome.cached",
        WebFetchOutcome::Blocked => "settings.webfetch.outcome.blocked",
        WebFetchOutcome::Declined => "settings.webfetch.outcome.declined",
        WebFetchOutcome::Failed => "settings.webfetch.outcome.failed",
    })
}

/// The WebFetch settings page.
#[component]
pub fn WebFetchSection() -> Element {
    let (saved, _) = use_load::<WebFetchPolicy>(PATH);
    rsx! {
        div { class: "flex flex-col gap-8",
            match &*saved.read() {
                Load::Reading => rsx! {
                    p { class: "text-sm text-muted-foreground", {t("common.loading")} }
                },
                Load::Failed(why) => rsx! { Failure { text: Some(why.clone()) } },
                Load::Ready(policy) => rsx! { PolicyForm { policy: policy.clone() } },
            }
            AuditList {}
        }
    }
}

#[component]
fn DomainList(id: &'static str, label: String, hint: String, value: Signal<String>) -> Element {
    let mut value = value;
    rsx! {
        label { r#for: id, class: "flex flex-col gap-1 text-sm",
            span { class: "font-medium", "{label}" }
            span { class: "text-xs text-muted-foreground", "{hint}" }
            textarea {
                id,
                class: "{INPUT} min-h-20 font-mono",
                spellcheck: false,
                placeholder: t("settings.webfetch.onePerLine"),
                value: "{value}",
                oninput: move |e| value.set(e.value()),
            }
        }
    }
}

#[component]
fn PolicyForm(policy: WebFetchPolicy) -> Element {
    let host = use_host();
    let mut mode = use_signal(|| policy.mode);
    let allow = use_signal(|| policy.allow.join("\n"));
    let deny = use_signal(|| policy.deny.join("\n"));
    let ask = use_signal(|| policy.ask.join("\n"));
    let mut cache = use_signal(|| policy.cache_minutes.to_string());
    let mut size = use_signal(|| policy.max_kb.to_string());
    let mut busy = use_signal(|| false);
    let mut note = use_signal(|| None::<Result<(), String>>);
    let save = move |e: FormEvent| {
        e.prevent_default();
        let (Some(cache_minutes), Some(max_kb)) = (number(&cache()), number(&size())) else {
            note.set(Some(Err(t("settings.webfetch.whole"))));
            return;
        };
        let body = WebFetchPolicy {
            mode: mode(),
            allow: lines(&allow()),
            deny: lines(&deny()),
            ask: lines(&ask()),
            cache_minutes,
            max_kb,
        };
        let host = host.clone();
        let (mut allow, mut deny, mut ask) = (allow, deny, ask);
        busy.set(true);
        spawn(async move {
            match host.put::<_, WebFetchPolicy>(PATH, &body).await {
                Ok(saved) => {
                    // Show the lists as the host keeps them.
                    allow.set(saved.allow.join("\n"));
                    deny.set(saved.deny.join("\n"));
                    ask.set(saved.ask.join("\n"));
                    note.set(Some(Ok(())));
                }
                Err(err) => note.set(Some(Err(host_error(&err)))),
            }
            busy.set(false);
        });
    };
    let only = mode() == WebFetchMode::AllowedOnly;
    rsx! {
        section { "aria-labelledby": "webfetch-rules", class: "flex flex-col gap-4",
            h3 { id: "webfetch-rules", class: "font-medium", {t("settings.webfetch.title")} }
            p { class: "text-sm text-muted-foreground", {t("settings.webfetch.description")} }
            form { class: "flex flex-col gap-4", onsubmit: save,
                fieldset { class: "flex flex-col gap-1 text-sm",
                    legend { class: "mb-1 font-medium", {t("settings.webfetch.modeLabel")} }
                    label { class: "flex items-center gap-2",
                        input {
                            r#type: "radio",
                            name: "webfetch-mode",
                            checked: !only,
                            onchange: move |_| mode.set(WebFetchMode::AnySite),
                        }
                        {t("settings.webfetch.anySite")}
                    }
                    label { class: "flex items-center gap-2",
                        input {
                            r#type: "radio",
                            name: "webfetch-mode",
                            checked: only,
                            onchange: move |_| mode.set(WebFetchMode::AllowedOnly),
                        }
                        {t("settings.webfetch.allowedOnly")}
                    }
                }
                DomainList {
                    id: "webfetch-deny",
                    label: t("settings.webfetch.deny"),
                    hint: t("settings.webfetch.denyHint"),
                    value: deny,
                }
                DomainList {
                    id: "webfetch-allow",
                    label: t("settings.webfetch.allow"),
                    hint: t("settings.webfetch.allowHint"),
                    value: allow,
                }
                DomainList {
                    id: "webfetch-ask",
                    label: t("settings.webfetch.ask"),
                    hint: t("settings.webfetch.askHint"),
                    value: ask,
                }
                div { class: "flex flex-wrap items-end gap-3",
                    label { class: "flex flex-col gap-1 text-sm",
                        {t("settings.webfetch.cacheMinutes")}
                        input {
                            class: "{INPUT} w-28",
                            r#type: "number",
                            min: "0",
                            max: "1440",
                            value: "{cache}",
                            oninput: move |e| cache.set(e.value()),
                        }
                    }
                    label { class: "flex flex-col gap-1 text-sm",
                        {t("settings.webfetch.maxKb")}
                        input {
                            class: "{INPUT} w-28",
                            r#type: "number",
                            min: "1",
                            max: "50000",
                            value: "{size}",
                            oninput: move |e| size.set(e.value()),
                        }
                    }
                    button { class: PRIMARY, r#type: "submit", disabled: busy(), {t("settings.webfetch.save")} }
                }
            }
            match note() {
                Some(Ok(())) => rsx! {
                    p { role: "status", class: "text-sm text-muted-foreground", {t("settings.webfetch.saved")} }
                },
                Some(Err(why)) => rsx! { Failure { text: Some(why) } },
                None => rsx! {},
            }
        }
    }
}

/// The newest fetches, newest first.
#[component]
fn AuditList() -> Element {
    let (records, _) = use_load::<Vec<WebFetchRecord>>(AUDIT);
    rsx! {
        section { "aria-labelledby": "webfetch-audit", class: "flex flex-col gap-2",
            h3 { id: "webfetch-audit", class: "font-medium", {t("settings.webfetch.auditTitle")} }
            match &*records.read() {
                Load::Reading => rsx! {
                    p { class: "text-sm text-muted-foreground", {t("common.loading")} }
                },
                Load::Failed(why) => rsx! { Failure { text: Some(why.clone()) } },
                Load::Ready(records) if records.is_empty() => rsx! {
                    p { class: "text-sm text-muted-foreground", {t("settings.webfetch.auditEmpty")} }
                },
                Load::Ready(records) => rsx! { AuditRows { records: records.clone() } },
            }
        }
    }
}

#[component]
fn AuditRows(records: Vec<WebFetchRecord>) -> Element {
    rsx! {
        ul { class: "divide-y divide-border rounded border border-border text-sm",
            for (i, record) in records.into_iter().enumerate() {
                li { key: "{i}", class: "flex items-center gap-3 px-3 py-1.5",
                    span { class: "w-24 shrink-0 text-xs text-muted-foreground",
                        {outcome_label(record.outcome)}
                    }
                    span { class: "min-w-0 flex-1 truncate font-mono text-xs", title: "{record.url}", "{record.url}" }
                    span { class: "shrink-0 text-xs text-muted-foreground",
                        {relative(i64::try_from(record.at).unwrap_or(i64::MAX))}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains_are_one_a_line_and_numbers_whole() {
        assert_eq!(lines(" a.com \n\n b.org"), vec!["a.com", "b.org"]);
        assert_eq!(number(" 15 "), Some(15));
        assert_eq!(number("-1"), None);
    }

    #[component]
    fn Rows() -> Element {
        crate::capabilities::use_platform_provider();
        crate::i18n::use_language_provider();
        rsx! {
            AuditRows {
                records: vec![WebFetchRecord {
                    at: 0,
                    session_id: "s1".into(),
                    url: "https://evil.com/x".into(),
                    outcome: WebFetchOutcome::Blocked,
                }],
            }
        }
    }

    #[test]
    fn an_audit_line_shows_its_address_and_outcome() {
        let mut dom = VirtualDom::new(Rows);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("https://evil.com/x"), "{html}");
        assert!(html.contains(&t("settings.webfetch.outcome.blocked")));
    }
}
