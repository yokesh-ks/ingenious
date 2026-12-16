//! The box a message is typed in: Enter sends, Shift+Enter starts a new
//! line, and while the agent works a Stop button ends its turn
//! (Issue #624). A chat can send a quick answer, which offers the model
//! no tools.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::i18n::t;

/// What the user sent: the text and whether the turn may use tools.
#[derive(Clone, Debug, PartialEq)]
pub struct Outgoing {
    pub text: String,
    pub tools: bool,
}

/// The message box. `busy` shows Stop while a turn runs; a message sent
/// then steers the running turn.
#[component]
pub fn Composer(
    busy: bool,
    onsend: EventHandler<Outgoing>,
    onstop: Option<EventHandler<()>>,
    /// Offer the quick-answer toggle, as chats do.
    #[props(default)]
    quick_answer: bool,
    #[props(default)] disabled: bool,
) -> Element {
    let mut value = use_signal(String::new);
    let mut quick = use_signal(|| false);
    let can_send = !disabled && !value.read().trim().is_empty();
    let mut submit = move || {
        let text = value.peek().trim().to_string();
        if disabled || text.is_empty() {
            return;
        }
        value.set(String::new());
        onsend.call(Outgoing {
            text,
            tools: !*quick.peek(),
        });
    };
    rsx! {
        form {
            aria_label: t("session.composer.composer"),
            class: "mx-auto w-full max-w-3xl px-4 pb-4",
            onsubmit: move |event: FormEvent| {
                event.prevent_default();
                submit();
            },
            div { class: "flex flex-col rounded-2xl border bg-background shadow-xs focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/50",
                textarea {
                    class: "max-h-60 min-h-16 w-full resize-none bg-transparent p-3.5 text-sm outline-none",
                    placeholder: t("session.composer.askIngeniousToDoSomething"),
                    aria_label: t("session.composer.askIngeniousToDoSomething"),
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
                    if quick_answer {
                        button {
                            r#type: "button",
                            aria_pressed: if quick() { "true" } else { "false" },
                            title: t("session.composer.replyFastWithNoTools"),
                            class: "inline-flex items-center gap-1 rounded-md px-2 py-1 text-xs text-muted-foreground hover:bg-muted aria-pressed:bg-secondary aria-pressed:text-foreground",
                            onclick: move |_| quick.toggle(),
                            Icon { icon: IconType::Zap, class: "size-3.5" }
                            span { class: "hidden sm:inline", {t("session.composer.quickAnswer")} }
                        }
                    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_shows_only_while_busy() {
        fn render(busy: bool) -> String {
            let mut dom = VirtualDom::new_with_props(
                move |busy: bool| {
                    rsx! {
                        Composer {
                            busy,
                            onsend: |_| {},
                            onstop: |_| {},
                            quick_answer: true,
                        }
                    }
                },
                busy,
            );
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }
        let stop = t("session.composer.stopTheAgent");
        assert!(render(true).contains(&stop));
        assert!(!render(false).contains(&stop));
        assert!(render(false).contains(&t("session.composer.quickAnswer")));
    }
}
