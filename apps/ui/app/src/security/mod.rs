//! The rail's Security Hub (PRD 2.0 §13, #545): eight sections, each at
//! its own address under `/security`. Overview counts open findings and
//! threats by severity; the other sections explain what they will hold
//! until a scan or a connection fills them.

use dioxus::prelude::*;
use protocol::types::{SecurityOverview, SeverityCounts};

mod bot;
mod connections;
mod redteam;
mod scans;
mod sessions;
mod triage;

pub use bot::{UpgradeBanner, locked_bot};

use crate::app::Route;
use crate::i18n::{count, t, tf, tn};
use crate::settings::{Failure, Load, use_load};

// i18n: not translatable (host paths).
const OVERVIEW: &str = "/api/security/overview";
const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";

/// One section: its address and the keys of its label, the line under
/// its title and its empty state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecuritySection {
    pub slug: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub empty: &'static str,
}

/// The sections, in the order the page lists them.
// i18n: not translatable (addresses)
pub const SECTIONS: [SecuritySection; 8] = [
    SecuritySection {
        slug: "overview",
        label: "security.section.overview",
        about: "security.about.overview",
        empty: "security.empty.overview",
    },
    SecuritySection {
        slug: "findings",
        label: "security.section.findings",
        about: "security.about.findings",
        empty: "security.empty.findings",
    },
    SecuritySection {
        slug: "threats",
        label: "security.section.threats",
        about: "security.about.threats",
        empty: "security.empty.threats",
    },
    SecuritySection {
        slug: "red-teaming",
        label: "security.section.redTeaming",
        about: "security.about.redTeaming",
        empty: "security.empty.redTeaming",
    },
    SecuritySection {
        slug: "security-bot",
        label: "security.section.securityBot",
        about: "security.about.securityBot",
        empty: "security.empty.securityBot",
    },
    SecuritySection {
        slug: "connections",
        label: "security.section.connections",
        about: "security.about.connections",
        empty: "security.empty.connections",
    },
    SecuritySection {
        slug: "scans",
        label: "security.section.scans",
        about: "security.about.scans",
        empty: "security.empty.scans",
    },
    SecuritySection {
        slug: "sessions",
        label: "security.section.sessions",
        about: "security.about.sessions",
        empty: "security.empty.sessions",
    },
];

/// The section an address names, or the Overview.
pub fn section(slug: &str) -> SecuritySection {
    SECTIONS
        .into_iter()
        .find(|s| s.slug == slug)
        .unwrap_or(SECTIONS[0])
}

/// Where the host says who may ask the Security Bot (#553).
pub fn bot_access_path() -> &'static str {
    bot::ACCESS
}

/// The Overview's address.
pub fn overview_slug() -> String {
    SECTIONS[0].slug.to_owned()
}

#[component]
pub fn SecurityPage(section: String) -> Element {
    let on = self::section(&section);
    rsx! {
        main { class: "mx-auto flex w-full max-w-5xl flex-col gap-4 overflow-y-auto px-4 py-6 md:flex-row",
            nav { "aria-label": t("security.page.sections"), class: "flex shrink-0 flex-row flex-wrap gap-1 md:w-44 md:flex-col",
                for item in SECTIONS {
                    Link {
                        key: "{item.slug}",
                        to: Route::SecuritySection { section: item.slug.into() },
                        "aria-current": if item == on { "page" } else { "false" },
                        class: if item == on {
                            "rounded-md bg-muted px-3 py-1.5 text-sm font-medium"
                        } else {
                            "rounded-md px-3 py-1.5 text-sm text-muted-foreground hover:bg-muted/60 hover:text-foreground"
                        },
                        {t(item.label)}
                    }
                }
            }
            section { class: "flex min-w-0 flex-1 flex-col gap-4",
                div {
                    h2 { class: "text-xl font-semibold", {t(on.label)} }
                    p { class: NOTE, {t(on.about)} }
                }
                if on == SECTIONS[0] {
                    Overview {}
                } else if on == SECTIONS[1] {
                    triage::FindingsList { key: "{on.slug}", threats: false }
                } else if on == SECTIONS[2] {
                    triage::FindingsList { key: "{on.slug}", threats: true }
                } else if on == SECTIONS[3] {
                    redteam::RedTeaming {}
                } else if on == SECTIONS[4] {
                    bot::SecurityBotSection {}
                } else if on == SECTIONS[5] {
                    connections::Connections {}
                } else if on == SECTIONS[6] {
                    scans::Scans {}
                } else if on == SECTIONS[7] {
                    sessions::Sessions {}
                } else {
                    Empty { text: t(on.empty) }
                }
            }
        }
    }
}

#[component]
fn Empty(text: String) -> Element {
    rsx! {
        div { class: "rounded-lg border border-dashed p-6 text-center",
            p { class: NOTE, {text} }
        }
    }
}

/// Severities, worst first: label key and the colour of its dot.
const SEVERITIES: [(&str, &str); 5] = [
    ("security.severity.critical", "bg-red-600"),
    ("security.severity.high", "bg-orange-500"),
    ("security.severity.medium", "bg-amber-400"),
    ("security.severity.low", "bg-sky-500"),
    ("security.severity.info", "bg-muted-foreground"),
];

fn by_severity(counts: &SeverityCounts) -> [i64; 5] {
    [
        counts.critical,
        counts.high,
        counts.medium,
        counts.low,
        counts.info,
    ]
}

/// True when nothing has been scanned or found yet.
pub fn is_empty(seen: &SecurityOverview) -> bool {
    seen.scans == 0 && seen.findings.total() == 0 && seen.threats.total() == 0
}

#[component]
fn Overview() -> Element {
    let (seen, _) = use_load::<SecurityOverview>(OVERVIEW);
    match seen() {
        Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
        Load::Failed(why) => rsx! { Failure { text: Some(why) } },
        Load::Ready(seen) => {
            let findings = by_severity(&seen.findings);
            rsx! {
                section { "aria-label": t("security.overview.findings"), class: "flex flex-col gap-2",
                    h3 { class: "font-medium",
                        {tn("security.overview.openFindings", seen.findings.total(), &[])}
                    }
                    div { class: "grid grid-cols-2 gap-2 sm:grid-cols-5",
                        for (i , (key , dot)) in SEVERITIES.into_iter().enumerate() {
                            div { key: "{key}", class: "flex flex-col gap-1 rounded-md border p-3",
                                p { class: "flex items-center gap-1.5 {SMALL}",
                                    span { class: "size-2 rounded-full {dot}" }
                                    {t(key)}
                                }
                                p { class: "text-lg font-semibold tabular-nums", {count(findings[i].max(0) as u64)} }
                            }
                        }
                    }
                }
                div { class: "grid grid-cols-1 gap-2 sm:grid-cols-2",
                    div { class: "flex flex-col gap-0.5 rounded-md border p-3",
                        p { class: SMALL, {t("security.overview.threats")} }
                        p { class: "text-lg font-semibold tabular-nums", {count(seen.threats.total().max(0) as u64)} }
                        p { class: SMALL,
                            {tn("security.overview.criticalThreats", seen.threats.critical + seen.threats.high, &[])}
                        }
                    }
                    div { class: "flex flex-col gap-0.5 rounded-md border p-3",
                        p { class: SMALL, {t("security.overview.scans")} }
                        p { class: "text-lg font-semibold tabular-nums", {count(seen.scans.max(0) as u64)} }
                        p { class: SMALL,
                            {match seen.last_scan_at {
                                Some(at) => tf("security.overview.lastScan", &[("when", &crate::i18n::relative(at))]),
                                None => t("security.overview.noScanYet"),
                            }}
                        }
                    }
                }
                if is_empty(&seen) {
                    Empty { text: t(SECTIONS[0].empty) }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_has_an_address_and_unknown_ones_open_the_overview() {
        assert_eq!(SECTIONS.len(), 8);
        assert_eq!(section("threats").slug, "threats");
        assert_eq!(section("nope"), SECTIONS[0]);
        assert_eq!(overview_slug(), "overview");
    }

    #[test]
    fn the_overview_is_empty_until_something_is_scanned_or_found() {
        let mut seen = SecurityOverview::default();
        assert!(is_empty(&seen));
        seen.findings.low = 1;
        assert!(!is_empty(&seen));
        assert_eq!(by_severity(&seen.findings), [0, 0, 0, 1, 0]);
    }
}
