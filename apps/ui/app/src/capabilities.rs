//! The one place the app picks the machine's answers (PRD §5.1): the
//! desktop's native window and dialogs, or the browser's APIs. Views read
//! the [`Platform`] from context; tests provide a fake one instead.

use dioxus::prelude::*;
use platform::Platform;

/// How the app starts on this target. The desktop window opens where it
/// was last closed, and saves its place as it moves.
pub fn launcher() -> dioxus::LaunchBuilder {
    let launch = dioxus::LaunchBuilder::new();
    #[cfg(feature = "desktop")]
    let launch = launch.with_cfg(platform::desktop::config());
    launch
}

/// Run `on` with the row's id when the person chooses a usage row in the
/// desktop tray's menu; other targets have no tray.
pub fn use_tray_choices(on: impl FnMut(String) + 'static) {
    #[cfg(feature = "desktop")]
    platform::desktop::use_tray_choices(on);
    #[cfg(not(feature = "desktop"))]
    drop(on);
}

/// Provide this machine's capabilities to every view, once, at the root.
pub fn use_platform_provider() -> Platform {
    use_context_provider(Platform::current)
}

/// The machine's capabilities, for a view that uses one.
pub fn use_platform() -> Platform {
    use_context()
}

/// Whether `base` is a host on this machine, so a path chosen here is a
/// path the host can open.
pub fn on_this_machine(base: &str) -> bool {
    let rest = base
        .strip_prefix("http://")
        .or_else(|| base.strip_prefix("https://"))
        .unwrap_or(base);
    let authority = rest.split('/').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

/// Choose a folder for the host to open (issue #634). The desktop app,
/// talking to a host on the same machine, opens the native dialog; any
/// other case asks the host to open its own dialog. `Ok(None)` means the
/// person closed the dialog.
pub async fn choose_folder(
    platform: &Platform,
    host: &transport::Host,
    title: &str,
) -> Result<Option<String>, String> {
    if platform.folders.unavailable().is_none() && on_this_machine(host.base()) {
        return match platform.folders.pick_folder(title).await {
            Ok(path) => Ok(Some(path)),
            Err(platform::PlatformError::Declined) => Ok(None),
            Err(e) => Err(crate::i18n::tf(
                "folders.pickFailed",
                &[("reason", &e.to_string())],
            )),
        };
    }
    host.post::<_, protocol::types::PickedFolder>("/api/fs/pick-folder", &serde_json::json!({}))
        .await
        .map(|picked| picked.path)
        .map_err(|e| crate::messages::host_error(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_host_on_this_machine_takes_local_paths() {
        assert!(on_this_machine("http://127.0.0.1:3000"));
        assert!(on_this_machine("http://localhost:4100/"));
        assert!(on_this_machine("http://[::1]:3000"));
        assert!(!on_this_machine("http://192.168.1.4:3000"));
        assert!(!on_this_machine("https://studio.example.com"));
        assert!(!on_this_machine(""));
    }
}
