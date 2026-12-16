//! The root component and routes.

use dioxus::prelude::*;
use icons::Sparkles;
use tw_merge::tw_merge;

const TAILWIND: Asset = asset!("/assets/tailwind.css");

/// The routes of the app. Each SideRail feature gets its own route as it is
/// rebuilt in Dioxus (Epic #615).
#[derive(Clone, Debug, PartialEq, Routable)]
pub enum Route {
    #[route("/")]
    Home {},
}

#[component]
pub fn App() -> Element {
    rsx! {
        document::Title { "Ingenious" }
        document::Link { rel: "stylesheet", href: TAILWIND }
        Router::<Route> {}
    }
}

/// The class list for the home page's heading, merged so a caller's classes
/// win over the defaults.
pub fn heading_class(extra: Option<&str>) -> String {
    tw_merge!(
        "flex items-center gap-2 text-2xl font-semibold",
        extra.unwrap_or_default()
    )
}

#[component]
fn Home() -> Element {
    rsx! {
        main { class: "flex min-h-screen items-center justify-center",
            h1 { class: heading_class(None),
                Sparkles { class: "size-6" }
                "Ingenious"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_class_lets_the_caller_override_the_size() {
        let class = heading_class(Some("text-sm"));
        assert!(class.contains("text-sm"));
        assert!(!class.contains("text-2xl"));
    }

    #[test]
    fn home_is_the_root_route() {
        assert_eq!(Route::Home {}.to_string(), "/");
    }
}
