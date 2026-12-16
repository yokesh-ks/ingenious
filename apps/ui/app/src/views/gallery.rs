//! The component gallery: every copied Rust/UI component with its upstream
//! demos, so a change to the tokens or a component can be checked by eye in
//! light and dark (Issue #620).
//!
//! i18n: not translatable. The gallery is a tool for people working on the
//! UI and shows component names in English.

use std::collections::BTreeSet;

use dioxus::prelude::*;

use crate::app::Route;
use crate::views::gallery_demos::DEMOS;

/// The components that have demos, in name order.
pub fn component_names() -> Vec<&'static str> {
    DEMOS
        .iter()
        .map(|demo| demo.component)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The indices into [`DEMOS`] of one component's demos.
pub fn demos_of(component: &str) -> Vec<usize> {
    DEMOS
        .iter()
        .enumerate()
        .filter(|(_, demo)| demo.component == component)
        .map(|(index, _)| index)
        .collect()
}

/// A readable title for a snake_case name: `alert_dialog` reads `Alert dialog`.
pub fn title(name: &str) -> String {
    let words = name.replace('_', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The gallery's frame: the component list beside the chosen component's
/// demos, with a light and dark switch that scopes the theme to the gallery.
#[component]
pub fn Gallery(component: String) -> Element {
    let mut dark = use_signal(|| false);
    let theme = if dark() { "dark" } else { "light" };
    let names = component_names();
    let shown = if names.contains(&component.as_str()) {
        demos_of(&component)
    } else {
        Vec::new()
    };
    rsx! {
        div {
            "data-theme": theme,
            class: "flex min-h-screen bg-background text-foreground",
            nav { class: "w-56 shrink-0 border-r border-border p-3 text-sm",
                div { class: "mb-3 flex items-center justify-between",
                    span { class: "font-semibold", "Components" }
                    button {
                        class: "rounded-md border border-border px-2 py-1 text-xs",
                        onclick: move |_| dark.toggle(),
                        if dark() { "Light" } else { "Dark" }
                    }
                }
                ul { class: "flex flex-col gap-0.5",
                    for name in names {
                        li { key: "{name}",
                            Link {
                                class: if name == component { "block rounded px-2 py-1 bg-muted font-medium" } else { "block rounded px-2 py-1 hover:bg-muted" },
                                to: Route::Gallery { component: name.to_string() },
                                {title(name)}
                            }
                        }
                    }
                }
            }
            main { class: "flex min-w-0 flex-1 flex-col gap-8 p-8",
                if shown.is_empty() {
                    p { class: "text-muted-foreground", "Pick a component to see its demos." }
                }
                for index in shown {
                    section { key: "{index}", class: "flex flex-col gap-3",
                        h2 { class: "text-sm font-medium text-muted-foreground", {title(DEMOS[index].name)} }
                        div { class: "rounded-lg border border-border p-6",
                            DemoFrame { index }
                        }
                    }
                }
            }
        }
    }
}

/// Renders one demo in a scope of its own, so its hooks stay its own.
#[component]
fn DemoFrame(index: usize) -> Element {
    (DEMOS[index].render)()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(component: &str) -> String {
        let component = component.to_string();
        let mut dom = VirtualDom::new_with_props(GalleryAt, GalleryAtProps { component });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[component]
    fn GalleryAt(component: String) -> Element {
        use_hook(|| {
            let start =
                dioxus::history::MemoryHistory::with_initial_path(format!("/gallery/{component}"));
            dioxus::history::provide_history_context(std::rc::Rc::new(start));
        });
        rsx! { Router::<Route> {} }
    }

    #[test]
    fn components_with_demos_are_listed_once_in_order() {
        let names = component_names();
        assert!(names.len() >= 40, "{names:?}");
        assert!(names.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn titles_read_as_words() {
        assert_eq!(title("alert_dialog"), "Alert dialog");
        assert_eq!(title(""), "");
    }

    #[test]
    fn the_gallery_routes_by_component() {
        assert_eq!(
            Route::Gallery {
                component: "button".into()
            }
            .to_string(),
            "/gallery/button"
        );
    }

    #[test]
    fn a_component_page_renders_its_demos_in_the_light_theme() {
        let html = render("badge");
        assert!(html.contains("data-theme=\"light\""), "{html}");
        for index in demos_of("badge") {
            assert!(html.contains(&title(DEMOS[index].name)));
        }
    }

    #[test]
    fn every_component_page_renders() {
        for name in component_names() {
            let html = render(name);
            assert!(html.contains(&title(name)), "{name}");
        }
    }

    #[test]
    fn an_unknown_component_asks_for_a_pick() {
        assert!(render("nope").contains("Pick a component"));
    }
}
