use dioxus::prelude::*;

use crate::ui::avatar::{Avatar, AvatarFallback, AvatarGroup, AvatarGroupCount, AvatarImage};

#[component]
pub fn DemoAvatarGroupCount() -> Element {
    rsx! {
        AvatarGroup {
            Avatar {
                AvatarImage { src: "/favicon.svg", alt: "@alice" }
                AvatarFallback { "AL" }
            }
            Avatar {
                AvatarImage { src: "/favicon.svg", alt: "@bob" }
                AvatarFallback { "BO" }
            }
            Avatar {
                AvatarImage { src: "/favicon.svg", alt: "@carol" }
                AvatarFallback { "CA" }
            }
            AvatarGroupCount { "+3" }
        }
    }
}
