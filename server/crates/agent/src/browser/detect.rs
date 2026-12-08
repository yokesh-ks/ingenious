//! Finds a Chrome, Edge or Chromium install (PRD §6.1 Browser): the known
//! install paths for the OS first, then each name on `PATH`.

use std::path::{Path, PathBuf};

const NAMES: &[&str] = &[
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
    "microsoft-edge",
    "microsoft-edge-stable",
    "chrome",
    "msedge",
];

fn known_paths() -> Vec<PathBuf> {
    let list: &[&str] = if cfg!(target_os = "macos") {
        &[
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        ]
    } else if cfg!(windows) {
        &[
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ]
    } else {
        &["/opt/pw-browsers/chromium", "/usr/bin/chromium"]
    };
    list.iter().map(PathBuf::from).collect()
}

/// The first browser found among `paths`, then in `path_var`'s folders.
pub fn find_in(paths: &[PathBuf], path_var: &str) -> Option<PathBuf> {
    if let Some(found) = paths.iter().find(|p| p.is_file()) {
        return Some(found.clone());
    }
    let exe = if cfg!(windows) { ".exe" } else { "" };
    std::env::split_paths(path_var)
        .flat_map(|dir| NAMES.iter().map(move |n| dir.join(format!("{n}{exe}"))))
        .find(|p: &PathBuf| Path::is_file(p))
}

/// The browser installed on this machine, if any.
pub fn find() -> Option<PathBuf> {
    find_in(&known_paths(), &std::env::var("PATH").unwrap_or_default())
}

/// What the tool result tells the user when no browser is found.
pub const NOT_FOUND: &str = "No Chrome, Edge or Chromium browser was found on this machine, \
so the browser tools cannot run. Install one: macOS `brew install --cask google-chrome`; \
Windows `winget install Google.Chrome`; Linux `sudo apt install chromium` \
(or https://www.google.com/chrome/). Then ask again.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_known_path_first() {
        let dir = tempdir("known");
        let exe = dir.join("my-chrome");
        std::fs::write(&exe, "").unwrap();
        assert_eq!(find_in(std::slice::from_ref(&exe), ""), Some(exe));
    }

    #[test]
    fn falls_back_to_path_var() {
        let dir = tempdir("pathvar");
        let exe = dir.join(if cfg!(windows) {
            "chromium.exe"
        } else {
            "chromium"
        });
        std::fs::write(&exe, "").unwrap();
        let var = std::env::join_paths([&dir]).unwrap();
        assert_eq!(
            find_in(
                &[PathBuf::from("/nonexistent/chrome")],
                var.to_str().unwrap()
            ),
            Some(exe)
        );
    }

    #[test]
    fn none_when_nothing_exists() {
        let dir = tempdir("empty");
        let var = std::env::join_paths([&dir]).unwrap();
        assert_eq!(find_in(&[], var.to_str().unwrap()), None);
    }

    fn tempdir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ingenious-detect-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
