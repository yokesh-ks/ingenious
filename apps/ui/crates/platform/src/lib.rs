//! What the Ingenious UI asks of the machine it runs on (PRD §5.1): a
//! folder picker, notifications, a tray or menu bar entry, window
//! controls, deep links, the clipboard, opening a terminal and starting
//! at login, and small preferences that survive a restart.
//!
//! Each capability is a trait. The desktop app answers with the native
//! window, tray, dialogs and files ([`desktop`]); the web app with the
//! browser's APIs ([`web`]). Where a target has no honest answer it says
//! so with [`PlatformError::Unavailable`] and a reason a view can show,
//! rather than pretending. Views take a [`Platform`] from context and
//! never name a target; tests hand them [`fake::FakePlatform`].

use std::rc::Rc;

use futures::future::LocalBoxFuture;

#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
pub mod desktop;
pub mod fake;
pub mod tray_gauge;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
pub mod web;
pub mod window_state;

/// Why a capability did not do what was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlatformError {
    /// This target cannot do it at all. The text says why, in words a view
    /// can show next to a disabled control.
    Unavailable(&'static str),
    /// The person said no: closed the dialog or denied the permission.
    Declined,
    /// It was possible but failed.
    Failed(String),
}

impl std::fmt::Display for PlatformError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(why) => f.write_str(why),
            Self::Declined => f.write_str("declined"),
            Self::Failed(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for PlatformError {}

/// What every capability answers.
pub type Answer<T> = LocalBoxFuture<'static, Result<T, PlatformError>>;

/// Shared by every capability: whether it can work here at all, so a view
/// can disable a control before anyone presses it.
pub trait Capability {
    /// `Some(reason)` when this target cannot offer the capability.
    fn unavailable(&self) -> Option<&'static str> {
        None
    }
}

/// Choose a folder on this machine, for a project.
pub trait FolderPicker: Capability {
    /// The chosen folder's path, or [`PlatformError::Declined`].
    fn pick_folder(&self, title: &str) -> Answer<String>;
}

/// Tell the person something while the app is in the background.
pub trait Notifier: Capability {
    fn notify(&self, title: &str, body: &str) -> Answer<()>;

    /// Show a notification about something the person can open, with
    /// `open` as the label of its open action, and answer `true` once they
    /// click it or `false` when it closes unopened. A target that cannot
    /// tell shows it and answers `false`.
    fn notify_to_open(&self, title: &str, body: &str, open: &str) -> Answer<bool> {
        let _ = open;
        let shown = self.notify(title, body);
        Box::pin(async move { shown.await.map(|()| false) })
    }
}

/// The app's entry in the tray or menu bar (on the web, the tab title).
pub trait Tray: Capability {
    /// Show how many things wait on the person; 0 clears it.
    fn set_waiting(&self, count: u32) -> Answer<()>;

    /// Show the usage gauge and its menu. Choosing a row hands the row's
    /// id to the handler the app registers for tray choices; the last row,
    /// which opens the Usage page, hands back an empty id.
    fn show_usage(&self, usage: &TrayUsage) -> Answer<()> {
        let _ = usage;
        Box::pin(async { Err(PlatformError::Unavailable(NO_USAGE_TRAY)) })
    }
}

/// Why a target shows no usage gauge.
pub const NO_USAGE_TRAY: &str = "Only the desktop app shows usage in the tray.";

/// What the tray or menu bar shows of AI usage (PRD 2.0 §14, issue #577).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayUsage {
    /// The worst meter across every account, in whole percent used, when
    /// any account reports one. The icon is drawn from it.
    pub worst: Option<u8>,
    /// The icon's tooltip.
    pub summary: String,
    /// One menu row per account: the id handed back when it is chosen,
    /// and the row's text, such as its worst meter and when that resets.
    pub accounts: Vec<(String, String)>,
    /// The text of the last row, which opens the Usage page.
    pub open: String,
}

/// The app's own window.
pub trait WindowControls: Capability {
    fn set_title(&self, title: &str) -> Answer<()>;
    fn minimize(&self) -> Answer<()>;
    fn toggle_maximize(&self) -> Answer<()>;
    fn close(&self) -> Answer<()>;
    /// Bring the app to the front, restoring the window if it was
    /// minimized or hidden.
    fn focus(&self) -> Answer<()>;
    /// Whether the person has the app in front of them now: its window or
    /// tab has the focus.
    fn is_focused(&self) -> bool;
}

/// `ingenious://` links that opened the app.
pub trait DeepLinks: Capability {
    /// The link the app was opened with, if any.
    fn opened_with(&self) -> Option<String>;
}

/// The system clipboard.
pub trait Clipboard: Capability {
    fn write_text(&self, text: &str) -> Answer<()>;
    fn read_text(&self) -> Answer<String>;
}

/// Open the system terminal in a folder.
pub trait TerminalLauncher: Capability {
    fn open_terminal(&self, folder: &str) -> Answer<()>;
}

/// Start the app when the person logs in.
pub trait Autostart: Capability {
    fn is_enabled(&self) -> Answer<bool>;
    fn set_enabled(&self, enabled: bool) -> Answer<()>;
}

/// Small named settings that survive a reload or restart: the theme, the
/// language, whether the sidebar is open. Reading is synchronous so the
/// first frame already has them; a target keeps them in memory and writes
/// them out without blocking the view.
pub trait Preferences: Capability {
    /// The stored value, or `None` when nothing is stored or the target
    /// keeps nothing.
    fn get(&self, key: &str) -> Option<String>;
    /// Store `value` under `key`.
    fn set(&self, key: &str, value: &str) -> Result<(), PlatformError>;
    /// The language the browser or the operating system asks for, as a
    /// BCP 47 tag such as `ta-IN`, or `None` when it says nothing.
    fn system_language(&self) -> Option<String> {
        None
    }
}

/// Turn a POSIX locale such as `ta_IN.UTF-8` or `de_DE@euro` into a
/// BCP 47 tag (`ta-IN`, `de-DE`); `None` for `C`, `POSIX` or an empty one.
pub fn posix_to_bcp47(locale: &str) -> Option<String> {
    let tag = locale.split(['.', '@']).next()?.replace('_', "-");
    if tag.is_empty() || tag == "C" || tag == "POSIX" {
        return None;
    }
    Some(tag)
}

/// Whether this machine writes shortcuts with Apple's keys (⌘, ⌥, ⇧),
/// so the Shortcuts page shows them the way the keyboard reads.
pub fn apple_keyboard() -> bool {
    #[cfg(all(feature = "web", target_arch = "wasm32"))]
    {
        web::apple_keyboard()
    }
    #[cfg(not(all(feature = "web", target_arch = "wasm32")))]
    {
        cfg!(any(target_os = "macos", target_os = "ios"))
    }
}

/// Every capability, as the views see them. Cheap to clone.
#[derive(Clone)]
pub struct Platform {
    pub folders: Rc<dyn FolderPicker>,
    pub notifications: Rc<dyn Notifier>,
    pub tray: Rc<dyn Tray>,
    pub window: Rc<dyn WindowControls>,
    pub deep_links: Rc<dyn DeepLinks>,
    pub clipboard: Rc<dyn Clipboard>,
    pub terminal: Rc<dyn TerminalLauncher>,
    pub autostart: Rc<dyn Autostart>,
    pub preferences: Rc<dyn Preferences>,
}

/// Read what this target needs on hand before the first view renders, so
/// no view does I/O while it draws. Call once, before launch.
pub fn prepare() {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    desktop::prepare();
}

impl Platform {
    /// The answers for the target this build runs on: desktop or web, or
    /// [`Platform::unavailable`] for a build with neither (the server's
    /// render).
    pub fn current() -> Self {
        #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
        {
            desktop::platform()
        }
        #[cfg(all(feature = "web", target_arch = "wasm32"))]
        {
            web::platform()
        }
        #[cfg(not(any(
            all(feature = "desktop", not(target_arch = "wasm32")),
            all(feature = "web", target_arch = "wasm32")
        )))]
        {
            Self::unavailable(NO_TARGET)
        }
    }

    /// Every capability answering [`PlatformError::Unavailable`] with `why`.
    pub fn unavailable(why: &'static str) -> Self {
        let none = Rc::new(Unavailable(why));
        Self {
            folders: none.clone(),
            notifications: none.clone(),
            tray: none.clone(),
            window: none.clone(),
            deep_links: none.clone(),
            clipboard: none.clone(),
            terminal: none.clone(),
            autostart: none.clone(),
            preferences: none,
        }
    }
}

/// Why a build with neither target has no capabilities.
pub const NO_TARGET: &str = "this build runs on neither the desktop nor the web";

/// A capability this target cannot offer, with the reason.
#[derive(Clone, Copy, Debug)]
pub struct Unavailable(pub &'static str);

impl Unavailable {
    fn answer<T: 'static>(&self) -> Answer<T> {
        let why = self.0;
        Box::pin(async move { Err(PlatformError::Unavailable(why)) })
    }
}

impl Capability for Unavailable {
    fn unavailable(&self) -> Option<&'static str> {
        Some(self.0)
    }
}

impl FolderPicker for Unavailable {
    fn pick_folder(&self, _: &str) -> Answer<String> {
        self.answer()
    }
}

impl Notifier for Unavailable {
    fn notify(&self, _: &str, _: &str) -> Answer<()> {
        self.answer()
    }
}

impl Tray for Unavailable {
    fn set_waiting(&self, _: u32) -> Answer<()> {
        self.answer()
    }
}

impl WindowControls for Unavailable {
    fn set_title(&self, _: &str) -> Answer<()> {
        self.answer()
    }
    fn minimize(&self) -> Answer<()> {
        self.answer()
    }
    fn toggle_maximize(&self) -> Answer<()> {
        self.answer()
    }
    fn close(&self) -> Answer<()> {
        self.answer()
    }
    fn focus(&self) -> Answer<()> {
        self.answer()
    }
    fn is_focused(&self) -> bool {
        false
    }
}

impl DeepLinks for Unavailable {
    fn opened_with(&self) -> Option<String> {
        None
    }
}

impl Clipboard for Unavailable {
    fn write_text(&self, _: &str) -> Answer<()> {
        self.answer()
    }
    fn read_text(&self) -> Answer<String> {
        self.answer()
    }
}

impl TerminalLauncher for Unavailable {
    fn open_terminal(&self, _: &str) -> Answer<()> {
        self.answer()
    }
}

impl Autostart for Unavailable {
    fn is_enabled(&self) -> Answer<bool> {
        self.answer()
    }
    fn set_enabled(&self, _: bool) -> Answer<()> {
        self.answer()
    }
}

impl Preferences for Unavailable {
    fn get(&self, _: &str) -> Option<String> {
        None
    }
    fn set(&self, _: &str, _: &str) -> Result<(), PlatformError> {
        Err(PlatformError::Unavailable(self.0))
    }
}

/// `title` with a waiting count in front, replacing any count already
/// there: `(3) Ingenious`. The web app's tray is its tab title.
pub fn badged_title(title: &str, count: u32) -> String {
    let bare = match title
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(") "))
    {
        Some((digits, rest))
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) =>
        {
            rest
        }
        _ => title,
    };
    if count == 0 {
        bare.to_owned()
    } else {
        format!("({count}) {bare}")
    }
}

/// Answer at once with `value`.
pub(crate) fn ready<T: 'static>(value: Result<T, PlatformError>) -> Answer<T> {
    Box::pin(futures::future::ready(value))
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::*;

    #[test]
    fn the_tab_title_carries_one_count() {
        assert_eq!(badged_title("Ingenious", 3), "(3) Ingenious");
        assert_eq!(badged_title("(3) Ingenious", 5), "(5) Ingenious");
        assert_eq!(badged_title("(3) Ingenious", 0), "Ingenious");
        assert_eq!(badged_title("(draft) notes", 1), "(1) (draft) notes");
    }

    #[test]
    fn a_build_with_no_target_says_why_for_every_capability() {
        let platform = Platform::unavailable(NO_TARGET);
        assert_eq!(platform.clipboard.unavailable(), Some(NO_TARGET));
        assert_eq!(
            block_on(platform.clipboard.write_text("x")),
            Err(PlatformError::Unavailable(NO_TARGET))
        );
        assert_eq!(platform.deep_links.opened_with(), None);
        assert_eq!(
            block_on(platform.autostart.set_enabled(true)),
            Err(PlatformError::Unavailable(NO_TARGET))
        );
    }
}
