//! Confirmation (Issue #444): a card that asks the user to allow one step
//! the agent wants to take, then says how they answered. The step itself
//! (a command, a diff, a page) goes in as children; the answers as
//! buttons. Modelled on ai-elements' Confirmation.

use dioxus::prelude::*;

use crate::i18n::t;

/// Where a confirmation stands.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfirmationState {
    /// Waiting for the user.
    Requested,
    /// Allowed; the text says how ("Approved", "Always allowed").
    Accepted(String),
    /// Turned down; the text says so.
    Rejected(String),
}

/// How an answer button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionStyle {
    Primary,
    Secondary,
    Outline,
    Ghost,
}

impl ActionStyle {
    fn class(self) -> &'static str {
        match self {
            Self::Primary => PRIMARY,
            Self::Secondary => SECONDARY,
            Self::Outline => OUTLINE,
            Self::Ghost => GHOST,
        }
    }
}

/// One answer the user can give.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfirmAction {
    pub label: String,
    pub style: ActionStyle,
}

pub(crate) const PRIMARY: &str = "inline-flex h-8 items-center rounded-md bg-primary px-3 text-sm font-medium text-primary-foreground hover:bg-primary/90";
pub(crate) const SECONDARY: &str = "inline-flex h-8 items-center rounded-md bg-secondary px-3 text-sm font-medium text-secondary-foreground hover:bg-secondary/80";
pub(crate) const OUTLINE: &str = "inline-flex h-8 items-center rounded-md border bg-background px-3 text-sm font-medium hover:bg-accent";
pub(crate) const GHOST: &str =
    "inline-flex h-8 items-center rounded-md px-3 text-sm font-medium hover:bg-accent";

/// The card. `onaction` gets the index of the button pressed; without it
/// the card only shows what is asked (a share link's viewer, say).
#[component]
pub fn Confirmation(
    title: String,
    state: ConfirmationState,
    #[props(default)] actions: Vec<ConfirmAction>,
    onaction: Option<EventHandler<usize>>,
    children: Element,
) -> Element {
    match state {
        ConfirmationState::Accepted(text) => rsx! {
            p { "data-slot": "confirmation", "data-state": "accepted",
                class: "mb-1.5 text-xs font-medium text-muted-foreground",
                "{text}"
            }
        },
        ConfirmationState::Rejected(text) => rsx! {
            p { "data-slot": "confirmation", "data-state": "rejected",
                class: "mb-1.5 text-xs font-medium text-destructive",
                "{text}"
            }
        },
        ConfirmationState::Requested => rsx! {
            section {
                "data-slot": "confirmation",
                "data-state": "requested",
                role: "region",
                aria_label: t("chat.approvalPanel.approvalNeeded"),
                class: "mb-1.5 flex flex-col gap-4 overflow-hidden rounded-sm border border-[#e5ad1c] bg-card",
                header { class: "bg-[#e5ad1c] px-4 py-2 text-xs font-medium text-black", "{title}" }
                div { class: "flex flex-col gap-2 px-4", {children} }
                if let Some(onaction) = onaction {
                    div { class: "mb-4 flex flex-wrap gap-2 px-4",
                        for (i, action) in actions.into_iter().enumerate() {
                            button {
                                key: "{i}",
                                r#type: "button",
                                class: action.style.class(),
                                onclick: move |_| onaction.call(i),
                                "{action.label}"
                            }
                        }
                    }
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(state: ConfirmationState, answerable: bool) -> String {
        let mut dom = VirtualDom::new_with_props(
            move |(state, answerable): (ConfirmationState, bool)| {
                let actions = vec![
                    ConfirmAction {
                        label: "Allow".into(),
                        style: ActionStyle::Primary,
                    },
                    ConfirmAction {
                        label: "Deny".into(),
                        style: ActionStyle::Outline,
                    },
                ];
                rsx! {
                    Confirmation {
                        title: "Run this command?".to_string(),
                        state,
                        actions,
                        onaction: answerable.then(|| EventHandler::new(|_: usize| {})),
                        code { "cargo test" }
                    }
                }
            },
            (state, answerable),
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_request_shows_the_step_and_its_buttons_and_an_answer_only_the_outcome() {
        let html = render(ConfirmationState::Requested, true);
        assert!(html.contains("Run this command?"), "{html}");
        assert!(html.contains("cargo test"), "{html}");
        assert!(
            html.contains(">Allow<") && html.contains(">Deny<"),
            "{html}"
        );

        let html = render(ConfirmationState::Requested, false);
        assert!(!html.contains(">Allow<"), "{html}");

        let html = render(ConfirmationState::Rejected("Denied".into()), true);
        assert!(html.contains(r#"data-state="rejected""#), "{html}");
        assert!(
            html.contains("text-destructive") && !html.contains("cargo test"),
            "{html}"
        );
    }
}
