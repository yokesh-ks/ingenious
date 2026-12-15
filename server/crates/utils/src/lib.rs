//! Shared helpers for the Ingenious backend (PRD §8).

use std::path::PathBuf;

/// The environment variable that moves Ingenious's data folder, as tests do.
pub const DATA_DIR_ENV: &str = "INGENIOUS_DATA_DIR";

/// The folder's name inside the operating system's app-data folder.
const APP_FOLDER: &str = "ingenious";

/// Where Ingenious keeps the data it owns, such as chats' scratch folders
/// (PRD §6.2 Chats): `$INGENIOUS_DATA_DIR` when set, otherwise the
/// operating system's app-data folder — `~/Library/Application Support` on
/// macOS, `%APPDATA%` on Windows and `$XDG_DATA_HOME` (or
/// `~/.local/share`) elsewhere.
pub fn data_dir() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    if let Some(dir) = var(DATA_DIR_ENV) {
        return PathBuf::from(dir);
    }
    app_data_dir(&var).join(APP_FOLDER)
}

fn app_data_dir(var: &impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    let home = || var("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into());
    if cfg!(target_os = "macos") {
        home().join("Library/Application Support")
    } else if cfg!(windows) {
        var("APPDATA")
            .map(PathBuf::from)
            .or_else(|| var("USERPROFILE").map(|p| PathBuf::from(p).join("AppData/Roaming")))
            .unwrap_or_else(|| ".".into())
    } else {
        var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".local/share"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_data_folder_follows_the_operating_system() {
        let vars = |name: &str| match name {
            "HOME" => Some("/home/ana".into()),
            "XDG_DATA_HOME" => Some("/data".into()),
            "APPDATA" => Some("C:\\Users\\ana\\AppData\\Roaming".into()),
            _ => None,
        };
        let dir = app_data_dir(&vars);
        if cfg!(target_os = "macos") {
            assert_eq!(dir, PathBuf::from("/home/ana/Library/Application Support"));
        } else if cfg!(windows) {
            assert_eq!(dir, PathBuf::from("C:\\Users\\ana\\AppData\\Roaming"));
        } else {
            assert_eq!(dir, PathBuf::from("/data"));
        }
    }

    #[test]
    fn the_environment_variable_moves_the_data_folder() {
        std::env::set_var(DATA_DIR_ENV, "/tmp/ingenious-test-data");
        assert_eq!(data_dir(), PathBuf::from("/tmp/ingenious-test-data"));
        std::env::remove_var(DATA_DIR_ENV);
        assert!(data_dir().ends_with(APP_FOLDER));
    }

    #[test]
    fn without_xdg_data_home_linux_uses_local_share() {
        if cfg!(any(target_os = "macos", windows)) {
            return;
        }
        let vars = |name: &str| (name == "HOME").then(|| "/home/ana".into());
        assert_eq!(app_data_dir(&vars), PathBuf::from("/home/ana/.local/share"));
    }
}
