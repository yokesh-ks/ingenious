//! A pretend machine for tests: it records every call, answers from what
//! the test set, and can make any capability unavailable.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

use crate::{
    Answer, Autostart, Capability, Clipboard, DeepLinks, FolderPicker, Notifier, Platform,
    PlatformError, Preferences, TerminalLauncher, Tray, WindowControls, ready,
};

/// One capability, to make unavailable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cap {
    Folders,
    Notifications,
    Tray,
    Window,
    DeepLinks,
    Clipboard,
    Terminal,
    Autostart,
    Preferences,
}

/// A call a view made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    PickFolder(String),
    Notify(String, String),
    SetWaiting(u32),
    SetTitle(String),
    Minimize,
    ToggleMaximize,
    Close,
    WriteText(String),
    ReadText,
    OpenTerminal(String),
    IsAutostart,
    SetAutostart(bool),
    SetPreference(String, String),
}

/// What the pretend machine holds. Tests set it and read it back.
#[derive(Default)]
pub struct FakePlatform {
    /// Every call, in order.
    pub calls: RefCell<Vec<Call>>,
    /// Capabilities that answer unavailable, with the reason.
    pub unavailable: RefCell<BTreeMap<Cap, &'static str>>,
    /// The folder the picker returns; `None` is the person closing it.
    pub folder: RefCell<Option<String>>,
    /// The clipboard's text.
    pub clipboard: RefCell<String>,
    /// Whether the app starts at login.
    pub autostart: Cell<bool>,
    /// The link the app was opened with.
    pub opened_with: RefCell<Option<String>>,
    /// The stored preferences.
    pub preferences: RefCell<BTreeMap<String, String>>,
    /// The language the pretend system asks for.
    pub system_language: RefCell<Option<String>>,
}

impl FakePlatform {
    /// A pretend machine that can do everything.
    pub fn new() -> Rc<Self> {
        Rc::new(Self::default())
    }

    /// Make `cap` answer unavailable with `why`.
    pub fn without(self: &Rc<Self>, cap: Cap, why: &'static str) -> Rc<Self> {
        self.unavailable.borrow_mut().insert(cap, why);
        self.clone()
    }

    /// The [`Platform`] the views see.
    pub fn platform(self: &Rc<Self>) -> Platform {
        let part = |cap| {
            Rc::new(Part {
                state: self.clone(),
                cap,
            })
        };
        Platform {
            folders: part(Cap::Folders),
            notifications: part(Cap::Notifications),
            tray: part(Cap::Tray),
            window: part(Cap::Window),
            deep_links: part(Cap::DeepLinks),
            clipboard: part(Cap::Clipboard),
            terminal: part(Cap::Terminal),
            autostart: part(Cap::Autostart),
            preferences: part(Cap::Preferences),
        }
    }

    /// The calls so far.
    pub fn calls(&self) -> Vec<Call> {
        self.calls.borrow().clone()
    }
}

struct Part {
    state: Rc<FakePlatform>,
    cap: Cap,
}

impl Part {
    /// Record `call`, then answer with `then()` unless the capability is
    /// unavailable.
    fn act<T: 'static>(
        &self,
        call: Call,
        then: impl FnOnce() -> Result<T, PlatformError>,
    ) -> Answer<T> {
        if let Some(why) = self.unavailable() {
            return ready(Err(PlatformError::Unavailable(why)));
        }
        self.state.calls.borrow_mut().push(call);
        ready(then())
    }
}

impl Capability for Part {
    fn unavailable(&self) -> Option<&'static str> {
        self.state.unavailable.borrow().get(&self.cap).copied()
    }
}

impl FolderPicker for Part {
    fn pick_folder(&self, title: &str) -> Answer<String> {
        let folder = self.state.folder.borrow().clone();
        self.act(Call::PickFolder(title.into()), || {
            folder.ok_or(PlatformError::Declined)
        })
    }
}

impl Notifier for Part {
    fn notify(&self, title: &str, body: &str) -> Answer<()> {
        self.act(Call::Notify(title.into(), body.into()), || Ok(()))
    }
}

impl Tray for Part {
    fn set_waiting(&self, count: u32) -> Answer<()> {
        self.act(Call::SetWaiting(count), || Ok(()))
    }
}

impl WindowControls for Part {
    fn set_title(&self, title: &str) -> Answer<()> {
        self.act(Call::SetTitle(title.into()), || Ok(()))
    }
    fn minimize(&self) -> Answer<()> {
        self.act(Call::Minimize, || Ok(()))
    }
    fn toggle_maximize(&self) -> Answer<()> {
        self.act(Call::ToggleMaximize, || Ok(()))
    }
    fn close(&self) -> Answer<()> {
        self.act(Call::Close, || Ok(()))
    }
}

impl DeepLinks for Part {
    fn opened_with(&self) -> Option<String> {
        if self.unavailable().is_some() {
            return None;
        }
        self.state.opened_with.borrow().clone()
    }
}

impl Clipboard for Part {
    fn write_text(&self, text: &str) -> Answer<()> {
        let state = self.state.clone();
        let text = text.to_owned();
        self.act(Call::WriteText(text.clone()), move || {
            *state.clipboard.borrow_mut() = text;
            Ok(())
        })
    }
    fn read_text(&self) -> Answer<String> {
        let text = self.state.clipboard.borrow().clone();
        self.act(Call::ReadText, || Ok(text))
    }
}

impl TerminalLauncher for Part {
    fn open_terminal(&self, folder: &str) -> Answer<()> {
        self.act(Call::OpenTerminal(folder.into()), || Ok(()))
    }
}

impl Autostart for Part {
    fn is_enabled(&self) -> Answer<bool> {
        let on = self.state.autostart.get();
        self.act(Call::IsAutostart, move || Ok(on))
    }
    fn set_enabled(&self, enabled: bool) -> Answer<()> {
        let state = self.state.clone();
        self.act(Call::SetAutostart(enabled), move || {
            state.autostart.set(enabled);
            Ok(())
        })
    }
}

impl Preferences for Part {
    fn get(&self, key: &str) -> Option<String> {
        if self.unavailable().is_some() {
            return None;
        }
        self.state.preferences.borrow().get(key).cloned()
    }
    fn set(&self, key: &str, value: &str) -> Result<(), PlatformError> {
        if let Some(why) = self.unavailable() {
            return Err(PlatformError::Unavailable(why));
        }
        self.state
            .calls
            .borrow_mut()
            .push(Call::SetPreference(key.into(), value.into()));
        self.state
            .preferences
            .borrow_mut()
            .insert(key.into(), value.into());
        Ok(())
    }
    fn system_language(&self) -> Option<String> {
        if self.unavailable().is_some() {
            return None;
        }
        self.state.system_language.borrow().clone()
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::*;

    #[test]
    fn records_calls_and_keeps_state() {
        let fake = FakePlatform::new();
        let platform = fake.platform();
        block_on(platform.clipboard.write_text("cargo test")).unwrap();
        assert_eq!(
            block_on(platform.clipboard.read_text()).unwrap(),
            "cargo test"
        );
        block_on(platform.autostart.set_enabled(true)).unwrap();
        assert!(block_on(platform.autostart.is_enabled()).unwrap());
        assert_eq!(
            fake.calls(),
            [
                Call::WriteText("cargo test".into()),
                Call::ReadText,
                Call::SetAutostart(true),
                Call::IsAutostart
            ]
        );
    }

    #[test]
    fn a_closed_picker_is_declined() {
        let platform = FakePlatform::new().platform();
        assert_eq!(
            block_on(platform.folders.pick_folder("Open")),
            Err(PlatformError::Declined)
        );
    }

    #[test]
    fn an_unavailable_capability_says_why_and_records_nothing() {
        let fake = FakePlatform::new().without(Cap::Terminal, "no terminal here");
        let platform = fake.platform();
        assert_eq!(platform.terminal.unavailable(), Some("no terminal here"));
        assert_eq!(platform.clipboard.unavailable(), None);
        assert_eq!(
            block_on(platform.terminal.open_terminal("/tmp")),
            Err(PlatformError::Unavailable("no terminal here"))
        );
        assert!(fake.calls().is_empty());
    }
}
