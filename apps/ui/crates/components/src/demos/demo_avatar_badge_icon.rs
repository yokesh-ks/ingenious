use dioxus::prelude::*;
use icons::Plus;

use crate::ui::avatar::{Avatar, AvatarBadge, AvatarFallback, AvatarImage};

#[component]
pub fn DemoAvatarBadgeIcon() -> Element {
    rsx! {
        Avatar {
            AvatarImage { src: "/favicon.svg", alt: "@rustify" }
            AvatarFallback { "RS" }
            AvatarBadge {
                Plus {}
            }
        }
    }
}
