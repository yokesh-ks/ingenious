//! The pages inside the shell. Each is a stand-in until its feature is
//! rebuilt in Dioxus (Epic #615); the shell, its rail and breadcrumb are
//! real now, so every React address opens here.

use dioxus::prelude::*;

use crate::app::Route;
use crate::i18n::t;

/// A page whose feature is not rebuilt yet.
#[component]
pub fn ComingSoon() -> Element {
    rsx! {
        div { class: "flex h-full items-center justify-center p-8 text-sm text-muted-foreground",
            {t("pages.comingSoonPage.comingSoon")}
        }
    }
}

/// An address no page answers.
#[component]
pub fn PageNotFound() -> Element {
    rsx! {
        div { class: "flex h-full flex-col items-center justify-center gap-2 p-8 text-sm",
            p { {t("app.pageNotFound")} }
            Link { to: Route::Work {}, class: "underline", {t("app.goToYourProjects")} }
        }
    }
}
