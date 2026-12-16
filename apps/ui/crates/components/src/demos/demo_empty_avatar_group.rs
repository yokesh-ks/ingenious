use crate::icon::Plus;
use dioxus::prelude::*;

use crate::ui::avatar::{Avatar, AvatarFallback, AvatarGroup, AvatarImage, AvatarSize};
use crate::ui::button::{Button, ButtonSize};
use crate::ui::empty::{
    Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle,
};

#[component]
pub fn DemoEmptyAvatarGroup() -> Element {
    rsx! {
        Empty {
            EmptyHeader {
                EmptyMedia {
                    AvatarGroup {
                        Avatar { size: AvatarSize::Lg,
                            AvatarImage { src: "/favicon.svg", alt: "@alice" }
                            AvatarFallback { "AL" }
                        }
                        Avatar { size: AvatarSize::Lg,
                            AvatarImage { src: "/favicon.svg", alt: "@bob" }
                            AvatarFallback { "BO" }
                        }
                        Avatar { size: AvatarSize::Lg,
                            AvatarImage { src: "/favicon.svg", alt: "@carol" }
                            AvatarFallback { "CA" }
                        }
                    }
                }
                EmptyTitle { "No Team Members" }
                EmptyDescription { "Invite your team to collaborate on this project." }
            }
            EmptyContent {
                Button { size: ButtonSize::Sm,
                    Plus {}
                    "Invite Members"
                }
            }
        }
    }
}
