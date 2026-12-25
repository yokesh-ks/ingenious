//! The Ingenious desktop app (ADR 0036, #770): the React UI from apps/web
//! in a Tauri window. The shell starts or finds the host on this machine,
//! opens the window on it, and answers the UI's platform layer
//! (apps/web/src/platform/tauri.ts): the folder picker, notifications, the
//! clipboard, outside links, `ingenious://` links, start at login, the tray
//! gauge and the window's remembered size and place.

pub mod host;
mod tray;
mod tray_gauge;

use std::time::Duration;

use tauri::{Manager, Url};
use tauri_plugin_autostart::MacosLauncher;

/// The host the app talks to, as the web app's INGENIOUS_HOST names it.
pub const HOST_ENV: &str = "INGENIOUS_HOST";
const DEFAULT_HOST: &str = "http://127.0.0.1:3000";
/// How long a host the app started may take to answer.
const START_LIMIT: Duration = Duration::from_secs(30);

/// The host's address, without a trailing slash.
pub fn host_base(named: Option<String>) -> String {
    named
        .map(|base| base.trim().trim_end_matches('/').to_string())
        .filter(|base| base.starts_with("http://") || base.starts_with("https://"))
        .unwrap_or_else(|| DEFAULT_HOST.to_string())
}

/// The start page with the reason the host could not start.
fn problem_page(outcome: &host::Outcome) -> String {
    let problem = if matches!(outcome, host::Outcome::Missing) {
        "missing"
    } else {
        "slow"
    };
    format!("index.html?problem={problem}")
}

pub fn run() {
    tauri::Builder::default()
        // A second launch, such as an ingenious:// link, goes to the open window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_window(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .invoke_handler(tauri::generate_handler![tray::set_tray_gauge])
        .setup(|app| {
            #[cfg(any(target_os = "linux", windows))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                // An AppImage or a portable build registers its scheme on first run.
                let _ = app.deep_link().register_all();
            }
            tray::build(app.handle())?;
            let base = host_base(std::env::var(HOST_ENV).ok());
            let web = app.path().resource_dir().ok().map(|dir| dir.join("web"));
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let outcome = host::ensure(&base, web.as_deref());
                let ready = matches!(outcome, host::Outcome::Remote | host::Outcome::Found)
                    || (matches!(outcome, host::Outcome::Started(_))
                        && host::wait_for(&base, START_LIMIT));
                if !ready {
                    eprintln!("ingenious: local host: {outcome:?}");
                }
                let Some(window) = handle.get_webview_window("main") else {
                    return;
                };
                let target = if ready {
                    Url::parse(&format!("{base}/")).ok()
                } else {
                    window
                        .url()
                        .ok()
                        .and_then(|here| here.join(&problem_page(&outcome)).ok())
                };
                if let Some(url) = target {
                    let _ = window.navigate(url);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the Ingenious desktop app failed to start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_address_defaults_to_this_machine() {
        assert_eq!(host_base(None), "http://127.0.0.1:3000");
        assert_eq!(
            host_base(Some("http://127.0.0.1:4100/".into())),
            "http://127.0.0.1:4100"
        );
        assert_eq!(
            host_base(Some(" https://studio.example.com ".into())),
            "https://studio.example.com"
        );
        assert_eq!(host_base(Some("ftp://x".into())), "http://127.0.0.1:3000");
    }

    #[test]
    fn the_start_page_names_why_the_host_is_not_there() {
        assert_eq!(
            problem_page(&host::Outcome::Missing),
            "index.html?problem=missing"
        );
        assert_eq!(
            problem_page(&host::Outcome::Failed("no".into())),
            "index.html?problem=slow"
        );
    }
}
