//! The rail's Reviewer section (PRD 2.0 §12): automated AI reviews of the
//! developer's pull requests. Config (#536) sets which repositories are
//! reviewed and how, and each repository may override the defaults (#537).
//! Jobs (#539) lists the reviews.

mod config;
mod detail;
mod jobs;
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

/// Jobs first, then Configuration.
#[component]
fn ReviewerTabs() -> Element {
    let mut on_config = use_signal(|| false);
    let tab = |on: bool| {
        if on {
            "border-b-2 border-foreground px-3 py-1.5 text-sm font-medium"
        } else {
            "border-b-2 border-transparent px-3 py-1.5 text-sm text-muted-foreground hover:text-foreground"
        }
    };
    rsx! {
        div { role: "tablist", class: "flex gap-1 border-b",
            button {
                r#type: "button",
                role: "tab",
                "aria-selected": !on_config(),
                class: tab(!on_config()),
                onclick: move |_| on_config.set(false),
                {t("reviewer.jobs.title")}
            }
            button {
                r#type: "button",
                role: "tab",
                "aria-selected": on_config(),
                class: tab(on_config()),
                onclick: move |_| on_config.set(true),
                {t("reviewer.config.title")}
            }
        }
        if on_config() {
            ReviewerConfigSection {}
        } else {
            jobs::JobsSection {}
        }
    }
}
