//! The frame every page sits in (Issue #621): a full-width app header
//! (Issue #729), the SideRail of sections, the sidebar the section owns,
//! and the content header with its breadcrumb and focus-mode switch.
//! Mirrors the React shell it replaces, with the same catalogue keys and
//! the same stored preferences.

pub mod keys;
pub mod palette;
pub mod pomodoro;
pub mod prefs;
pub mod sections;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::Project;

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::t;
use keys::{Command, use_shortcuts};
use palette::{Palette, PaletteCommand};
use prefs::{Theme, set_focus, set_sidebar, set_theme, use_shell_prefs};
use sections::{SETTINGS, Section, section_for_path, settings_page};

/// The sidebar's width, as the React shell had it.
pub const SIDEBAR_WIDTH: &str = "15.625rem";

/// The layout route: rail, sidebar, header and the page.
#[component]
pub fn Shell() -> Element {
    let route = use_route::<Route>();
    let section = section_for_path(&route.to_string());
    let prefs = use_shell_prefs();
    let mut palette = use_signal(|| false);
    let mut workbench = use_context_provider(|| crate::workspace::workbench::WorkbenchBus {
        open: Signal::new(false),
        pending: Signal::new(None),
    });
    use_shortcuts(move |command| match command {
        Command::ToggleSidebar => set_sidebar(prefs, !(prefs.sidebar)()),
        Command::ToggleFocusMode => set_focus(prefs, !(prefs.focus)()),
        Command::OpenPalette => palette.set(!palette()),
    });
    let run = move |command: PaletteCommand| match command {
        PaletteCommand::NewChat => {
            navigator().push(Route::ChatHome {});
        }
        PaletteCommand::ToggleFocusMode => set_focus(prefs, !(prefs.focus)()),
        PaletteCommand::ToggleSidebar => set_sidebar(prefs, !(prefs.sidebar)()),
        PaletteCommand::Open(section) => {
            navigator().push(section.route());
        }
        PaletteCommand::Workbench(command) => workbench.pending.set(Some(command)),
    };
    let open = move |path: String| {
        if let Ok(route) = path.parse::<Route>() {
            navigator().push(route);
        }
    };
    // A clicked notification opens what its event links to.
    let inbox = use_hook(try_consume_context::<crate::inbox::Inbox>);
    use_effect(move || {
        if let Some(mut opened) = inbox.map(|inbox| inbox.opened)
            && let Some(link) = opened()
        {
            opened.set(None);
            if let Ok(route) = link.parse::<Route>() {
                navigator().push(route);
            }
        }
    });
    let focus = (prefs.focus)();
    let sidebar = section.filter(|s| s.has_sidebar() && (prefs.sidebar)() && !focus);
    rsx! {
        div {
            "data-theme": prefs.drawn(),
            "data-focus": if focus { "on" } else { "off" },
            class: "flex h-screen flex-col overflow-hidden bg-background text-foreground",
            AppHeader { onpalette: move |_| palette.set(true) }
            div { class: "flex min-h-0 flex-1",
                if !focus {
                    SideRail { active: section }
                }
                // Stays mounted across routes, with only its content swapped: a
                // route change that both drops the sidebar and swaps the page
                // can otherwise unmount this whole subtree in one diff, which
                // crashes the web interpreter's ReplaceWith op on some browsers
                // (ingenious-ui.js, ReplaceWith reads `.listening` off a node id
                // the diff already dropped, with no guard unlike its Remove op).
                aside {
                    class: "flex shrink-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground",
                    style: if sidebar.is_some() { "width: {SIDEBAR_WIDTH}" } else { "width: 0; border: none; overflow: hidden" },
                    if let Some(section) = sidebar {
                        SectionSidebar { section }
                    }
                }
                div { class: "flex min-w-0 flex-1 flex-col",
                    Header { route: route.clone(), section }
                    main { class: "min-h-0 flex-1 overflow-auto", Outlet::<Route> {} }
                }
            }
            if palette() {
                Palette { onclose: move |_| palette.set(false), onrun: run, onopen: open }
            }
        }
    }
}

/// The full-width bar above the rail, sidebar and content (Issue #729):
/// the brand mark at the left, a search affordance that opens the command
/// palette at the centre, and the utility icons at the right.
#[component]
fn AppHeader(onpalette: EventHandler<()>) -> Element {
    let prefs = use_shell_prefs();
    let dark = prefs.drawn() == "dark";
    let switch = if dark {
        t("themeToggle.themeToggle.switchToLightTheme")
    } else {
        t("themeToggle.themeToggle.switchToDarkTheme")
    };
    rsx! {
        header { class: "flex h-12 shrink-0 items-center gap-3 border-b border-border bg-background px-3",
            div { class: "flex shrink-0 items-center gap-2",
                img {
                    src: asset!("/public/favicon.svg"),
                    alt: t("layout.appRail.ingeniousClan"),
                    class: "size-6",
                }
                span { class: "font-display text-base font-bold", {t("layout.appHeader.wordmark")} }
            }
            div { class: "flex min-w-0 flex-1 justify-center",
                button {
                    r#type: "button",
                    title: t("ui.command.commandPalette"),
                    "aria-label": t("ui.command.commandPalette"),
                    "aria-keyshortcuts": "Control+K Meta+K",
                    class: "flex w-full max-w-md items-center gap-2 rounded-md border border-border px-3 py-1.5 text-sm text-muted-foreground hover:bg-accent",
                    onclick: move |_| onpalette.call(()),
                    Icon { icon: IconType::Search, class: "size-4 shrink-0" }
                    span { class: "truncate", {t("palette.placeholder")} }
                }
            }
            div { class: "flex shrink-0 items-center gap-2",
                crate::settings::remote_control::RemoteIndicator {}
                crate::inbox::bell::InboxBell {}
                button {
                    r#type: "button",
                    title: switch.clone(),
                    "aria-label": switch,
                    class: "rounded-md p-1 hover:bg-accent",
                    onclick: move |_| set_theme(prefs, if dark { Theme::Light } else { Theme::Dark }),
                    Icon { icon: if dark { IconType::Sun } else { IconType::Moon }, class: "size-4" }
                }
            }
        }
    }
}

/// The column of sections down the left edge.
#[component]
fn SideRail(active: Option<Section>) -> Element {
    rsx! {
        nav {
            "aria-label": t("layout.appRail.sections"),
            class: "flex w-14 shrink-0 flex-col items-center gap-1 bg-iron py-3 text-on-iron",
            for section in Section::ALL {
                Link {
                    key: "{section.label()}",
                    to: section.route(),
                    title: t(section.label()),
                    "aria-label": t(section.label()),
                    "aria-current": if active == Some(section) { "page" } else { "false" },
                    class: if active == Some(section) {
                        "flex size-10 items-center justify-center rounded-md bg-iron-raised"
                    } else {
                        "flex size-10 items-center justify-center rounded-md text-on-iron-muted hover:bg-iron-raised hover:text-on-iron"
                    },
                    Icon { icon: section.icon(), class: "size-5" }
                }
            }
        }
    }
}

/// The sidebar a section shows: projects, chats or settings pages.
#[component]
fn SectionSidebar(section: Section) -> Element {
    let prefs = use_shell_prefs();
    let title = match section {
        Section::Settings => t("common.settings"),
        other => t(other.label()),
    };
    let collapse = match section {
        Section::Settings => t("settings.settingsSidebar.collapseSidebar"),
        _ => t("layout.appSidebar.collapseSidebar"),
    };
    rsx! {
        div { class: "flex items-center justify-between px-4 pt-4 pb-2",
            h2 { class: "font-display text-[26px] font-bold", {title} }
            button {
                r#type: "button",
                title: collapse.clone(),
                "aria-label": collapse,
                class: "rounded-md p-1 hover:bg-sidebar-accent",
                onclick: move |_| set_sidebar(prefs, false),
                Icon { icon: IconType::PanelLeftClose, class: "size-4" }
            }
        }
        div { class: "min-h-0 flex-1 overflow-auto px-2 pb-3 text-sm",
            match section {
                Section::Work => rsx! { crate::work::sidebar::WorkSidebar {} },
                Section::Chat => rsx! { crate::session::nav::ChatsNav {} },
                _ => rsx! { SettingsNav {} },
            }
        }
    }
}

pub(crate) const NAV_ITEM: &str = "block truncate rounded-md px-2 py-1.5 hover:bg-sidebar-accent";
pub(crate) const NAV_ITEM_ACTIVE: &str =
    "block truncate rounded-md px-2 py-1.5 bg-sidebar-accent font-medium";

/// The settings pages.
#[component]
fn SettingsNav() -> Element {
    let route = use_route::<Route>();
    let current = match &route {
        Route::Settings { section } => section.clone(),
        _ => String::new(),
    };
    rsx! {
        ul {
            for page in SETTINGS {
                li { key: "{page.slug}",
                    Link {
                        to: Route::Settings { section: page.slug.to_owned() },
                        class: if current == page.slug { NAV_ITEM_ACTIVE } else { NAV_ITEM },
                        {t(page.label)}
                    }
                }
            }
        }
    }
}

/// One step of the breadcrumb: its text and where it leads, if anywhere.
#[derive(Clone, Debug, PartialEq)]
pub struct Crumb {
    pub text: String,
    pub to: Option<Route>,
}

/// The breadcrumb for `route`. `project` is the open project's name, once
/// the host has said it.
pub fn crumbs(route: &Route, section: Option<Section>, project: Option<String>) -> Vec<Crumb> {
    match route {
        Route::Project { id } | Route::ProjectSession { id, .. } => vec![
            Crumb {
                text: t("common.projects"),
                to: Some(Route::Work {}),
            },
            Crumb {
                text: project.unwrap_or_default(),
                to: matches!(route, Route::ProjectSession { .. })
                    .then(|| Route::Project { id: id.clone() }),
            },
        ],
        Route::WorkView { .. } => vec![
            Crumb {
                text: t(Section::Work.label()),
                to: Some(Route::Work {}),
            },
            Crumb {
                text: t(crate::work::sidebar::WORKSPACE[1].label),
                to: Some(Route::WorkSpace {
                    page: crate::work::sidebar::WORKSPACE[1].slug.to_owned(),
                }),
            },
        ],
        Route::WorkSpace { page } => {
            let mut out = vec![Crumb {
                text: t(Section::Work.label()),
                to: Some(Route::Work {}),
            }];
            if let Some(entry) = crate::work::sidebar::workspace_page(page) {
                out.push(Crumb {
                    text: t(entry.label),
                    to: None,
                });
            }
            out
        }
        Route::Settings { section: slug } => {
            let mut out = vec![Crumb {
                text: t("common.settings"),
                to: None,
            }];
            if let Some(page) = settings_page(slug) {
                out.push(Crumb {
                    text: t(page.label),
                    to: None,
                });
            }
            out
        }
        _ => section
            .map(|section| Crumb {
                text: t(section.label()),
                to: None,
            })
            .into_iter()
            .collect(),
    }
}

/// The bar across the top: the sidebar's opener, the breadcrumb and the
/// theme switch.
#[component]
fn Header(route: Route, section: Option<Section>) -> Element {
    let prefs = use_shell_prefs();
    let host = use_host();
    let project_id = match &route {
        Route::Project { id } | Route::ProjectSession { id, .. } => Some(id.clone()),
        _ => None,
    };
    let project = use_resource(use_reactive!(|project_id| {
        let host = host.clone();
        async move {
            let id = project_id?;
            let path = format!("/api/repositories/{}", encode(&id));
            host.get::<Project>(&path).await.ok().map(|p| p.name)
        }
    }));
    let trail = crumbs(&route, section, project.read().clone().flatten());
    let last = trail.len().saturating_sub(1);
    let focus = (prefs.focus)();
    let can_open = section.is_some_and(Section::has_sidebar) && !(prefs.sidebar)() && !focus;
    let focus_label = if focus {
        t("layout.focusMode.leave")
    } else {
        t("layout.focusMode.enter")
    };
    rsx! {
        header { class: "flex h-12 shrink-0 items-center gap-2 border-b border-border px-3",
            if can_open {
                button {
                    r#type: "button",
                    title: t("app.openSidebar"),
                    "aria-label": t("app.openSidebar"),
                    class: "rounded-md p-1 hover:bg-accent",
                    onclick: move |_| set_sidebar(prefs, true),
                    Icon { icon: IconType::PanelLeft, class: "size-4" }
                }
            }
            nav { "aria-label": t("ui.breadcrumb.breadcrumb"), class: "min-w-0 flex-1",
                ol { class: "flex items-center gap-1.5 text-sm text-muted-foreground",
                    for (index, crumb) in trail.into_iter().enumerate() {
                        if index > 0 {
                            li { role: "presentation", "aria-hidden": "true", "/" }
                        }
                        li { class: "truncate",
                            if let Some(to) = crumb.to {
                                Link { to, class: "hover:text-foreground", {crumb.text} }
                            } else if index == last {
                                span { "aria-current": "page", class: "font-medium text-foreground", {crumb.text} }
                            } else {
                                span { {crumb.text} }
                            }
                        }
                    }
                }
            }
            if focus {
                pomodoro::PomodoroTimer {}
            }
            button {
                r#type: "button",
                title: focus_label.clone(),
                "aria-label": focus_label,
                "aria-pressed": if focus { "true" } else { "false" },
                class: if focus { "rounded-md bg-accent p-1" } else { "rounded-md p-1 hover:bg-accent" },
                onclick: move |_| set_focus(prefs, !focus),
                Icon {
                    icon: if focus { IconType::Minimize2 } else { IconType::Maximize2 },
                    class: "size-4",
                }
            }
        }
    }
}

/// `text` made safe as one path segment.
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use platform::fake::FakePlatform;

    use super::*;

    #[component]
    fn At(
        path: String,
        theme: Option<String>,
        sidebar: Option<String>,
        language: Option<String>,
        #[props(default)] focus: Option<String>,
    ) -> Element {
        use_hook(|| {
            let fake = FakePlatform::new();
            for (key, value) in [
                (prefs::THEME, &theme),
                (prefs::SIDEBAR, &sidebar),
                (prefs::FOCUS, &focus),
                (crate::i18n::LANGUAGE, &language),
            ] {
                if let Some(value) = value {
                    fake.preferences
                        .borrow_mut()
                        .insert(key.into(), value.clone());
                }
            }
            if language.as_deref() == Some(i18n::PSEUDO.id) {
                fake.preferences
                    .borrow_mut()
                    .insert(crate::i18n::QA.into(), "on".into());
            }
            provide_context(fake.platform());
            provide_context(crate::host::offline_host());
            let start = dioxus::history::MemoryHistory::with_initial_path(path.clone());
            dioxus::history::provide_history_context(std::rc::Rc::new(start));
        });
        crate::i18n::use_language_provider();
        prefs::use_shell_prefs_provider();
        rsx! { Router::<Route> {} }
    }

    fn render(path: &str, theme: Option<&str>, sidebar: Option<&str>) -> String {
        let mut dom = VirtualDom::new_with_props(
            At,
            AtProps {
                path: path.into(),
                theme: theme.map(Into::into),
                sidebar: sidebar.map(Into::into),
                language: None,
                focus: None,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The words a reader sees: text between tags and the read
    /// attributes, with entities left as written.
    fn visible_text(html: &str) -> Vec<String> {
        let mut found = Vec::new();
        for part in html.split('<').skip(1) {
            let (tag, text) = part.split_once('>').unwrap_or((part, ""));
            if !text.trim().is_empty() {
                found.push(text.trim().to_owned());
            }
            for attribute in ["aria-label=\"", "title=\"", "placeholder=\"", "alt=\""] {
                let mut rest = tag;
                while let Some(at) = rest.find(attribute) {
                    let value = &rest[at + attribute.len()..];
                    let end = value.find('"').unwrap_or(value.len());
                    found.push(value[..end].to_owned());
                    rest = &value[end..];
                }
            }
        }
        found
    }

    #[test]
    fn the_chat_sidebar_offers_a_new_chat_and_a_new_project() {
        let html = render("/chat", None, None);
        assert!(html.contains("data-action=\"new-chat\""));
        assert!(html.contains("data-action=\"new-project\""));
        assert!(html.contains(&t("session.chatsNav.newFolder")));
    }

    #[test]
    fn key_screens_show_no_untranslated_text_in_the_pseudo_locale() {
        for path in [
            "/",
            "/chat",
            "/scheduled",
            "/usage",
            "/settings/general",
            "/nowhere",
        ] {
            let mut dom = VirtualDom::new_with_props(
                At,
                AtProps {
                    path: path.into(),
                    theme: None,
                    sidebar: None,
                    language: Some(i18n::PSEUDO.id.into()),
                    focus: None,
                },
            );
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            let english: Vec<_> = visible_text(&html)
                .into_iter()
                .filter(|text| text.chars().any(|c| c.is_ascii_alphabetic()))
                .filter(|text| !(text.starts_with('⟦') && text.ends_with('⟧')))
                .collect();
            assert!(english.is_empty(), "{path}: untranslated {english:?}");
            assert!(html.contains('⟦'), "{path}: {html}");
        }
    }

    #[test]
    fn focus_mode_hides_the_rail_and_sidebar_but_keeps_the_page() {
        let mut dom = VirtualDom::new_with_props(
            At,
            AtProps {
                path: "/settings/general".into(),
                theme: None,
                sidebar: None,
                language: None,
                focus: Some("on".into()),
            },
        );
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("data-focus=\"on\""), "{html}");
        assert!(!html.contains("aria-label=\"Sections\""), "{html}");
        assert!(html.contains("Turn off Focus Mode"), "{html}");
        assert!(html.contains("aria-pressed=\"true\""), "{html}");

        let normal = render("/settings/general", None, None);
        assert!(normal.contains("data-focus=\"off\""));
        assert!(normal.contains("Turn on Focus Mode"));

        // Focus Mode hides the rail and sidebar, but the app header stays.
        assert!(html.contains(&t("palette.placeholder")), "{html}");
    }

    #[test]
    fn the_app_header_spans_the_top_with_brand_search_and_utilities() {
        let html = render("/chat", None, None);
        assert!(html.contains(&format!("alt=\"{}\"", t("layout.appRail.ingeniousClan"))));
        assert!(html.contains(&t("layout.appHeader.wordmark")), "{html}");
        assert!(html.contains(&t("palette.placeholder")), "{html}");
        assert!(
            html.contains(&format!(
                "aria-label=\"{}\"",
                t("ui.command.commandPalette")
            )),
            "{html}"
        );
        assert!(
            html.contains(&format!(
                "aria-label=\"{}\"",
                t("themeToggle.themeToggle.switchToDarkTheme")
            )),
            "{html}"
        );
    }

    #[test]
    fn every_page_sits_in_the_rail_with_its_breadcrumb() {
        for (path, crumb) in [
            ("/", "Work"),
            ("/chat", "Chat"),
            ("/scheduled", "Scheduled"),
            ("/usage", "Usage"),
            ("/settings/github", "GitHub"),
            ("/repositories/p1", "Repositories"),
        ] {
            let html = render(path, None, None);
            for section in Section::ALL {
                assert!(
                    html.contains(&format!("aria-label=\"{}\"", t(section.label()))),
                    "{path}"
                );
            }
            assert!(html.contains(crumb), "{path}: {html}");
        }
    }

    #[test]
    fn an_unbuilt_settings_section_says_what_it_will_hold() {
        for page in SETTINGS {
            let Some(coming) = page.coming else { continue };
            let html = render(&format!("/settings/{}", page.slug), None, None);
            assert!(html.contains(&t(coming)), "{}: {html}", page.slug);
            assert!(html.contains(&t("settings.coming.notYet")), "{}", page.slug);
        }
        // A built page keeps its own content.
        let html = render("/settings/appearance", None, None);
        assert!(!html.contains(&t("settings.coming.notYet")), "{html}");
    }

    #[test]
    fn the_settings_sidebar_lists_every_page() {
        let html = render("/settings/appearance", None, None);
        for page in SETTINGS {
            let label = t(page.label).replace('&', "&#38;");
            assert!(html.contains(&label), "{}", page.label);
        }
    }

    #[test]
    fn the_stored_theme_and_sidebar_state_are_drawn() {
        let html = render("/chat", Some("dark"), Some("closed"));
        assert!(html.contains("data-theme=\"dark\""), "{html}");
        assert!(!html.contains(&t("session.chatsNav.newChat")), "{html}");
        assert!(html.contains(&t("app.openSidebar")), "{html}");
        let html = render("/chat", Some("light"), None);
        assert!(html.contains("data-theme=\"light\""), "{html}");
        assert!(html.contains(&t("session.chatsNav.newChat")), "{html}");
    }

    #[test]
    fn the_stored_language_is_spoken() {
        let mut dom = VirtualDom::new_with_props(
            At,
            AtProps {
                path: "/settings/appearance".into(),
                theme: None,
                sidebar: None,
                language: Some("es".into()),
                focus: None,
            },
        );
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let spanish = i18n::lookup("es", "settings.section.appearance");
        assert_ne!(spanish, "Appearance");
        assert!(html.contains(spanish), "{html}");
    }

    #[test]
    fn an_unknown_address_says_so_inside_the_shell() {
        let html = render("/nowhere", None, None);
        assert!(html.contains(&t("app.pageNotFound")), "{html}");
        assert!(html.contains(&t("layout.appRail.sections")), "{html}");
    }

    #[test]
    fn a_project_page_reads_projects_then_its_name() {
        let route = Route::ProjectSession {
            id: "p1".into(),
            session_id: "s1".into(),
        };
        let trail = crumbs(&route, Some(Section::Work), Some("Atlas".into()));
        assert_eq!(trail[0].text, "Repositories");
        assert_eq!(trail[1].text, "Atlas");
        assert_eq!(trail[1].to, Some(Route::Project { id: "p1".into() }));
    }

    #[test]
    fn a_settings_page_reads_settings_then_the_page() {
        let route = Route::Settings {
            section: "mcp".into(),
        };
        let texts: Vec<_> = crumbs(&route, Some(Section::Settings), None)
            .into_iter()
            .map(|c| c.text)
            .collect();
        assert_eq!(texts, ["Settings", "MCP servers"]);
    }

    #[test]
    fn other_pages_read_their_section() {
        let texts: Vec<_> = crumbs(&Route::Usage {}, Some(Section::Usage), None)
            .into_iter()
            .map(|c| c.text)
            .collect();
        assert_eq!(texts, ["Usage"]);
    }

    #[test]
    fn path_segments_are_escaped() {
        assert_eq!(encode("a b/c"), "a%20b%2Fc");
    }
}
