//! The rail's Reviewer section (PRD 2.0 §12): automated AI reviews of the
//! developer's pull requests. Config (#536) sets which repositories are
//! reviewed and how, and each repository may override the defaults (#537).
//! Jobs (#539) lists the reviews, and Memory (#541) holds what reviews keep
//! in mind.

mod config;
mod detail;
mod jobs;
mod memory;
mod metrics;
mod overrides;

pub use config::ReviewerConfigSection;

use dioxus::prelude::*;

use crate::i18n::t;

#[component]
pub fn ReviewerPage() -> Element {
    rsx! {
        main { class: "mx-auto flex w-full max-w-3xl flex-col gap-4 overflow-y-auto px-4 py-6",
            div {
                h2 { class: "text-xl font-semibold", {t("layout.section.reviewer")} }
                p { class: "text-sm text-muted-foreground", {t("reviewer.page.about")} }
            }
            ReviewerTabs {}
        }
    }
}

/// The page's tabs: Jobs first, then Configuration and Memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Jobs,
    Config,
    Memory,
    Metrics,
}

#[component]
fn ReviewerTabs() -> Element {
    let mut on = use_signal(|| Tab::Jobs);
    let class = |tab: Tab| {
        if on() == tab {
            "border-b-2 border-foreground px-3 py-1.5 text-sm font-medium"
        } else {
            "border-b-2 border-transparent px-3 py-1.5 text-sm text-muted-foreground hover:text-foreground"
        }
    };
    let tabs = [
        (Tab::Jobs, "reviewer.jobs.title"),
        (Tab::Config, "reviewer.config.title"),
        (Tab::Memory, "reviewer.memory.title"),
        (Tab::Metrics, "reviewer.metrics.title"),
    ];
    rsx! {
        div { role: "tablist", class: "flex gap-1 border-b",
            for (tab , key) in tabs {
                button {
                    r#type: "button",
                    role: "tab",
                    "aria-selected": on() == tab,
                    class: class(tab),
                    onclick: move |_| on.set(tab),
                    {t(key)}
                }
            }
        }
        match on() {
            Tab::Jobs => rsx! { jobs::JobsSection {} },
            Tab::Config => rsx! { ReviewerConfigSection {} },
            Tab::Memory => rsx! { memory::MemorySection {} },
            Tab::Metrics => rsx! { metrics::MetricsSection {} },
        }
    }
}
