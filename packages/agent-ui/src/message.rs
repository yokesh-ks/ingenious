//! The two kinds of text in a chat: the user's message in a bubble, and
//! the assistant's reply as it streams.

use dioxus::prelude::*;

use components::icon::{Icon, IconType};

/// The user's message: attachment names, then the text in a bubble, then
/// `footer` (a time, a Copy button) under it.
#[component]
pub fn UserBubble(
    text: String,
    /// Names of attached images.
    #[props(default)]
    images: Vec<String>,
    #[props(default = VNode::empty())] footer: Element,
) -> Element {
    rsx! {
        div { "data-slot": "user-bubble", class: "flex flex-col items-end gap-1",
            if !images.is_empty() {
                div { class: "flex flex-wrap justify-end gap-1",
                    for name in images {
                        span { class: "inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-xs text-muted-foreground",
                            Icon { icon: IconType::Image, class: "size-3.5" }
                            "{name}"
                        }
                    }
                }
            }
            if !text.is_empty() {
                div {
                    "data-testid": "message-text",
                    class: "max-w-[85%] rounded-2xl bg-muted px-4 py-2 text-sm whitespace-pre-wrap",
                    "{text}"
                }
            }
            {footer}
        }
    }
}

/// The assistant's text, with a caret while more is coming.
#[component]
pub fn StreamingText(text: String, #[props(default)] streaming: bool) -> Element {
    rsx! {
        div {
            "data-slot": "streaming-text",
            "data-streaming": if streaming { "true" } else { "false" },
            aria_busy: if streaming { "true" } else { "false" },
            class: "text-sm leading-relaxed whitespace-pre-wrap break-words",
            "{text}"
            if streaming {
                span {
                    aria_hidden: "true",
                    class: "ml-0.5 inline-block h-4 w-1.5 animate-pulse rounded-sm bg-foreground/60 align-text-bottom motion-reduce:animate-none",
                }
            }
        }
    }
}
