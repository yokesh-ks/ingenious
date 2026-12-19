use crate::icon::Calendar;
use dioxus::prelude::*;

use crate::ui::avatar::{Avatar, AvatarFallback, AvatarImage};
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::hover_card::{HoverCard, HoverCardContent, HoverCardTrigger};

#[component]
pub fn DemoHoverCard() -> Element {
    rsx! {
        HoverCard {
            HoverCardTrigger {
                Button { variant: ButtonVariant::Link, "@rust-lang" }
            }
            HoverCardContent { class: "w-80",
                div { class: "flex gap-4",
                    Avatar {
                        AvatarImage { src: "/favicon.svg", alt: "@rust-lang" }
                        AvatarFallback { "RL" }
                    }
                    div { class: "flex flex-col gap-1",
                        h4 { class: "text-sm font-semibold", "@rust-lang" }
                        p { class: "text-sm text-muted-foreground",
                            "Empowering everyone to build reliable and efficient software."
                        }
                        div { class: "flex gap-2 items-center mt-2",
                            Calendar { class: "size-3.5 text-muted-foreground" }
                            span { class: "text-xs text-muted-foreground", "Active since 2010" }
                        }
                    }
                }
            }
        }
    }
}
