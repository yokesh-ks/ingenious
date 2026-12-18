//! The user's own rules (PRD 2.0 §15 Settings → Rules & Memory): global
//! instructions in the `AGENTS.md` style and personal preferences that go
//! in every session's system prompt, a switch for each, a switch per
//! repository for its own `AGENTS.md`, and the memory controls.
//!
//! Everything lives as plain files in one folder, so the user can still
//! open them: `AGENTS.md`, `PREFERENCES.md` and `rules.json`.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// The global instructions file.
pub const GLOBAL_FILE: &str = "AGENTS.md";
/// The personal preferences file.
pub const PREFERENCES_FILE: &str = "PREFERENCES.md";
/// The switches and memory controls.
pub const CONFIG_FILE: &str = "rules.json";

/// How long memory entries are kept, in days, unless the user says.
pub const DEFAULT_RETENTION_DAYS: u32 = 90;
/// How many importing files an edit may touch before the impact check
/// shows them first (#510).
pub const DEFAULT_IMPACT_THRESHOLD: u32 = 10;
/// The highest impact threshold the user may set.
pub const MAX_IMPACT_THRESHOLD: u32 = 10_000;

/// The longest the user may keep memory entries, in days.
pub const MAX_RETENTION_DAYS: u32 = 3650;

/// The switches and memory controls kept in `rules.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RulesConfig {
    /// Whether the global `AGENTS.md` goes in the system prompt.
    pub global_enabled: bool,
    /// Whether `PREFERENCES.md` goes in the system prompt.
    pub preferences_enabled: bool,
    /// Repository folders whose own `AGENTS.md` files are not loaded.
    pub disabled_projects: Vec<String>,
    /// Whether the agent suggests keeping lasting preferences.
    pub memory_nudges: bool,
    /// How many days memory entries are kept.
    pub memory_retention_days: u32,
    /// Editing a file imported by more files than this first shows what
    /// depends on it; 0 turns the check off (#510).
    pub impact_threshold: u32,
}

impl Default for RulesConfig {
    fn default() -> Self {
        Self {
            global_enabled: true,
            preferences_enabled: true,
            disabled_projects: Vec::new(),
            memory_nudges: true,
            memory_retention_days: DEFAULT_RETENTION_DAYS,
            impact_threshold: DEFAULT_IMPACT_THRESHOLD,
        }
    }
}

/// The folder that holds the user's rules.
#[derive(Debug, Clone)]
pub struct UserRules {
    dir: PathBuf,
}

/// The key a repository folder is kept under in `disabled_projects`.
pub fn project_key(root: &Path) -> String {
    fs::canonicalize(root)
        .unwrap_or_else(|_| root.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

impl UserRules {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn global_path(&self) -> PathBuf {
        self.dir.join(GLOBAL_FILE)
    }

    pub fn preferences_path(&self) -> PathBuf {
        self.dir.join(PREFERENCES_FILE)
    }

    /// The switches and memory controls; the defaults when the file is
    /// missing or unreadable.
    pub fn config(&self) -> RulesConfig {
        match fs::read_to_string(self.dir.join(CONFIG_FILE)) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|err| {
                tracing::warn!(%err, "rules.json is not valid; using the defaults");
                RulesConfig::default()
            }),
            Err(_) => RulesConfig::default(),
        }
    }

    pub fn save_config(&self, config: &RulesConfig) -> io::Result<()> {
        let text = serde_json::to_string_pretty(config).map_err(io::Error::other)?;
        write(&self.dir.join(CONFIG_FILE), &format!("{text}\n"))
    }

    /// The global instructions as written; empty when there are none.
    pub fn global(&self) -> String {
        fs::read_to_string(self.global_path()).unwrap_or_default()
    }

    pub fn set_global(&self, text: &str) -> io::Result<()> {
        write(&self.global_path(), text)
    }

    /// The personal preferences as written; empty when there are none.
    pub fn preferences(&self) -> String {
        fs::read_to_string(self.preferences_path()).unwrap_or_default()
    }

    pub fn set_preferences(&self, text: &str) -> io::Result<()> {
        write(&self.preferences_path(), text)
    }

    /// Whether a repository's own `AGENTS.md` files are loaded.
    pub fn project_enabled(&self, root: &Path) -> bool {
        let key = project_key(root);
        !self.config().disabled_projects.contains(&key)
    }

    /// Turns a repository's own `AGENTS.md` files on or off.
    pub fn set_project_enabled(&self, root: &Path, enabled: bool) -> io::Result<()> {
        let key = project_key(root);
        let mut config = self.config();
        config.disabled_projects.retain(|k| *k != key);
        if !enabled {
            config.disabled_projects.push(key);
            config.disabled_projects.sort();
        }
        self.save_config(&config)
    }

    /// What goes at the top of every session's system prompt: the global
    /// rules, the personal preferences and the memory nudge, as each is
    /// switched on. `None` when there is nothing.
    pub fn prompt(&self) -> Option<String> {
        let config = self.config();
        let mut parts = Vec::new();
        let global = self.global();
        if config.global_enabled && !global.trim().is_empty() {
            parts.push(format!(
                "The user's global rules apply in every session and every repository. \
                 Follow them unless the project's own instructions say otherwise.\n\n\
                 <user_rules path=\"{GLOBAL_FILE}\">\n{}\n</user_rules>",
                global.trim_end()
            ));
        }
        let preferences = self.preferences();
        if config.preferences_enabled && !preferences.trim().is_empty() {
            parts.push(format!(
                "The user's personal preferences say how they like to work.\n\n\
                 <user_preferences>\n{}\n</user_preferences>",
                preferences.trim_end()
            ));
        }
        if config.memory_nudges {
            parts.push(
                "When the user states a lasting preference about how they like to work, \
                 suggest once that they keep it in their personal preferences under \
                 Settings → Rules & Memory."
                    .to_owned(),
            );
        }
        (!parts.is_empty()).then(|| parts.join("\n\n"))
    }
}

/// Writes a file whole, through a temporary file beside it, so a crash never
/// leaves half of it.
fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fresh empty folder under the system's temporary folder.
    fn temp() -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ingenious-user-rules-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_prompt_holds_what_is_switched_on() {
        let dir = temp();
        let rules = UserRules::new(dir.as_path());
        let only_nudge = rules.prompt().unwrap();
        assert!(
            only_nudge.contains("Rules & Memory"),
            "nudges are on by default"
        );

        rules.set_global("Answer in British English.\n").unwrap();
        rules.set_preferences("I like small commits.").unwrap();
        let prompt = rules.prompt().unwrap();
        assert!(prompt.contains(
            "<user_rules path=\"AGENTS.md\">\nAnswer in British English.\n</user_rules>"
        ));
        assert!(prompt.contains("I like small commits."));

        let mut config = rules.config();
        config.global_enabled = false;
        config.memory_nudges = false;
        rules.save_config(&config).unwrap();
        let prompt = rules.prompt().unwrap();
        assert!(
            !prompt.contains("British"),
            "a switched-off file is left out"
        );
        assert!(!prompt.contains("Rules & Memory"));
        assert!(prompt.contains("small commits"));

        config.preferences_enabled = false;
        rules.save_config(&config).unwrap();
        assert_eq!(rules.prompt(), None);
    }

    #[test]
    fn a_repository_can_be_switched_off_and_on() {
        let dir = temp();
        let repo = temp();
        let rules = UserRules::new(dir.as_path());
        assert!(rules.project_enabled(repo.as_path()));
        rules.set_project_enabled(repo.as_path(), false).unwrap();
        assert!(!rules.project_enabled(repo.as_path()));
        rules.set_project_enabled(repo.as_path(), false).unwrap();
        assert_eq!(rules.config().disabled_projects.len(), 1, "kept once");
        rules.set_project_enabled(repo.as_path(), true).unwrap();
        assert!(rules.project_enabled(repo.as_path()));
    }

    #[test]
    fn an_unreadable_config_falls_back_to_the_defaults() {
        let dir = temp();
        fs::write(dir.as_path().join(CONFIG_FILE), "{ not json").unwrap();
        assert_eq!(
            UserRules::new(dir.as_path()).config(),
            RulesConfig::default()
        );
        fs::write(
            dir.as_path().join(CONFIG_FILE),
            r#"{"memory_nudges": false}"#,
        )
        .unwrap();
        let config = UserRules::new(dir.as_path()).config();
        assert!(!config.memory_nudges);
        assert!(config.global_enabled, "missing fields keep their defaults");
    }
}
