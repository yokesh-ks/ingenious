// SPDX-License-Identifier: Apache-2.0
//! Suggestion (Issue #445): prompts offered as chips; picking one sends
//! it as the user's message. Modelled on ai-elements' Suggestion.

use dioxus::prelude::*;

use crate::i18n::t;

/// A row of suggested prompts.
#[component]
pub fn Suggestions(items: Vec<String>, onpick: EventHandler<String>) -> Element {
    if items.is_empty() {
        return rsx! {};
    }
    rsx! {
        div {
            "data-slot": "suggestions",
            role: "group",
            aria_label: t("aiElements.suggestion.title"),
            class: "flex flex-wrap gap-2",
            for (i, item) in items.into_iter().enumerate() {
                button {
                    key: "{i}",
                    r#type: "button",
                    class: "rounded-full border bg-background px-3 py-1 text-xs hover:bg-accent",
                    onclick: {
                        let item = item.clone();
                        move |_| onpick.call(item.clone())
                    },
                    "{item}"
                }
            }
        }
    }
}
