// SPDX-License-Identifier: Apache-2.0
//! Chain of Thought (PRD 2.0 §19.1, Issue #442): the agent's reasoning as
//! numbered steps joined by a line, folded to its first step until opened.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::i18n::{t, tn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThoughtState {
    Done,
    Active,
    Pending,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thought {
    pub label: String,
    pub detail: Option<String>,
    pub state: ThoughtState,
}

#[component]
pub fn ChainOfThought(steps: Vec<Thought>, #[props(default)] open: bool) -> Element {
    let mut open = use_signal(|| open);
    let count = steps.len();
    let shown = if open() { count } else { count.min(1) };
    let heading = tn("aiElements.chainOfThought.steps", count as i64, &[]);
    rsx! {
        div {
            "data-slot": "chain-of-thought",
            class: "flex flex-col gap-1.5 text-xs",
            button {
                r#type: "button",
                aria_expanded: if open() { "true" } else { "false" },
                class: "flex items-center gap-1.5 self-start text-muted-foreground hover:text-foreground",
                onclick: move |_| open.set(!open()),
                Icon { icon: IconType::Brain, class: "size-3.5" }
                span { "{heading}" }
                Icon { icon: if open() { IconType::ChevronUp } else { IconType::ChevronDown }, class: "size-3.5" }
            }
            ol { class: "flex flex-col",
                for (i, step) in steps.into_iter().take(shown).enumerate() {
                    li { key: "{i}", "data-state": match step.state { ThoughtState::Done => "done", ThoughtState::Active => "active", ThoughtState::Pending => "pending" },
                        class: "relative flex gap-2 pb-2 last:pb-0",
                        div { class: "flex flex-col items-center",
                            span {
                                class: match step.state {
                                    ThoughtState::Done => "flex size-4 shrink-0 items-center justify-center rounded-full bg-muted text-[10px]",
                                    ThoughtState::Active => "flex size-4 shrink-0 items-center justify-center rounded-full bg-primary text-[10px] text-primary-foreground",
                                    ThoughtState::Pending => "flex size-4 shrink-0 items-center justify-center rounded-full border text-[10px] text-muted-foreground",
                                },
                                "{i + 1}"
                            }
                            if i + 1 < shown {
                                span { aria_hidden: "true", class: "mt-1 w-px flex-1 bg-border" }
                            }
                        }
                        div { class: "flex min-w-0 flex-col gap-0.5",
                            span { class: if step.state == ThoughtState::Pending { "text-muted-foreground" } else { "" }, "{step.label}" }
                            if let Some(detail) = &step.detail {
                                span { class: "text-muted-foreground", "{detail}" }
                            }
                        }
                    }
                }
            }
            if !open() && count > 1 {
                span { class: "pl-6 text-muted-foreground", {t("aiElements.chainOfThought.more")} }
            }
        }
    }
}
