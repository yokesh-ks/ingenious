//! The web app's answers: the browser's clipboard, notifications and tab
//! title. A browser tab cannot pick folders on the host, open a terminal,
//! control its own window frame or start at login, so those say why.

use std::rc::Rc;

use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Notification, NotificationOptions, NotificationPermission};

use crate::{
    Answer, Capability, Clipboard, Notifier, Platform, PlatformError, Preferences, Tray,
    Unavailable, WindowControls, badged_title, ready,
};

/// Why the web app picks no folders itself.
pub const NO_FOLDERS: &str =
    "The web app opens folders on the paired host; choose one from the host's folder list";
/// Why the web app opens no terminal.
pub const NO_TERMINAL: &str =
    "A browser tab cannot open a terminal; use the built-in terminal, which runs on the host";
/// Why the web app does not start at login.
pub const NO_AUTOSTART: &str = "A browser tab cannot start when you log in; the desktop app can";
/// Why the web app has no window controls.
pub const NO_WINDOW: &str = "A browser tab uses the browser's own window controls";
/// Why the web app takes no deep links.
pub const NO_LINKS: &str = "On the web, links open as ordinary page addresses";

/// The web answers for every capability.
pub fn platform() -> Platform {
    Platform {
        folders: Rc::new(Unavailable(NO_FOLDERS)),
        notifications: Rc::new(BrowserNotifications),
        tray: Rc::new(TabTitle),
        window: Rc::new(Tab),
        deep_links: Rc::new(Unavailable(NO_LINKS)),
        clipboard: Rc::new(BrowserClipboard),
        terminal: Rc::new(Unavailable(NO_TERMINAL)),
        autostart: Rc::new(Unavailable(NO_AUTOSTART)),
        preferences: Rc::new(LocalStorage),
    }
}

fn failed(e: JsValue) -> PlatformError {
    PlatformError::Failed(e.as_string().unwrap_or_else(|| format!("{e:?}")))
}

fn document() -> Result<web_sys::Document, PlatformError> {
    web_sys::window()
        .and_then(|w| w.document())
        .ok_or_else(|| PlatformError::Failed("no document".into()))
}

/// The browser has no tray; the tab title carries the count instead.
struct TabTitle;
impl Capability for TabTitle {}
impl Tray for TabTitle {
    fn set_waiting(&self, count: u32) -> Answer<()> {
        ready(document().map(|d| d.set_title(&badged_title(&d.title(), count))))
    }
}

struct Tab;
impl Capability for Tab {
    fn unavailable(&self) -> Option<&'static str> {
        Some(NO_WINDOW)
    }
}
impl WindowControls for Tab {
    /// The one window control a tab has: its title.
    fn set_title(&self, title: &str) -> Answer<()> {
        let title = title.to_owned();
        ready(document().map(|d| d.set_title(&title)))
    }
    fn minimize(&self) -> Answer<()> {
        ready(Err(PlatformError::Unavailable(NO_WINDOW)))
    }
    fn toggle_maximize(&self) -> Answer<()> {
        ready(Err(PlatformError::Unavailable(NO_WINDOW)))
    }
    fn close(&self) -> Answer<()> {
        ready(Err(PlatformError::Unavailable(NO_WINDOW)))
    }
}

const NO_NOTIFICATIONS: &str = "This browser does not show notifications";

fn notifications_supported() -> bool {
    web_sys::window().is_some_and(|w| {
        js_sys::Reflect::has(&w, &JsValue::from_str("Notification")).unwrap_or(false)
    })
}

struct BrowserNotifications;
impl Capability for BrowserNotifications {
    fn unavailable(&self) -> Option<&'static str> {
        (!notifications_supported()).then_some(NO_NOTIFICATIONS)
    }
}
impl Notifier for BrowserNotifications {
    fn notify(&self, title: &str, body: &str) -> Answer<()> {
        if !notifications_supported() {
            return ready(Err(PlatformError::Unavailable(NO_NOTIFICATIONS)));
        }
        let (title, body) = (title.to_owned(), body.to_owned());
        Box::pin(async move {
            let mut permission = Notification::permission();
            if permission == NotificationPermission::Default {
                let asked = Notification::request_permission().map_err(failed)?;
                let answer = JsFuture::from(asked).await.map_err(failed)?;
                permission = NotificationPermission::from_js_value(&answer)
                    .unwrap_or(NotificationPermission::Denied);
            }
            if permission != NotificationPermission::Granted {
                return Err(PlatformError::Declined);
            }
            let options = NotificationOptions::new();
            options.set_body(&body);
            Notification::new_with_options(&title, &options)
                .map(|_| ())
                .map_err(failed)
        })
    }
}

struct BrowserClipboard;
impl Capability for BrowserClipboard {}

fn clipboard() -> Result<web_sys::Clipboard, PlatformError> {
    web_sys::window()
        .map(|w| w.navigator().clipboard())
        .ok_or_else(|| PlatformError::Failed("no window".into()))
}

impl Clipboard for BrowserClipboard {
    fn write_text(&self, text: &str) -> Answer<()> {
        let promise = clipboard().map(|c| c.write_text(text));
        Box::pin(async move { JsFuture::from(promise?).await.map(|_| ()).map_err(failed) })
    }
    fn read_text(&self) -> Answer<String> {
        let promise = clipboard().map(|c| c.read_text());
        Box::pin(async move {
            let text = JsFuture::from(promise?).await.map_err(failed)?;
            Ok(text.as_string().unwrap_or_default())
        })
    }
}

/// What every stored key starts with, shared with the React app it
/// replaces so a person keeps their theme and language.
pub const PREFIX: &str = "ingenious-";

/// Preferences in the browser's `localStorage`.
struct LocalStorage;

impl LocalStorage {
    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }
}

impl Capability for LocalStorage {}
impl Preferences for LocalStorage {
    fn get(&self, key: &str) -> Option<String> {
        Self::storage()?
            .get_item(&format!("{PREFIX}{key}"))
            .ok()
            .flatten()
    }
    fn set(&self, key: &str, value: &str) -> Result<(), PlatformError> {
        let storage = Self::storage().ok_or(PlatformError::Unavailable(NO_STORAGE))?;
        storage
            .set_item(&format!("{PREFIX}{key}"), value)
            .map_err(failed)
    }
    fn system_language(&self) -> Option<String> {
        web_sys::window()?.navigator().language()
    }
}

const NO_STORAGE: &str = "This browser does not keep settings between visits";

/// Whether the browser runs on an Apple machine, from its user agent.
pub fn apple_keyboard() -> bool {
    web_sys::window()
        .and_then(|w| w.navigator().user_agent().ok())
        .is_some_and(|agent| {
            agent.contains("Mac") || agent.contains("iPhone") || agent.contains("iPad")
        })
}
