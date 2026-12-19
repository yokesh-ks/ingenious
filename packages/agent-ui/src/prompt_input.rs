//! Prompt Input (Issue #445, shared in #604): the box a message is typed
//! in, with a tool row under it and the send or stop button. Enter sends,
//! Shift+Enter starts a new line. Modelled on ai-elements' PromptInput;
//! the apps/ui composer is built from it.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::i18n::t;

/// The box. `value` holds the text; `onsubmit` gets it trimmed, and the
/// box empties. `tools` sits at the left of the bottom row.
#[component]
pub fn PromptInput(
    value: Signal<String>,
    placeholder: String,
    onsubmit: EventHandler<String>,
    /// Shows Stop while true.
    #[props(default)]
    busy: bool,
    onstop: Option<EventHandler<()>>,
    #[props(default)] disabled: bool,
    #[props(default = VNode::empty())] tools: Element,
) -> Element {
    let mut value = value;
    let can_send = !disabled && !value.read().trim().is_empty();
    let mut submit = move || {
        let text = value.peek().trim().to_string();
        if disabled || text.is_empty() {
            return;
        }
        value.set(String::new());
        onsubmit.call(text);
    };
    rsx! {
        form {
            "data-slot": "prompt-input",
            aria_label: t("session.composer.composer"),
            onsubmit: move |event: FormEvent| {
                event.prevent_default();
                submit();
            },
            div { class: "flex flex-col rounded-2xl border bg-background shadow-xs focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/50",
                textarea {
                    class: "max-h-60 min-h-16 w-full resize-none bg-transparent p-3.5 text-sm outline-none",
                    placeholder: "{placeholder}",
                    aria_label: "{placeholder}",
                    value: "{value}",
                    disabled,
                    oninput: move |event: FormEvent| value.set(event.value()),
                    onkeydown: move |event: KeyboardEvent| {
                        if event.is_composing() {
                            return;
                        }
                        if event.key() == Key::Enter && !event.modifiers().shift() {
                            event.prevent_default();
                            submit();
                        }
                    },
                }
                div { class: "flex items-center gap-2 px-2 pb-2",
                    div { class: "flex min-w-0 flex-wrap items-center gap-1", {tools} }
                    div { class: "ml-auto flex items-center gap-2",
                        if busy {
                            if let Some(onstop) = onstop {
                                button {
                                    r#type: "button",
                                    aria_label: t("session.composer.stopTheAgent"),
                                    class: "inline-flex size-8 items-center justify-center rounded-md border hover:bg-muted",
                                    onclick: move |_| onstop.call(()),
                                    Icon { icon: IconType::Square, class: "size-3.5" }
                                }
                            }
                        }
                        button {
                            r#type: "submit",
                            aria_label: t("session.composer.sendMessage"),
                            disabled: !can_send,
                            class: "inline-flex size-8 items-center justify-center rounded-md bg-primary text-primary-foreground hover:bg-primary/90 disabled:opacity-50",
                            Icon { icon: IconType::ArrowUp, class: "size-4" }
                        }
                    }
                }
            }
        }
    }
}
