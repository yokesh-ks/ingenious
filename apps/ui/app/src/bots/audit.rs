//! A bot's audit log (PRD 2.0 §9, #533): each tool call, each approval it
//! asked for and how it was answered, and each message it sent outside
//! the app, newest first, with a CSV download of the whole log.

use dioxus::prelude::*;
use protocol::types::BotAuditEntry;

use crate::host::use_host;
use crate::i18n::{relative, t};
use crate::messages::host_error;
use crate::settings::{Failure, GHOST, OUTLINE};
use crate::shell::encode;

const SMALL: &str = "text-xs text-muted-foreground";

/// Entries one page shows.
pub const PAGE: usize = 50;

/// The path of a page of bot `id`'s log, older than entry `before`.
pub fn audit_path(id: &str, before: Option<i64>) -> String {
    // i18n: not translatable (host paths).
    let base = format!("/api/bots/{}/audit?limit={PAGE}", encode(id));
    match before {
        Some(before) => format!("{base}&before={before}"),
        None => base,
    }
}

/// The address that downloads bot `id`'s whole log as CSV.
pub fn export_url(base: &str, id: &str) -> String {
    // i18n: not translatable (host paths).
    format!(
        "{}/api/bots/{}/audit/export",
        base.trim_end_matches('/'),
        encode(id)
    )
}

/// The catalogue key of what an entry did.
pub fn action_key(action: &str) -> &'static str {
    match action {
        "tool_call" => "bots.audit.toolCall",
        "approval_requested" => "bots.audit.approvalRequested",
        "approval_approve" => "bots.audit.approved",
        "approval_deny" => "bots.audit.denied",
        "approval_always_allow" => "bots.audit.alwaysAllowed",
        "message_sent" => "bots.audit.messageSent",
        _ => "bots.audit.other",
    }
}

/// The words for what an entry did.
pub fn action_label(action: &str) -> String {
    t(action_key(action))
}

/// Who did it.
pub fn actor_label(actor: &str) -> String {
    t(if actor == "user" {
        "bots.audit.byYou"
    } else {
        "bots.audit.byBot"
    })
}

#[component]
pub fn BotAudit(bot_id: String) -> Element {
    let host = use_host();
    let mut entries = use_signal(Vec::<BotAuditEntry>::new);
    let mut more = use_signal(|| false);
    let mut reading = use_signal(|| false);
    let mut failure = use_signal(|| None::<String>);
    let mut open = use_signal(|| false);
    let read_host = host.clone();
    let read_id = bot_id.clone();
    let read = use_callback(move |before: Option<i64>| {
        let host = read_host.clone();
        let path = audit_path(&read_id, before);
        spawn(async move {
            reading.set(true);
            failure.set(None);
            match host.get::<Vec<BotAuditEntry>>(&path).await {
                Ok(page) => {
                    more.set(page.len() == PAGE);
                    if before.is_some() {
                        entries.write().extend(page);
                    } else {
                        entries.set(page);
                    }
                }
                Err(e) => failure.set(Some(host_error(&e))),
            }
            reading.set(false);
        });
    });
    let csv = export_url(host.base(), &bot_id);
    rsx! {
        details {
            class: "border-b px-4 py-2 text-sm",
            ontoggle: move |_| {
                let now_open = !open();
                open.set(now_open);
                if now_open {
                    read.call(None);
                }
            },
            summary { class: "cursor-pointer select-none font-medium", {t("bots.audit.title")} }
            div { class: "flex flex-col gap-2 pt-2",
                div { class: "flex items-center gap-2",
                    p { class: "flex-1 {SMALL}", {t("bots.audit.about")} }
                    button { class: GHOST, r#type: "button", disabled: reading(), onclick: move |_| read.call(None),
                        {t("bots.audit.refresh")}
                    }
                    a { class: OUTLINE, href: "{csv}", download: "", {t("bots.audit.export")} }
                }
                Failure { text: failure() }
                if entries().is_empty() && !reading() {
                    p { class: SMALL, {t("bots.audit.none")} }
                } else {
                    ul { class: "flex flex-col divide-y",
                        for entry in entries() {
                            AuditRow { key: "{entry.id}", entry }
                        }
                    }
                }
                if more() {
                    button {
                        class: GHOST,
                        r#type: "button",
                        disabled: reading(),
                        onclick: move |_| read.call(entries().last().map(|e| e.id)),
                        {t("bots.audit.older")}
                    }
                }
            }
        }
    }
}

#[component]
fn AuditRow(entry: BotAuditEntry) -> Element {
    let when = relative(entry.at);
    let action = action_label(&entry.action);
    let actor = actor_label(&entry.actor);
    rsx! {
        li { class: "flex flex-col gap-0.5 py-1.5",
            div { class: "flex flex-wrap items-baseline gap-2",
                span { class: "font-medium", "{action}" }
                span { class: "min-w-0 truncate font-mono text-xs", "{entry.target}" }
                span { class: "ml-auto {SMALL}", "{actor} · {when}" }
            }
            if !entry.detail.is_empty() {
                p { class: "truncate font-mono {SMALL}", "{entry.detail}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_has_its_pages_its_download_and_its_words() {
        assert_eq!(audit_path("b 1", None), "/api/bots/b%201/audit?limit=50");
        assert_eq!(
            audit_path("b1", Some(7)),
            "/api/bots/b1/audit?limit=50&before=7"
        );
        assert_eq!(
            export_url("http://127.0.0.1:7777/", "b1"),
            "http://127.0.0.1:7777/api/bots/b1/audit/export"
        );
        assert_eq!(action_key("message_sent"), "bots.audit.messageSent");
        assert_eq!(action_key("approval_deny"), "bots.audit.denied");
        assert_eq!(action_key("something_new"), "bots.audit.other");
    }
}
