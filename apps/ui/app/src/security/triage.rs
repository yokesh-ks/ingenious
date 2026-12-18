//! Security Hub triage (PRD 2.0 §13, #548): the Findings and Threats
//! lists filter by severity and status, and each item opens a detail
//! where it can be dismissed or marked a false positive with a reason,
//! reopened, tracked by a work item, or fixed in a session (#549).

use dioxus::prelude::*;
use protocol::types::{
    AskSecurityBot, Bot, LinkFindingWorkItem, SecurityBotAccess, SecurityFinding, SecuritySession,
    SetFindingStatus, WorkItem,
};

use super::scans::{severity_style, short_name};
use super::{Empty, NOTE, SECTIONS, SEVERITIES, SMALL};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{relative, t, tf, tn};
use crate::messages::host_error;
use crate::settings::{Failure, GHOST, Load, OUTLINE, PRIMARY, SELECT, use_load};

// i18n: not translatable (host paths).
const FINDINGS: &str = "/api/security/findings";
// i18n: not translatable (host paths).
const SECURITY_BOT: &str = "/api/security/bot";
// i18n: not translatable (host paths).
const WORK_ITEMS: &str = "/api/work-items";
const TEXTAREA: &str = "min-h-20 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";

/// Severities the host knows, worst first, as filters send them.
// i18n: not translatable (severities the host knows)
pub const SEVERITY_NAMES: [&str; 5] = ["critical", "high", "medium", "low", "info"];

/// Statuses a list can show: what the host calls each and its label key.
// i18n: not translatable (statuses the host knows)
pub const STATUSES: [(&str, &str); 5] = [
    ("open", "security.status.open"),
    ("dismissed", "security.status.dismissed"),
    ("false_positive", "security.status.falsePositive"),
    ("fixed", "security.status.fixed"),
    ("all", "security.status.all"),
];

fn status_label(status: &str) -> String {
    STATUSES
        .iter()
        .find(|(s, _)| *s == status)
        .map_or_else(|| status.to_owned(), |(_, key)| t(key))
}

/// The address a list reads, for its kind and filters.
pub fn list_path(threats: bool, status: &str, severities: &[String]) -> String {
    // i18n: not translatable (query values the host knows)
    let kind = if threats { "threat" } else { "finding" };
    let mut path = format!("{FINDINGS}?kind={kind}&status={status}");
    if !severities.is_empty() {
        path.push_str("&severity=");
        path.push_str(&severities.join(","));
    }
    path
}

/// Turns a severity filter on or off.
pub fn toggled(mut on: Vec<String>, severity: &str) -> Vec<String> {
    if let Some(at) = on.iter().position(|s| s == severity) {
        on.remove(at);
    } else {
        on.push(severity.to_owned());
    }
    on.sort_by_key(|s| super::scans::db_order(s));
    on
}

/// Findings, or threats with `threats`, with filters and a detail.
#[component]
pub fn FindingsList(threats: bool) -> Element {
    let host = use_host();
    // i18n: not translatable (statuses the host knows)
    let mut status = use_signal(|| "open".to_owned());
    let mut severities = use_signal(Vec::<String>::new);
    let mut open = use_signal(|| None::<String>);
    let mut again = use_signal(|| 0u32);
    let mut items = use_signal(|| Load::<Vec<SecurityFinding>>::Reading);
    let _read = use_resource(move || {
        let path = list_path(threats, &status(), &severities());
        let _ = again();
        let host = host.clone();
        async move {
            items.set(match host.get::<Vec<SecurityFinding>>(&path).await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });
    let empty = if threats {
        SECTIONS[2].empty
    } else {
        SECTIONS[1].empty
    };
    let filtered = status() != STATUSES[0].0 || !severities().is_empty();
    let selected = match (&items(), open()) {
        (Load::Ready(all), Some(id)) => all.iter().find(|f| f.id == id).cloned(),
        _ => None,
    };
    if let Some(finding) = selected {
        return rsx! {
            FindingDetail {
                finding,
                on_change: move |_| again += 1,
                on_close: move |_| open.set(None),
            }
        };
    }
    rsx! {
        div { class: "flex flex-wrap items-center gap-2", role: "group", "aria-label": t("security.filter.label"),
            for (name , (key , dot)) in SEVERITY_NAMES.into_iter().zip(SEVERITIES) {
                button {
                    key: "{name}",
                    r#type: "button",
                    class: if severities().iter().any(|s| s == name) { "inline-flex h-7 items-center gap-1.5 rounded-full border border-foreground/40 bg-muted px-2.5 text-xs font-medium" } else { "inline-flex h-7 items-center gap-1.5 rounded-full border px-2.5 text-xs text-muted-foreground hover:bg-muted" },
                    "aria-pressed": if severities().iter().any(|s| s == name) { "true" } else { "false" },
                    onclick: move |_| {
                        let next = toggled(severities(), name);
                        severities.set(next);
                    },
                    span { class: "size-2 rounded-full {dot}" }
                    {t(key)}
                }
            }
            label { class: "ml-auto flex items-center gap-2 text-sm",
                {t("security.filter.status")}
                select { class: "{SELECT} w-auto", value: "{status}", onchange: move |e| status.set(e.value()),
                    for (s , key) in STATUSES {
                        option { key: "{s}", value: "{s}", {t(key)} }
                    }
                }
            }
        }
        match items() {
            Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
            Load::Failed(why) => rsx! { Failure { text: Some(why) } },
            Load::Ready(all) if all.is_empty() && filtered => rsx! { Empty { text: t("security.filter.none") } },
            Load::Ready(all) if all.is_empty() => rsx! { Empty { text: t(empty) } },
            Load::Ready(all) => rsx! {
                p { class: NOTE, {tn("security.finding.count", all.len() as i64, &[])} }
                ul { class: "flex flex-col divide-y rounded-md border",
                    for finding in all {
                        FindingRow { key: "{finding.id}", finding: finding.clone(), on_open: move |id| open.set(Some(id)) }
                    }
                }
            },
        }
    }
}

#[component]
fn FindingRow(finding: SecurityFinding, on_open: EventHandler<String>) -> Element {
    let (severity_key, dot) = severity_style(&finding.severity);
    let package = package_line(&finding);
    let id = finding.id.clone();
    rsx! {
        li {
            button {
                r#type: "button",
                class: "flex w-full flex-col gap-1 p-3 text-left hover:bg-muted/50",
                onclick: move |_| on_open.call(id.clone()),
                div { class: "flex flex-wrap items-center gap-2",
                    span { class: "flex items-center gap-1.5 text-xs font-medium",
                        span { class: "size-2 rounded-full {dot}" }
                        {t(severity_key)}
                    }
                    span { class: "font-medium", {finding.title.clone()} }
                    if finding.status != STATUSES[0].0 {
                        span { class: "rounded bg-muted px-1.5 py-0.5 text-xs", {status_label(&finding.status)} }
                    }
                }
                div { class: "flex flex-wrap gap-x-3 gap-y-1 {SMALL}",
                    if let Some(package) = package {
                        span { {package} }
                    }
                    if let Some(advisory) = finding.advisory.clone() {
                        span { {advisory} }
                    }
                    span { {short_name(&finding.repo).to_owned()} }
                    span { {tf("security.finding.seen", &[("when", &relative(finding.updated_at))])} }
                }
                if let Some(fix) = finding.fix.clone() {
                    p { class: "text-sm", {tf("security.finding.fix", &[("fix", &fix)])} }
                }
            }
        }
    }
}

fn package_line(finding: &SecurityFinding) -> Option<String> {
    match (&finding.package, &finding.version) {
        (Some(p), Some(v)) => Some(tf(
            "security.finding.package",
            &[("package", p), ("version", v)],
        )),
        (Some(p), None) => Some(p.clone()),
        _ => None,
    }
}

#[component]
fn FindingDetail(
    finding: SecurityFinding,
    on_change: EventHandler<SecurityFinding>,
    on_close: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut reason = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut items = use_signal(Vec::<WorkItem>::new);
    let mut chosen = use_signal(String::new);
    let list_host = host.clone();
    let _items = use_resource(move || {
        let host = list_host.clone();
        async move {
            if let Ok(found) = host.get::<Vec<WorkItem>>(WORK_ITEMS).await {
                items.set(found);
            }
        }
    });
    let (severity_key, dot) = severity_style(&finding.severity);
    let id = finding.id.clone();
    let status_host = host.clone();
    let status_id = id.clone();
    let set_status = move |status: &'static str| {
        let host = status_host.clone();
        let path = format!("{FINDINGS}/{status_id}/status");
        let body = SetFindingStatus {
            status: status.to_owned(),
            reason: Some(reason()).filter(|r| !r.trim().is_empty()),
        };
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host.put::<_, SecurityFinding>(&path, &body).await {
                Ok(saved) => {
                    reason.set(String::new());
                    on_change.call(saved);
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let link_host = host.clone();
    let link_id = id.clone();
    let link = move |existing: Option<String>| {
        let host = link_host.clone();
        let path = format!("{FINDINGS}/{link_id}/work-item");
        let body = LinkFindingWorkItem {
            work_item_id: existing,
        };
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host.post::<_, SecurityFinding>(&path, &body).await {
                Ok(saved) => on_change.call(saved),
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let fix_host = host.clone();
    let fix_id = id.clone();
    let fix = move |_| {
        let host = fix_host.clone();
        let path = format!("{FINDINGS}/{fix_id}/fix");
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host
                .post::<_, SecuritySession>(&path, &serde_json::json!({}))
                .await
            {
                Ok(started) => {
                    if let Some(project) = started.project_id {
                        navigator().push(Route::ProjectSession {
                            id: project,
                            session_id: started.session_id,
                        });
                    }
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let (access, _) = use_load::<SecurityBotAccess>(super::bot::ACCESS);
    let bot_locked = matches!(access(), Load::Ready(seen) if !seen.unlocked);
    let ask_host = host.clone();
    let ask_id = id.clone();
    let ask_bot = move |_| {
        let host = ask_host.clone();
        let body = AskSecurityBot {
            repo: None,
            finding_id: Some(ask_id.clone()),
        };
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host.post::<_, Bot>(SECURITY_BOT, &body).await {
                Ok(bot) => {
                    navigator().push(Route::BotChat { id: bot.id });
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let linked = finding
        .work_item_id
        .as_ref()
        .and_then(|w| items().into_iter().find(|i| &i.id == w));
    let is_open = finding.status == STATUSES[0].0;
    let (dismiss, false_positive, reopen) = (set_status.clone(), set_status.clone(), set_status);
    let (create, attach) = (link.clone(), link);
    rsx! {
        article { class: "flex flex-col gap-4", "aria-label": t("security.detail.label"),
            div { class: "flex items-center gap-2",
                button { class: GHOST, r#type: "button", onclick: move |_| on_close.call(()), {t("security.detail.back")} }
            }
            div { class: "flex flex-col gap-1",
                p { class: "flex items-center gap-1.5 text-xs font-medium",
                    span { class: "size-2 rounded-full {dot}" }
                    {t(severity_key)}
                    span { class: "text-muted-foreground", {status_label(&finding.status)} }
                }
                h3 { class: "text-lg font-semibold", {finding.title.clone()} }
                p { class: SMALL,
                    {tf("security.detail.where", &[("repo", short_name(&finding.repo)), ("scanner", &finding.scanner)])}
                }
            }
            dl { class: "grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm",
                if let Some(package) = package_line(&finding) {
                    dt { class: SMALL, {t("security.detail.package")} }
                    dd { {package} }
                }
                if let Some(advisory) = finding.advisory.clone() {
                    dt { class: SMALL, {t("security.detail.advisory")} }
                    dd { {advisory} }
                }
                if let Some(fix) = finding.fix.clone() {
                    dt { class: SMALL, {t("security.detail.fix")} }
                    dd { {fix} }
                }
                dt { class: SMALL, {t("security.detail.firstSeen")} }
                dd { {relative(finding.created_at)} }
            }
            if !finding.detail.is_empty() {
                p { class: "rounded-md bg-muted/50 p-3 font-mono text-xs whitespace-pre-wrap break-all", {finding.detail.clone()} }
            }
            if let Some(why) = finding.status_reason.clone() {
                p { class: NOTE, {tf("security.detail.reason", &[("reason", &why)])} }
            }
            if is_open {
                section { class: "flex flex-col gap-2 rounded-md border p-3", "aria-label": t("security.detail.fixLabel"),
                    p { class: NOTE, {t("security.detail.fixAbout")} }
                    div { class: "flex flex-wrap gap-2",
                        button { class: PRIMARY, r#type: "button", disabled: busy(), onclick: fix,
                            {t("security.detail.fixWithIngenious")}
                        }
                        button { class: OUTLINE, r#type: "button", disabled: busy() || bot_locked, onclick: ask_bot,
                            {t("security.detail.askBot")}
                        }
                    }
                    p { class: NOTE, {t("security.detail.askBotAbout")} }
                    if bot_locked {
                        super::bot::UpgradeBanner {}
                    }
                }
            }
            section { class: "flex flex-col gap-2 rounded-md border p-3", "aria-label": t("security.detail.triage"),
                if is_open {
                    label { class: "flex flex-col gap-1 text-sm",
                        {t("security.detail.reasonLabel")}
                        textarea {
                            class: TEXTAREA,
                            value: "{reason}",
                            placeholder: t("security.detail.reasonHint"),
                            oninput: move |e| reason.set(e.value()),
                        }
                    }
                    div { class: "flex flex-wrap gap-2",
                        button {
                            class: OUTLINE,
                            r#type: "button",
                            disabled: busy() || reason().trim().is_empty(),
                            // i18n: not translatable (status the host knows)
                            onclick: move |_| dismiss("dismissed"),
                            {t("security.detail.dismiss")}
                        }
                        button {
                            class: OUTLINE,
                            r#type: "button",
                            disabled: busy() || reason().trim().is_empty(),
                            // i18n: not translatable (status the host knows)
                            onclick: move |_| false_positive("false_positive"),
                            {t("security.detail.falsePositive")}
                        }
                    }
                } else {
                    button {
                        class: OUTLINE,
                        r#type: "button",
                        disabled: busy(),
                        // i18n: not translatable (status the host knows)
                        onclick: move |_| reopen("open"),
                        {t("security.detail.reopen")}
                    }
                }
            }
            section { class: "flex flex-col gap-2 rounded-md border p-3", "aria-label": t("security.detail.workItem"),
                h4 { class: "text-sm font-medium", {t("security.detail.workItem")} }
                if let Some(item) = linked {
                    p { class: "text-sm",
                        {tf("security.detail.linked", &[("number", &item.number.to_string()), ("title", &item.title)])}
                        Link { class: "ml-2 underline underline-offset-2", to: Route::Work {}, {t("security.detail.openWork")} }
                    }
                } else if finding.work_item_id.is_some() {
                    p { class: NOTE, {t("security.detail.linkedUnknown")} }
                }
                div { class: "flex flex-wrap items-center gap-2",
                    button { class: PRIMARY, r#type: "button", disabled: busy(), onclick: move |_| create(None),
                        {t("security.detail.createItem")}
                    }
                    select {
                        class: "{SELECT} w-auto max-w-64",
                        "aria-label": t("security.detail.pickItem"),
                        value: "{chosen}",
                        onchange: move |e| chosen.set(e.value()),
                        option { value: "", {t("security.detail.pickItem")} }
                        for item in items() {
                            option { key: "{item.id}", value: "{item.id}",
                                {tf("security.detail.itemOption", &[("number", &item.number.to_string()), ("title", &item.title)])}
                            }
                        }
                    }
                    button {
                        class: OUTLINE,
                        r#type: "button",
                        disabled: busy() || chosen().is_empty(),
                        onclick: move |_| attach(Some(chosen())),
                        {t("security.detail.linkItem")}
                    }
                }
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_read_their_kind_and_filters() {
        assert_eq!(
            list_path(false, "open", &[]),
            "/api/security/findings?kind=finding&status=open"
        );
        assert_eq!(
            list_path(true, "all", &["critical".into(), "high".into()]),
            "/api/security/findings?kind=threat&status=all&severity=critical,high"
        );
    }

    #[test]
    fn severity_filters_toggle_and_stay_worst_first() {
        let on = toggled(Vec::new(), "low");
        let on = toggled(on, "critical");
        assert_eq!(on, ["critical", "low"]);
        assert_eq!(toggled(on, "low"), ["critical"]);
        assert_eq!(status_label("odd"), "odd");
    }
}
