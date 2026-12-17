//! The rail's Reviewer section (PRD 2.0 §12): automated AI reviews of the
//! developer's pull requests. Config (#536) sets which repositories are
//! reviewed and how, and each repository may override the defaults (#537).

mod config;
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
            ReviewerConfigSection {}
        }
    }
}
