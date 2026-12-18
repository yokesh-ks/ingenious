//! The box a message is typed in: Enter sends, Shift+Enter starts a new
//! line, and while the agent works a Stop button ends its turn
//! (Issue #624). A chat can send a quick answer, which offers the model
//! no tools. Built from Prompt Input, with the Model Selector and the
//! context meter in its tool row (Issue #445).

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use protocol::types::{ModelCatalog, SessionModel};

use super::search_mode::{SearchControl, SearchModePicker, SearchScopePicker};
use super::state::ContextUse;
use crate::ai_elements::{ContextUsage, ModelSelector, PromptInput};
use crate::i18n::t;

/// What the user sent: the text and whether the turn may use tools.
#[derive(Clone, Debug, PartialEq)]
pub struct Outgoing {
    pub text: String,
    pub tools: bool,
}

/// The model controls a session's composer shows: the choices, the
/// current pick and where a new pick goes.
#[derive(Clone, PartialEq)]
pub struct ModelControl {
    pub catalog: ModelCatalog,
    pub value: SessionModel,
    pub onchange: EventHandler<SessionModel>,
}

/// The message box, built from Prompt Input. `busy` shows Stop while a
/// turn runs; a message sent then steers the running turn. With `model`,
/// the tool row holds the Model Selector; `context` shows how full the
/// model's context is.
#[component]
pub fn Composer(
    busy: bool,
    onsend: EventHandler<Outgoing>,
    onstop: Option<EventHandler<()>>,
    /// Offer the quick-answer toggle, as chats do.
    #[props(default)]
    quick_answer: bool,
    #[props(default)] disabled: bool,
    #[props(default)] model: Option<ModelControl>,
    /// A chat's search mode, sources and sites, in the tool row (issues
    /// #465 and #466).
    #[props(default)]
    search: Option<SearchControl>,
    #[props(default)] context: ContextUse,
) -> Element {
    let value = use_signal(String::new);
    let mut quick = use_signal(|| false);
    rsx! {
        PromptInput {
            value,
            placeholder: t("session.composer.askIngeniousToDoSomething"),
            busy,
            disabled,
            onstop,
            onsubmit: move |text: String| onsend.call(Outgoing { text, tools: !*quick.peek() }),
            tools: rsx! {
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
                if let Some(model) = model {
                    ModelSelector {
                        catalog: model.catalog,
                        value: model.value,
                        onchange: model.onchange,
                        disabled: busy,
                    }
                }
                if let Some(search) = search {
                    SearchModePicker {
                        value: search.value.mode,
                        onchange: {
                            let settings = search.value.clone();
                            move |mode| {
                                let mut next = settings.clone();
                                next.mode = mode;
                                search.onchange.call(next);
                            }
                        },
                        disabled: busy,
                    }
                    SearchScopePicker { value: search.value.clone(), onchange: search.onchange, disabled: busy }
                }
                ContextUsage { tokens: context.tokens, window: context.window }
            },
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

    #[test]
    fn the_tool_row_holds_the_model_selector_and_the_context_meter() {
        let mut dom = VirtualDom::new(|| {
            let model = ModelControl {
                catalog: crate::ai_elements::model_selector::sample_catalog(),
                value: SessionModel {
                    provider: "local".into(),
                    model: "llama".into(),
                    effort: Default::default(),
                },
                onchange: EventHandler::new(|_| {}),
            };
            rsx! {
                Composer {
                    busy: false,
                    onsend: |_| {},
                    model,
                    context: ContextUse { tokens: 50_000, window: Some(200_000) },
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(r#"data-slot="prompt-input""#), "{html}");
        assert!(html.contains(r#"data-slot="model-selector""#), "{html}");
        assert!(html.contains(r#"aria-valuenow="25""#), "{html}");
    }
}
