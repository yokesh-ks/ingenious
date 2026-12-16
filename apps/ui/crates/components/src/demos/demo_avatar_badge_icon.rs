use crate::icon::Plus;
use dioxus::prelude::*;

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
