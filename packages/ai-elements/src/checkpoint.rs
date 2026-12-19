// SPDX-License-Identifier: Apache-2.0
//! Checkpoint (Issue #445): a mark in the conversation that the user can
//! go back to. Modelled on ai-elements' Checkpoint.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::i18n::t;

/// A line across the transcript with a label and, when `onrestore` is
/// given, a button to go back to this point.
#[component]
pub fn Checkpoint(label: String, onrestore: Option<EventHandler<()>>) -> Element {
    rsx! {
        div { "data-slot": "checkpoint", class: "flex items-center gap-2 py-1 text-xs text-muted-foreground",
            div { class: "h-px flex-1 bg-border" }
            span { "{label}" }
            if let Some(onrestore) = onrestore {
                button {
                    r#type: "button",
                    class: "inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:bg-accent hover:text-foreground",
                    onclick: move |_| onrestore.call(()),
                    Icon { icon: IconType::RotateCcw, class: "size-3" }
                    {t("aiElements.checkpoint.restore")}
                }
            }
            div { class: "h-px flex-1 bg-border" }
        }
    }
}
