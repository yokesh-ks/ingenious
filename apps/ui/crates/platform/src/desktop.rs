//! The desktop app's answers: the native window and tray, the system file
//! dialog and notifications, and plain files for starting at login.
//!
//! Deep links: the installer registers `ingenious://` with the operating
//! system, which starts the app with the link as an argument; this reads
//! it from there. Handing a link to an app that is already running needs
//! the single-instance launcher that ships with the desktop package.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
};

use dioxus::desktop::trayicon::{TrayIcon, TrayIconBuilder};
use futures::channel::oneshot;

use crate::{
    Answer, Autostart, Capability, Clipboard, DeepLinks, FolderPicker, Notifier, Platform,
    PlatformError, TerminalLauncher, Tray, WindowControls, ready,
};

/// The URL scheme the installer registers.
pub const SCHEME: &str = "ingenious://";

/// The desktop answers for every capability.
pub fn platform() -> Platform {
    Platform {
        folders: Rc::new(Dialogs),
        notifications: Rc::new(Notifications),
        tray: Rc::new(DesktopTray::default()),
        window: Rc::new(Window),
        deep_links: Rc::new(Links),
        clipboard: Rc::new(WebviewClipboard),
        terminal: Rc::new(Terminal),
        autostart: Rc::new(LoginItem),
    }
}

fn failed(e: impl std::fmt::Display) -> PlatformError {
    PlatformError::Failed(e.to_string())
}

/// Run `work` off the UI thread and answer when it is done.
fn off_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, PlatformError> + Send + 'static,
) -> Answer<T> {
    let (tx, rx) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    Box::pin(async move {
        rx.await
            .unwrap_or_else(|_| Err(failed("the work thread stopped")))
    })
}

struct Dialogs;
impl Capability for Dialogs {}
impl FolderPicker for Dialogs {
    fn pick_folder(&self, title: &str) -> Answer<String> {
        let dialog = rfd::AsyncFileDialog::new().set_title(title).pick_folder();
        Box::pin(async move {
            dialog
                .await
                .map(|folder| folder.path().display().to_string())
                .ok_or(PlatformError::Declined)
        })
    }
}

struct Notifications;
impl Capability for Notifications {}
impl Notifier for Notifications {
    fn notify(&self, title: &str, body: &str) -> Answer<()> {
        let (title, body) = (title.to_owned(), body.to_owned());
        off_thread(move || {
            notify_rust::Notification::new()
                .appname("Ingenious")
                .summary(&title)
                .body(&body)
                .show()
                .map(|_| ())
                .map_err(failed)
        })
    }
}

/// The tray entry, made on first use so an app that never has anything
/// waiting shows none.
#[derive(Default)]
struct DesktopTray {
    icon: RefCell<Option<TrayIcon>>,
}

/// The tray tooltip for `count` waiting items.
pub fn tray_tooltip(count: u32) -> String {
    match count {
        0 => "Ingenious".to_owned(),
        1 => "Ingenious: 1 thing waits on you".to_owned(),
        n => format!("Ingenious: {n} things wait on you"),
    }
}

impl Capability for DesktopTray {}
impl Tray for DesktopTray {
    fn set_waiting(&self, count: u32) -> Answer<()> {
        let mut icon = self.icon.borrow_mut();
        if icon.is_none() {
            let image = match dioxus::desktop::default_icon() {
                Ok(image) => image,
                Err(e) => return ready(Err(failed(e))),
            };
            match TrayIconBuilder::new().with_icon(image).build() {
                Ok(made) => *icon = Some(made),
                Err(e) => return ready(Err(failed(e))),
            }
        }
        let Some(tray) = icon.as_ref() else {
            return ready(Ok(()));
        };
        let result = tray.set_tooltip(Some(tray_tooltip(count))).map_err(failed);
        // The menu bar shows the count beside the icon on macOS; other
        // systems ignore the title.
        tray.set_title(if count == 0 {
            None
        } else {
            Some(count.to_string())
        });
        ready(result)
    }
}

struct Window;
impl Capability for Window {}
impl WindowControls for Window {
    fn set_title(&self, title: &str) -> Answer<()> {
        dioxus::desktop::window().set_title(title);
        ready(Ok(()))
    }
    fn minimize(&self) -> Answer<()> {
        dioxus::desktop::window().set_minimized(true);
        ready(Ok(()))
    }
    fn toggle_maximize(&self) -> Answer<()> {
        let window = dioxus::desktop::window();
        window.set_maximized(!window.is_maximized());
        ready(Ok(()))
    }
    fn close(&self) -> Answer<()> {
        dioxus::desktop::window().close();
        ready(Ok(()))
    }
}

/// The `ingenious://` link among `args`, if the system passed one.
pub fn link_in(args: impl IntoIterator<Item = String>) -> Option<String> {
    args.into_iter().find(|arg| arg.starts_with(SCHEME))
}

struct Links;
impl Capability for Links {}
impl DeepLinks for Links {
    fn opened_with(&self) -> Option<String> {
        link_in(std::env::args().skip(1))
    }
}

/// The webview's own clipboard API: the desktop app runs in a webview,
/// which already reaches the system clipboard.
struct WebviewClipboard;
impl Capability for WebviewClipboard {}
impl Clipboard for WebviewClipboard {
    fn write_text(&self, text: &str) -> Answer<()> {
        let eval = dioxus::document::eval(
            "const text = await dioxus.recv(); await navigator.clipboard.writeText(text); return true;",
        );
        let text = text.to_owned();
        Box::pin(async move {
            eval.send(text).map_err(failed)?;
            eval.await.map(|_| ()).map_err(failed)
        })
    }
    fn read_text(&self) -> Answer<String> {
        let eval = dioxus::document::eval("return await navigator.clipboard.readText();");
        Box::pin(async move {
            let value = eval.await.map_err(failed)?;
            Ok(value.as_str().unwrap_or_default().to_owned())
        })
    }
}

/// How to open a terminal in `folder` on `os`: the program and its
/// arguments, tried in order until one starts.
pub fn terminal_commands(os: &str, folder: &str) -> Vec<(String, Vec<String>)> {
    let own = |program: &str, args: &[&str]| {
        (
            program.to_owned(),
            args.iter().map(|a| (*a).to_owned()).collect(),
        )
    };
    match os {
        "macos" => vec![own("open", &["-a", "Terminal", folder])],
        "windows" => vec![own("cmd", &["/C", "start", "cmd"])],
        _ => vec![
            own("x-terminal-emulator", &[]),
            own("gnome-terminal", &[]),
            own("konsole", &[]),
            own("xterm", &[]),
        ],
    }
}

struct Terminal;
impl Capability for Terminal {}
impl TerminalLauncher for Terminal {
    fn open_terminal(&self, folder: &str) -> Answer<()> {
        if !Path::new(folder).is_dir() {
            return ready(Err(failed(format!("{folder} is not a folder"))));
        }
        for (program, args) in terminal_commands(std::env::consts::OS, folder) {
            if Command::new(&program)
                .args(&args)
                .current_dir(folder)
                .spawn()
                .is_ok()
            {
                return ready(Ok(()));
            }
        }
        ready(Err(failed("no terminal program was found")))
    }
}

/// Where the login item lives on `os` and what it says, for the app at
/// `exe`. `home` is the person's home folder; `config` is
/// `XDG_CONFIG_HOME` on Linux and `APPDATA` on Windows, when set.
pub fn login_item(os: &str, home: &Path, config: Option<&Path>, exe: &Path) -> (PathBuf, String) {
    let exe = exe.display();
    match os {
        "macos" => (
            home.join("Library/LaunchAgents/dev.ingenious.app.plist"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                 <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                 <plist version=\"1.0\"><dict>\
                 <key>Label</key><string>dev.ingenious.app</string>\
                 <key>ProgramArguments</key><array><string>{exe}</string></array>\
                 <key>RunAtLoad</key><true/>\
                 </dict></plist>\n"
            ),
        ),
        "windows" => {
            let appdata = config
                .map(Path::to_path_buf)
                .unwrap_or_else(|| home.join("AppData/Roaming"));
            (
                appdata.join("Microsoft/Windows/Start Menu/Programs/Startup/Ingenious.cmd"),
                format!("@start \"\" \"{exe}\"\r\n"),
            )
        }
        _ => {
            let config = config
                .map(Path::to_path_buf)
                .unwrap_or_else(|| home.join(".config"));
            (
                config.join("autostart/ingenious.desktop"),
                format!("[Desktop Entry]\nType=Application\nName=Ingenious\nExec=\"{exe}\"\n"),
            )
        }
    }
}

struct LoginItem;

impl LoginItem {
    fn path_and_text() -> Result<(PathBuf, String), PlatformError> {
        let os = std::env::consts::OS;
        let home = std::env::var_os(if os == "windows" {
            "USERPROFILE"
        } else {
            "HOME"
        })
        .map(PathBuf::from)
        .ok_or_else(|| failed("the home folder is not known"))?;
        let config = std::env::var_os(if os == "windows" {
            "APPDATA"
        } else {
            "XDG_CONFIG_HOME"
        })
        .map(PathBuf::from);
        let exe = std::env::current_exe().map_err(failed)?;
        Ok(login_item(os, &home, config.as_deref(), &exe))
    }
}

impl Capability for LoginItem {}
impl Autostart for LoginItem {
    fn is_enabled(&self) -> Answer<bool> {
        off_thread(|| Ok(LoginItem::path_and_text()?.0.exists()))
    }
    fn set_enabled(&self, enabled: bool) -> Answer<()> {
        off_thread(move || {
            let (path, text) = LoginItem::path_and_text()?;
            if enabled {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(failed)?;
                }
                std::fs::write(&path, text).map_err(failed)
            } else if path.exists() {
                std::fs::remove_file(&path).map_err(failed)
            } else {
                Ok(())
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_is_found_among_the_arguments() {
        let args = [
            "--verbose".to_owned(),
            "ingenious://open/session/7".to_owned(),
        ];
        assert_eq!(link_in(args), Some("ingenious://open/session/7".to_owned()));
        assert_eq!(link_in(["--verbose".to_owned()]), None);
    }

    #[test]
    fn each_system_keeps_its_login_item_in_its_own_place() {
        let home = Path::new("/home/a");
        let exe = Path::new("/opt/ingenious/ingenious");
        let (linux, text) = login_item("linux", home, None, exe);
        assert_eq!(
            linux,
            Path::new("/home/a/.config/autostart/ingenious.desktop")
        );
        assert!(text.contains("Exec=\"/opt/ingenious/ingenious\""));
        let (xdg, _) = login_item("linux", home, Some(Path::new("/x")), exe);
        assert_eq!(xdg, Path::new("/x/autostart/ingenious.desktop"));
        let (mac, plist) = login_item("macos", home, None, exe);
        assert!(mac.ends_with("Library/LaunchAgents/dev.ingenious.app.plist"));
        assert!(plist.contains("<key>RunAtLoad</key><true/>"));
        let (win, _) = login_item(
            "windows",
            home,
            Some(Path::new("C:/Users/a/AppData/Roaming")),
            exe,
        );
        assert!(win.ends_with("Startup/Ingenious.cmd"));
    }

    #[test]
    fn a_terminal_opens_with_each_systems_program() {
        assert_eq!(
            terminal_commands("macos", "/p")[0].1,
            ["-a", "Terminal", "/p"]
        );
        assert_eq!(terminal_commands("windows", "/p")[0].0, "cmd");
        assert_eq!(terminal_commands("linux", "/p")[0].0, "x-terminal-emulator");
    }

    #[test]
    fn the_tooltip_counts_what_waits() {
        assert_eq!(tray_tooltip(0), "Ingenious");
        assert_eq!(tray_tooltip(1), "Ingenious: 1 thing waits on you");
        assert_eq!(tray_tooltip(4), "Ingenious: 4 things wait on you");
    }
}
