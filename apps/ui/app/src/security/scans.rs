//! Security Hub scans and findings (PRD 2.0 §13, #546): Start Scan picks
//! a repository, a branch and a scan type; the Scans list shows each
//! scan's status, and Findings lists what they found, worst first.

use dioxus::prelude::*;
use protocol::types::{Project, SecurityFinding, SecurityScan, StartSecurityScan};
use transport::{Connector, DefaultConnector};

use super::{Empty, NOTE, SECTIONS, SEVERITIES, SMALL};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{relative, t, tf, tn};
use crate::messages::host_error;
use crate::settings::{Failure, INPUT, Load, PRIMARY, SELECT, use_load};

// i18n: not translatable (host paths).
const SCANS: &str = "/api/security/scans";
// i18n: not translatable (host paths).
const FINDINGS: &str = "/api/security/findings";
// i18n: not translatable (host paths).
const REPOSITORIES: &str = "/api/repositories";
const POLL: std::time::Duration = std::time::Duration::from_secs(3);

/// Scan types: what the host calls each and its label key.
// i18n: not translatable (scan type names the host knows)
pub const KINDS: [(&str, &str); 3] = [
    ("dependencies", "security.scan.kind.dependencies"),
    ("secrets", "security.scan.kind.secrets"),
    ("code", "security.scan.kind.code"),
];

fn kind_label(kind: &str) -> String {
    KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or_else(|| kind.to_owned(), |(_, key)| t(key))
}

/// A scan's state: its label key and badge colours.
pub fn state_style(state: &str) -> (&'static str, &'static str) {
    match state {
        // i18n: not translatable (scan states the host reports)
        "running" => (
            "security.scan.state.running",
            "bg-sky-500/15 text-sky-700 dark:text-sky-300",
        ),
        // i18n: not translatable (scan states the host reports)
        "done" => (
            "security.scan.state.done",
            "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300",
        ),
        // i18n: not translatable (scan states the host reports)
        "failed" => (
            "security.scan.state.failed",
            "bg-red-500/15 text-red-700 dark:text-red-300",
        ),
        _ => (
            "security.scan.state.queued",
            "bg-muted text-muted-foreground",
        ),
    }
}

/// True while a scan has not ended.
pub fn is_live(scan: &SecurityScan) -> bool {
    // i18n: not translatable (scan states the host reports)
    matches!(scan.state.as_str(), "queued" | "running")
}

/// The last part of a repository's folder, as a short name.
pub fn short_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(path)
}

/// The severity's label key and dot colour.
fn severity_style(severity: &str) -> (&'static str, &'static str) {
    let at = db_order(severity);
    SEVERITIES[at]
}

/// Where a severity sits, worst first; unknown ones count as info.
pub fn db_order(severity: &str) -> usize {
    // i18n: not translatable (severities the host reports)
    ["critical", "high", "medium", "low", "info"]
        .iter()
        .position(|s| *s == severity)
        .unwrap_or(4)
}

#[component]
pub fn Scans() -> Element {
    let (projects, _) = use_load::<Vec<Project>>(REPOSITORIES);
    let (scans, mut again) = use_load::<Vec<SecurityScan>>(SCANS);
    // Re-read the list while a scan has not ended.
    let _live = use_resource(move || async move {
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(POLL).await;
            let live = matches!(&*scans.peek(), Load::Ready(all) if all.iter().any(is_live));
            if live {
                again += 1;
            }
        }
    });
    let known: Vec<Project> = match projects() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    rsx! {
        StartScan { projects: known.clone(), on_start: move |_| again += 1 }
        match scans() {
            Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
            Load::Failed(why) => rsx! { Failure { text: Some(why) } },
            Load::Ready(all) if all.is_empty() => rsx! { Empty { text: t(SECTIONS[6].empty) } },
            Load::Ready(all) => rsx! {
                ul { "aria-label": t("security.section.scans"), class: "flex flex-col divide-y rounded-md border",
                    for scan in all {
                        ScanRow { key: "{scan.id}", project: known.iter().find(|p| p.path == scan.repo).map(|p| p.id.clone()), scan }
                    }
                }
            },
        }
    }
}

#[component]
fn ScanRow(scan: SecurityScan, project: Option<String>) -> Element {
    let (state_key, badge) = state_style(&scan.state);
    let branch = scan
        .branch
        .clone()
        .unwrap_or_else(|| t("security.scan.workingCopy"));
    rsx! {
        li { class: "flex flex-col gap-1 p-3",
            div { class: "flex flex-wrap items-center gap-2",
                span { class: "font-medium", {short_name(&scan.repo).to_owned()} }
                span { class: SMALL, {branch} }
                span { class: SMALL, {kind_label(&scan.kind)} }
                span { class: "rounded px-1.5 py-0.5 text-xs font-medium {badge}", {t(state_key)} }
                span { class: "ml-auto {SMALL}", {relative(scan.created_at)} }
            }
            div { class: "flex flex-wrap items-center gap-3",
                if !is_live(&scan) {
                    span { class: NOTE, {tn("security.scan.findings", scan.findings, &[])} }
                }
                if let (Some(project), Some(session)) = (project, scan.session_id.clone()) {
                    Link {
                        class: "text-sm underline underline-offset-2",
                        to: Route::ProjectSession { id: project, session_id: session },
                        {t("security.scan.openSession")}
                    }
                }
            }
            if let Some(note) = scan.error.clone() {
                p { class: SMALL, {note} }
            }
        }
    }
}

#[component]
fn StartScan(projects: Vec<Project>, on_start: EventHandler<SecurityScan>) -> Element {
    let host = use_host();
    let mut project = use_signal(String::new);
    let mut branch = use_signal(String::new);
    let mut kind = use_signal(|| KINDS[0].0.to_owned());
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let chosen = if project().is_empty() {
        projects.first().map(|p| p.id.clone()).unwrap_or_default()
    } else {
        project()
    };
    let start = {
        let chosen = chosen.clone();
        move |e: FormEvent| {
            e.prevent_default();
            let host = host.clone();
            let body = StartSecurityScan {
                project_id: chosen.clone(),
                branch: Some(branch()).filter(|b| !b.trim().is_empty()),
                kind: kind(),
            };
            spawn(async move {
                busy.set(true);
                error.set(None);
                match host.post::<_, SecurityScan>(SCANS, &body).await {
                    Ok(scan) => on_start.call(scan),
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    rsx! {
        form { "aria-label": t("security.scan.start"), class: "flex flex-col gap-3 rounded-md border p-3", onsubmit: start,
            div { class: "grid grid-cols-1 gap-2 sm:grid-cols-3",
                label { class: "flex flex-col gap-1 text-sm",
                    {t("security.scan.repository")}
                    select { class: SELECT, value: "{chosen}", onchange: move |e| project.set(e.value()),
                        for p in projects.iter() {
                            option { key: "{p.id}", value: "{p.id}", {p.name.clone()} }
                        }
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("security.scan.branch")}
                    input {
                        class: INPUT,
                        value: "{branch}",
                        placeholder: t("security.scan.workingCopy"),
                        oninput: move |e| branch.set(e.value()),
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("security.scan.type")}
                    select { class: SELECT, value: "{kind}", onchange: move |e| kind.set(e.value()),
                        for (k , key) in KINDS {
                            option { key: "{k}", value: "{k}", {t(key)} }
                        }
                    }
                }
            }
            div { class: "flex items-center gap-2",
                button { class: PRIMARY, r#type: "submit", disabled: busy() || chosen.is_empty(),
                    {if busy() { t("security.scan.starting") } else { t("security.scan.start") }}
                }
                if projects.is_empty() {
                    span { class: SMALL, {t("security.scan.noRepositories")} }
                }
            }
            Failure { text: error() }
        }
    }
}

#[component]
pub fn Findings() -> Element {
    let (findings, _) = use_load::<Vec<SecurityFinding>>(FINDINGS);
    match findings() {
        Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
        Load::Failed(why) => rsx! { Failure { text: Some(why) } },
        Load::Ready(all) if all.is_empty() => rsx! { Empty { text: t(SECTIONS[1].empty) } },
        Load::Ready(all) => rsx! {
            p { class: NOTE, {tn("security.finding.count", all.len() as i64, &[])} }
            ul { "aria-label": t("security.section.findings"), class: "flex flex-col divide-y rounded-md border",
                for finding in all {
                    FindingRow { key: "{finding.id}", finding }
                }
            }
        },
    }
}

#[component]
fn FindingRow(finding: SecurityFinding) -> Element {
    let (severity_key, dot) = severity_style(&finding.severity);
    let package = match (&finding.package, &finding.version) {
        (Some(p), Some(v)) => Some(tf(
            "security.finding.package",
            &[("package", p), ("version", v)],
        )),
        (Some(p), None) => Some(p.clone()),
        _ => None,
    };
    rsx! {
        li { class: "flex flex-col gap-1 p-3",
            div { class: "flex flex-wrap items-center gap-2",
                span { class: "flex items-center gap-1.5 text-xs font-medium",
                    span { class: "size-2 rounded-full {dot}" }
                    {t(severity_key)}
                }
                span { class: "font-medium", {finding.title.clone()} }
            }
            div { class: "flex flex-wrap gap-x-3 gap-y-1 {SMALL}",
                if let Some(package) = package {
                    span { {package} }
                }
                if let Some(advisory) = finding.advisory.clone() {
                    span { {advisory} }
                }
                span { {short_name(&finding.repo).to_owned()} }
                span { {finding.scanner.clone()} }
                span { {tf("security.finding.seen", &[("when", &relative(finding.updated_at))])} }
            }
            if !finding.detail.is_empty() {
                p { class: "font-mono text-xs whitespace-pre-wrap break-all text-muted-foreground", {finding.detail.clone()} }
            }
            if let Some(fix) = finding.fix.clone() {
                p { class: "text-sm", {tf("security.finding.fix", &[("fix", &fix)])} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_are_live_until_they_end() {
        let mut scan = SecurityScan {
            state: "queued".into(),
            ..Default::default()
        };
        assert!(is_live(&scan));
        scan.state = "done".into();
        assert!(!is_live(&scan));
        assert_eq!(state_style("failed").0, "security.scan.state.failed");
        assert_eq!(state_style("odd").0, "security.scan.state.queued");
    }

    #[test]
    fn names_and_severities_read_plainly() {
        assert_eq!(short_name("/home/me/src/web/"), "web");
        assert_eq!(short_name("C:\\src\\api"), "api");
        assert_eq!(db_order("high"), 1);
        assert_eq!(db_order("weird"), 4);
        assert_eq!(severity_style("critical").0, "security.severity.critical");
    }
}
