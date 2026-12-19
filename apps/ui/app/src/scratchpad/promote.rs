//! Promoting a scratchpad (#614): to a Work Wiki page or published as an
//! artifact, with links to what it became.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::Scratchpad;

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;
use crate::settings::{GHOST, OUTLINE};

/// The host path that promotes scratchpad `id` to `target` (wiki or
/// artifact).
pub fn promote_path(id: &str, target: &str) -> String {
    format!("/api/scratchpads/{id}/promote/{target}")
}

/// The address an artifact's page opens at.
pub fn artifact_url(base: &str, id: &str) -> String {
    format!("{}/a/{id}", base.trim_end_matches('/'))
}

/// Why the buttons are off, if they are: a title and text are needed, and
/// what is shown must be saved first.
pub fn blocked(title: &str, body: &str, saved: bool) -> Option<&'static str> {
    if title.trim().is_empty() {
        Some("scratchpad.promoteNeedsTitle")
    } else if body.trim().is_empty() {
        Some("scratchpad.promoteNeedsText")
    } else if !saved {
        Some("scratchpad.promoteNeedsSave")
    } else {
        None
    }
}

/// The two buttons and the links to what the scratchpad became.
#[component]
pub fn PromoteBar(
    shown: Scratchpad,
    title: String,
    body: String,
    saved: bool,
    onpromoted: EventHandler<(Scratchpad, &'static str)>,
    onerror: EventHandler<String>,
) -> Element {
    let host = use_host();
    let mut busy = use_signal(|| false);
    let why = blocked(&title, &body, saved);
    let run = {
        let host = host.clone();
        let id = shown.id.clone();
        move |target: &'static str, done: &'static str| {
            let host = host.clone();
            let path = promote_path(&id, target);
            spawn(async move {
                busy.set(true);
                match host.post::<_, Scratchpad>(&path, &()).await {
                    Ok(saved) => onpromoted.call((saved, done)),
                    Err(e) => onerror.call(host_error(&e)),
                }
                busy.set(false);
            });
        }
    };
    let to_wiki = run.clone();
    let to_artifact = run;
    let off = why.is_some() || busy();
    let hint = why.map(t);
    rsx! {
        div { class: "flex flex-wrap items-center gap-2", "data-promote": "",
            button {
                r#type: "button",
                class: OUTLINE,
                disabled: off,
                title: hint.clone(),
                "data-action": "promote-wiki",
                onclick: move |_| to_wiki("wiki", "scratchpad.promotedToWiki"),
                Icon { icon: IconType::Upload, class: "size-4" }
                if shown.wiki_page_id.is_some() { {t("scratchpad.updateWiki")} } else { {t("scratchpad.promoteToWiki")} }
            }
            button {
                r#type: "button",
                class: OUTLINE,
                disabled: off,
                title: hint,
                "data-action": "promote-artifact",
                onclick: move |_| to_artifact("artifact", "scratchpad.publishedAsArtifact"),
                Icon { icon: IconType::Upload, class: "size-4" }
                if shown.artifact_id.is_some() { {t("scratchpad.republishArtifact")} } else { {t("scratchpad.publishAsArtifact")} }
            }
            if let Some(page) = shown.wiki_page_id.clone() {
                Link {
                    class: GHOST,
                    to: Route::WorkSpace { page: "wiki".into() },
                    "data-link": "wiki",
                    onclick: move |_| crate::work::wiki::open_page(page.clone()),
                    {t("scratchpad.openWikiPage")}
                }
            }
            if let Some(artifact) = shown.artifact_id.clone() {
                a {
                    class: GHOST,
                    href: artifact_url(host.base(), &artifact),
                    target: "_blank",
                    rel: "noopener",
                    "data-link": "artifact",
                    Icon { icon: IconType::ExternalLink, class: "size-4" }
                    {t("scratchpad.openArtifact")}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promotion_needs_a_title_text_and_a_save() {
        assert_eq!(
            blocked(" ", "x", true),
            Some("scratchpad.promoteNeedsTitle")
        );
        assert_eq!(blocked("T", " ", true), Some("scratchpad.promoteNeedsText"));
        assert_eq!(
            blocked("T", "x", false),
            Some("scratchpad.promoteNeedsSave")
        );
        assert_eq!(blocked("T", "x", true), None);
    }

    #[test]
    fn paths_name_the_scratchpad_and_the_target() {
        assert_eq!(
            promote_path("p1", "wiki"),
            "/api/scratchpads/p1/promote/wiki"
        );
        assert_eq!(artifact_url("http://h:1/", "a1"), "http://h:1/a/a1");
    }
}
