//! Lucide icons drawn as decoration: hidden from screen readers and with
//! no English `<title>`, so an icon never reads aloud in the wrong
//! language. A control that shows only an icon names itself with a
//! translated `aria-label`. Use these in place of the `icons` crate's
//! own components, which add an English title; `scripts/check-ui.sh`
//! fails on those.

use dioxus::prelude::*;
pub use icons::IconType;
use icons::common::icon_registry_getter::get_icon_elements;

/// Any Lucide icon by its [`IconType`].
#[component]
pub fn Icon(icon: IconType, class: Option<String>) -> Element {
    let elements = get_icon_elements(icon).unwrap_or(&[]);
    let class = tw_merge::tw_merge!("", class.as_deref().unwrap_or(""));
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "24",
            height: "24",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            "stroke-width": "2",
            "stroke-linecap": "round",
            "stroke-linejoin": "round",
            "aria-hidden": "true",
            "focusable": "false",
            class: "{class}",
            "data-name": "{icon}",
            for element in elements.iter() {
                {element.to_dioxus_element()}
            }
        }
    }
}

macro_rules! named {
    ($($name:ident),* $(,)?) => {
        $(
            #[doc = concat!("The ", stringify!($name), " icon.")]
            #[component]
            pub fn $name(class: Option<String>) -> Element {
                rsx! { Icon { icon: IconType::$name, class } }
            }
        )*
    };
}

named!(
    AlignCenter,
    AlignHorizontalSpaceAround,
    AlignLeft,
    AlignRight,
    ArrowDown,
    ArrowDownWideNarrow,
    ArrowRight,
    ArrowUp,
    ArrowUpNarrowWide,
    ArrowUpRight,
    AtSign,
    BadgeCheck,
    Bell,
    Blocks,
    Bluetooth,
    Bold,
    Calendar,
    Check,
    ChevronDown,
    ChevronRight,
    ChevronUp,
    ChevronsUpDown,
    CircleAlert,
    CircleDashed,
    CirclePlus,
    CircleX,
    Cloud,
    Compass,
    Copy,
    CornerDownLeft,
    CreditCard,
    Ellipsis,
    ExternalLink,
    File,
    Folder,
    Globe,
    Image,
    Info,
    Italic,
    LayoutTemplate,
    Loader,
    LoaderCircle,
    LogIn,
    Mail,
    Maximize,
    Minimize,
    Minus,
    PanelLeft,
    Paperclip,
    Pencil,
    Plus,
    RefreshCcw,
    Search,
    Share2,
    Sparkles,
    Star,
    Trash2,
    TriangleAlert,
    Underline,
    Upload,
    WandSparkles,
    X,
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_hidden_and_untitled() {
        let html =
            dioxus_ssr::render_element(rsx! { Icon { icon: IconType::Check, class: "size-4" } });
        assert!(html.contains("aria-hidden=\"true\""), "{html}");
        assert!(!html.contains("<title"), "{html}");
        assert!(html.contains("<path"), "{html}");
        let named = dioxus_ssr::render_element(rsx! { Check {} });
        assert!(!named.contains("<title"), "{named}");
    }
}
