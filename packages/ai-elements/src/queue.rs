// SPDX-License-Identifier: Apache-2.0
//! Queue (PRD 2.0 §19.1, Issue #442): work lined up for the agent, such as
//! messages sent while a turn runs or the next steps of a plan, each with
//! where it stands.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::i18n::{t, tn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueState {
    Waiting,
    Running,
    Done,
    Failed,
}

impl QueueState {
    fn name(self) -> &'static str {
        match self {
            QueueState::Waiting => "waiting",
            QueueState::Running => "running",
            QueueState::Done => "done",
            QueueState::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueItem {
    pub label: String,
    pub state: QueueState,
}

#[component]
pub fn Queue(
    #[props(into)] title: String,
    items: Vec<QueueItem>,
    /// Called with an item's index to take it off the queue; waiting items
    /// show a remove button when it is given.
    onremove: Option<EventHandler<usize>>,
) -> Element {
    let waiting = items
        .iter()
        .filter(|item| item.state == QueueState::Waiting)
        .count();
    rsx! {
        section {
            "data-slot": "queue",
            aria_label: "{title}",
            class: "flex flex-col gap-1 rounded-2xl border px-3.5 py-2.5 text-xs",
            div { class: "flex items-center gap-2",
                Icon { icon: IconType::ListTodo, class: "size-3.5 text-muted-foreground" }
                span { class: "font-medium", "{title}" }
                span { class: "ml-auto text-muted-foreground",
                    {tn("aiElements.queue.waiting", waiting as i64, &[])}
                }
            }
            ol { class: "flex flex-col gap-0.5",
                for (i, item) in items.into_iter().enumerate() {
                    li {
                        key: "{i}",
                        "data-state": item.state.name(),
                        class: "flex items-center gap-2",
                        Icon {
                            icon: match item.state {
                                QueueState::Waiting => IconType::Circle,
                                QueueState::Running => IconType::LoaderCircle,
                                QueueState::Done => IconType::CircleCheck,
                                QueueState::Failed => IconType::CircleX,
                            },
                            class: match item.state {
                                QueueState::Waiting => "size-3.5 shrink-0 text-muted-foreground",
                                QueueState::Running => "size-3.5 shrink-0 animate-spin motion-reduce:animate-none",
                                QueueState::Done => "size-3.5 shrink-0 text-green-600 dark:text-green-400",
                                QueueState::Failed => "size-3.5 shrink-0 text-destructive",
                            },
                        }
                        span {
                            class: if item.state == QueueState::Done { "min-w-0 flex-1 truncate text-muted-foreground line-through" } else { "min-w-0 flex-1 truncate" },
                            "{item.label}"
                        }
                        if let Some(onremove) = onremove.filter(|_| item.state == QueueState::Waiting) {
                            button {
                                r#type: "button",
                                title: t("aiElements.queue.remove"),
                                aria_label: t("aiElements.queue.remove"),
                                class: "rounded p-0.5 text-muted-foreground hover:bg-muted hover:text-foreground",
                                onclick: move |_| onremove.call(i),
                                Icon { icon: IconType::X, class: "size-3" }
                            }
                        }
                    }
                }
            }
        }
    }
}
