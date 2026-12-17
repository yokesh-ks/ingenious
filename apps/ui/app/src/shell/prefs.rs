//! The theme, the sidebar's state and Focus Mode, kept in the stored
//! preferences so they survive a reload on the web and a restart on the
//! desktop.

use dioxus::prelude::*;

use crate::capabilities::use_platform;

/// The preference that holds the theme, shared with the React app.
pub const THEME: &str = "theme";
/// The preference that holds whether the sidebar is open.
pub const SIDEBAR: &str = "sidebar";
/// The preference that holds whether Focus Mode is on (Issue #436).
pub const FOCUS: &str = "focus";

/// The theme a person chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
    /// Follow the system.
    System,
}

impl Theme {
    /// The stored value read back; anything unknown follows the system.
    pub fn parse(stored: Option<&str>) -> Self {
        match stored {
            Some("light") => Theme::Light,
            Some("dark") => Theme::Dark,
            _ => Theme::System,
        }
    }

    /// What is stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
            Theme::System => "system",
        }
    }

    /// The theme drawn, given whether the system prefers dark.
    pub fn resolve(self, system_dark: bool) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
            Theme::System if system_dark => "dark",
            Theme::System => "light",
        }
    }
}

/// Whether the stored sidebar state is open; it starts open.
pub fn sidebar_open(stored: Option<&str>) -> bool {
    stored != Some("closed")
}

/// Whether the stored Focus Mode is on; it starts off.
pub fn focus_on(stored: Option<&str>) -> bool {
    stored == Some("on")
}

/// The theme, sidebar state and Focus Mode the shell reads and changes.
#[derive(Clone, Copy)]
pub struct ShellPrefs {
    pub theme: Signal<Theme>,
    pub system_dark: Signal<bool>,
    pub sidebar: Signal<bool>,
    /// Focus Mode hides the SideRail and side panels, leaving the work.
    pub focus: Signal<bool>,
}

impl ShellPrefs {
    /// The theme drawn now.
    pub fn drawn(&self) -> &'static str {
        (self.theme)().resolve((self.system_dark)())
    }
}

/// Read the stored theme and sidebar state once, at the root, and keep
/// them stored as they change.
pub fn use_shell_prefs_provider() -> ShellPrefs {
    let platform = use_platform();
    let prefs = use_context_provider(|| ShellPrefs {
        theme: Signal::new(Theme::parse(platform.preferences.get(THEME).as_deref())),
        system_dark: Signal::new(false),
        sidebar: Signal::new(sidebar_open(platform.preferences.get(SIDEBAR).as_deref())),
        focus: Signal::new(focus_on(platform.preferences.get(FOCUS).as_deref())),
    });
    let mut system_dark = prefs.system_dark;
    use_effect(move || {
        spawn(async move {
            let mut query = document::eval(
                "dioxus.send(window.matchMedia('(prefers-color-scheme: dark)').matches)",
            );
            if let Ok(dark) = query.recv::<bool>().await {
                system_dark.set(dark);
            }
        });
    });
    prefs
}

/// The shell's preferences, for a view that reads or changes them.
pub fn use_shell_prefs() -> ShellPrefs {
    use_context()
}

/// Change the theme and remember it.
pub fn set_theme(mut prefs: ShellPrefs, theme: Theme) {
    prefs.theme.set(theme);
    let _ = consume_context::<platform::Platform>()
        .preferences
        .set(THEME, theme.as_str());
}

/// Open or close the sidebar and remember it.
pub fn set_sidebar(mut prefs: ShellPrefs, open: bool) {
    prefs.sidebar.set(open);
    let _ = consume_context::<platform::Platform>()
        .preferences
        .set(SIDEBAR, if open { "open" } else { "closed" });
}

/// Turn Focus Mode on or off and remember it.
pub fn set_focus(mut prefs: ShellPrefs, on: bool) {
    prefs.focus.set(on);
    let _ = consume_context::<platform::Platform>()
        .preferences
        .set(FOCUS, if on { "on" } else { "off" });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stored_theme_reads_back_and_follows_the_system_otherwise() {
        assert_eq!(Theme::parse(Some("dark")), Theme::Dark);
        assert_eq!(Theme::parse(Some("odd")), Theme::System);
        assert_eq!(Theme::parse(None).resolve(true), "dark");
        assert_eq!(Theme::Light.resolve(true), "light");
        for theme in [Theme::Light, Theme::Dark, Theme::System] {
            assert_eq!(Theme::parse(Some(theme.as_str())), theme);
        }
    }

    #[test]
    fn the_sidebar_starts_open_until_closed() {
        assert!(sidebar_open(None));
        assert!(sidebar_open(Some("open")));
        assert!(!sidebar_open(Some("closed")));
    }

    #[test]
    fn focus_mode_starts_off_until_turned_on() {
        assert!(!focus_on(None));
        assert!(!focus_on(Some("off")));
        assert!(focus_on(Some("on")));
    }
}
