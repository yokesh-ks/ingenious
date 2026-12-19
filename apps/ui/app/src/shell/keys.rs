//! App-wide keyboard shortcuts (Issue #436): one listener on the page
//! turns a key press into a combination such as `mod+shift+.`, and the
//! shell runs the command bound to it. The bindings are the ones Settings
//! → Shortcuts lists, so the list and the keys cannot drift apart.

use dioxus::prelude::*;

use crate::settings::basics::{Keys, SHORTCUTS};

/// A command a shortcut runs anywhere in the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    ToggleSidebar,
    ToggleFocusMode,
    OpenPalette,
}

impl Command {
    /// The catalogue key of the shortcut's name in Settings → Shortcuts.
    pub fn action(self) -> &'static str {
        match self {
            Command::ToggleSidebar => "settings.shortcut.toggleSidebar",
            Command::ToggleFocusMode => "settings.shortcut.toggleFocusMode",
            Command::OpenPalette => "settings.shortcut.openTheCommandPalette",
        }
    }

    pub const ALL: [Command; 3] = [
        Command::ToggleSidebar,
        Command::ToggleFocusMode,
        Command::OpenPalette,
    ];

    /// The keys bound to it, as Settings → Shortcuts lists them.
    pub fn keys(self) -> Option<Keys> {
        SHORTCUTS
            .iter()
            .find(|(action, _)| *action == self.action())
            .map(|(_, keys)| *keys)
    }
}

/// The combination the listener reports for `keys`: `mod` is ⌘ on Apple
/// keyboards and Ctrl elsewhere; `ctrl` is the Control key itself.
pub fn combo(keys: Keys) -> String {
    let (prefix, key) = match keys {
        Keys::Primary(k) => ("mod+", k),
        Keys::Alt(k) => ("mod+alt+", k),
        Keys::Shift(k) => ("mod+shift+", k),
        Keys::Control(k) => ("ctrl+", k),
    };
    let key = match key {
        "↩" => "enter".to_owned(),
        other => other.to_lowercase(),
    };
    format!("{prefix}{key}")
}

/// The command bound to a reported combination.
pub fn command_for(reported: &str) -> Option<Command> {
    Command::ALL
        .into_iter()
        .find(|command| command.keys().is_some_and(|keys| combo(keys) == reported))
}

/// The script that reports bound combinations, holding their list so it
/// can stop the browser's own use of them.
fn listener(bound: &[String]) -> String {
    let list = serde_json::to_string(bound).unwrap_or_else(|_| "[]".into());
    format!(
        r#"(() => {{
  const bound = new Set({list});
  const apple = /Mac|iPhone|iPad/.test(navigator.userAgent);
  const names = {{ Period: ".", Comma: ",", Slash: "/", Backslash: "\\", Backquote: "`", Enter: "enter", Space: "space" }};
  document.addEventListener("keydown", (e) => {{
    const code = e.code || "";
    const key = code.startsWith("Key") ? code.slice(3).toLowerCase()
      : code.startsWith("Digit") ? code.slice(5)
      : names[code] || (e.key || "").toLowerCase();
    const primary = apple ? e.metaKey : e.ctrlKey;
    let combo = "";
    if (primary) {{
      combo = "mod+" + (e.altKey ? "alt+" : "") + (e.shiftKey ? "shift+" : "") + key;
    }} else if (e.ctrlKey) {{
      combo = "ctrl+" + key;
    }}
    if (combo && bound.has(combo)) {{
      e.preventDefault();
      dioxus.send(combo);
    }}
  }});
}})();"#
    )
}

/// Listens for the bound shortcuts while the shell is shown and hands
/// each command to `run`.
pub fn use_shortcuts(mut run: impl FnMut(Command) + 'static) {
    use_hook(move || {
        let bound: Vec<String> = Command::ALL
            .into_iter()
            .filter_map(Command::keys)
            .map(combo)
            .collect();
        spawn(async move {
            let mut keys = document::eval(&listener(&bound));
            while let Ok(reported) = keys.recv::<String>().await {
                if let Some(command) = command_for(&reported) {
                    run(command);
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_listed_in_settings_with_its_keys() {
        for command in Command::ALL {
            assert!(
                command.keys().is_some(),
                "{command:?} is not in Settings → Shortcuts"
            );
        }
    }

    #[test]
    fn reported_combinations_find_their_command() {
        assert_eq!(combo(Keys::Primary("B")), "mod+b");
        assert_eq!(combo(Keys::Shift(".")), "mod+shift+.");
        assert_eq!(combo(Keys::Alt("↩")), "mod+alt+enter");
        assert_eq!(command_for("mod+b"), Some(Command::ToggleSidebar));
        assert_eq!(
            command_for(&combo(Command::ToggleFocusMode.keys().unwrap())),
            Some(Command::ToggleFocusMode)
        );
        assert_eq!(command_for("mod+q"), None);
    }

    #[test]
    fn the_listener_knows_only_the_bound_keys() {
        let script = listener(&["mod+b".into()]);
        assert!(script.contains(r#"new Set(["mod+b"])"#));
        assert!(script.contains("dioxus.send(combo)"));
    }
}
