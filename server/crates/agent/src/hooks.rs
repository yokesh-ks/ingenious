//! Hooks (PRD §6.1 Hooks; ADR 0021): the user's own scripts, run before or
//! after a tool call. They are listed in `hooks.json` in the hooks folder:
//!
//! ```json
//! { "hooks": [
//!   { "when": "after", "tools": ["write", "edit"], "command": "prettier --write \"$INGENIOUS_FILE\"" },
//!   { "when": "before", "tools": ["bash"], "command": "./no-rm.sh" }
//! ] }
//! ```
//!
//! A hook runs like one of the agent's commands: through the session's
//! sandbox and policy, in the project folder. It sees the call in its
//! environment (`INGENIOUS_HOOK`, `INGENIOUS_TOOL_NAME`,
//! `INGENIOUS_TOOL_INPUT`, `INGENIOUS_FILE` for a `write` or `edit`,
//! `INGENIOUS_TOOL_FAILED` after it). A hook before the call that exits with
//! [`BLOCK_EXIT_CODE`] stops it, and its output tells the agent why. A hook
//! that fails, times out or cannot run is reported beside the tool's result
//! and the call goes on, so a broken hook never loses the turn.

use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::Deserialize;
use serde_json::Value;
use tokio::sync::watch;

use crate::{
    sandbox::{Policy, Sandbox},
    shell::{self, ShellOutcome},
    tools::ToolOutcome,
};

/// The file in the hooks folder that lists the hooks.
pub const FILE: &str = "hooks.json";
/// The exit code with which a hook run before a call stops it.
pub const BLOCK_EXIT_CODE: i32 = 2;
/// How long a hook may run when its entry sets no `timeout_secs`.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);
/// The most of a hook's output kept in a note.
const MAX_NOTE_CHARS: usize = 2_000;

/// When a hook runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum When {
    Before,
    After,
}

impl When {
    fn as_str(self) -> &'static str {
        match self {
            When::Before => "before",
            When::After => "after",
        }
    }
}

/// One entry of `hooks.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hook {
    pub when: When,
    /// The tools it runs for, by name; empty runs it for every tool.
    #[serde(default)]
    pub tools: Vec<String>,
    /// A shell command; a leading `./` or `../` starts in the hooks folder.
    pub command: String,
    /// How long it may run before it is stopped; 60 seconds when unset.
    #[serde(default)]
    pub timeout_secs: Option<u64>,
    /// Set for a plugin's hook (#525): what it may do, which narrows the
    /// session's policy, and the folder its `./` programs are in.
    #[serde(skip)]
    pub bounds: Option<Bounds>,
}

/// The limits on a plugin's hook (#525), from the permissions its package
/// manifest declares. A hook never gets more than the session's own
/// commands, and never runs longer than [`MAX_PLUGIN_SECS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bounds {
    /// The plugin's id, which names the hook in notes.
    pub plugin: String,
    /// The plugin's folder: `INGENIOUS_HOOKS_DIR` and where `./` starts.
    pub dir: PathBuf,
    /// It declares `network`.
    pub network: bool,
    /// It declares `fs.write`; without it the hook may write nowhere.
    pub write: bool,
}

/// The longest a plugin's hook may run.
pub const MAX_PLUGIN_SECS: u64 = 30;

impl Bounds {
    /// `policy` narrowed to what the plugin declared.
    pub fn narrow(&self, policy: &Policy) -> Policy {
        let mut narrowed = policy.clone();
        narrowed.network = policy.network && self.network;
        if !self.write {
            narrowed.writable.clear();
        }
        narrowed
    }
}

impl Hook {
    pub fn matches(&self, tool: &str) -> bool {
        self.tools.is_empty() || self.tools.iter().any(|t| t == tool)
    }

    /// How long it may run.
    fn timeout(&self) -> Duration {
        let secs = self.timeout_secs.unwrap_or(DEFAULT_TIMEOUT.as_secs());
        match self.bounds {
            Some(_) => Duration::from_secs(secs.min(MAX_PLUGIN_SECS)),
            None => Duration::from_secs(secs),
        }
    }

    /// How notes name it.
    fn label(&self) -> String {
        match &self.bounds {
            Some(bounds) => format!("{} (plugin {})", self.command, bounds.plugin),
            None => self.command.clone(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HookFile {
    #[serde(default)]
    hooks: Vec<Hook>,
}

/// The hooks listed in `folder`'s `hooks.json`; none when it has no such
/// file, and why when the file cannot be read or is not valid.
pub fn load(folder: &Path) -> Result<Vec<Hook>, String> {
    let path = folder.join(FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    let file: HookFile =
        serde_json::from_str(&text).map_err(|e| format!("{} is not valid: {e}", path.display()))?;
    if let Some(n) = file.hooks.iter().position(|h| h.command.trim().is_empty()) {
        return Err(format!(
            "{} is not valid: hook {} has no command",
            path.display(),
            n + 1
        ));
    }
    Ok(file.hooks)
}

/// Where a session's hooks run: the same sandbox, policy and folder as its
/// commands.
#[derive(Clone)]
pub struct Runner {
    pub sandbox: Sandbox,
    pub policy: Policy,
    pub root: PathBuf,
    pub stop: watch::Receiver<bool>,
}

/// The hooks of one tool call, and what they had to say about it.
pub struct HookRun {
    folder: PathBuf,
    hooks: Vec<Hook>,
    runner: Option<Runner>,
    tool: String,
    input: Value,
    file: Option<String>,
    notes: Vec<String>,
}

impl HookRun {
    /// A call with no hooks.
    pub fn none() -> Self {
        Self {
            folder: PathBuf::new(),
            hooks: Vec::new(),
            runner: None,
            tool: String::new(),
            input: Value::Null,
            file: None,
            notes: Vec::new(),
        }
    }

    /// The hooks in `folder` for a call of `tool` with `input`, then the
    /// plugins' `extra` hooks; `file` is the absolute path a `write` or
    /// `edit` changes. A `hooks.json` that cannot be read runs none of the
    /// folder's hooks and leaves a note.
    pub fn load(
        folder: Option<&Path>,
        extra: Vec<Hook>,
        runner: Runner,
        tool: &str,
        input: &Value,
        file: Option<String>,
    ) -> Self {
        let (mut hooks, notes) = match folder.map(load).unwrap_or(Ok(Vec::new())) {
            Ok(hooks) => (
                hooks
                    .into_iter()
                    .filter(|h| h.matches(tool))
                    .collect::<Vec<_>>(),
                vec![],
            ),
            Err(reason) => (Vec::new(), vec![format!("No hooks ran: {reason}")]),
        };
        hooks.extend(extra.into_iter().filter(|h| h.matches(tool)));
        Self {
            folder: folder.map(Path::to_path_buf).unwrap_or_default(),
            hooks,
            runner: Some(runner),
            tool: tool.to_string(),
            input: input.clone(),
            file,
            notes,
        }
    }

    /// True when a hook runs after this call.
    pub fn has_after(&self) -> bool {
        self.hooks.iter().any(|h| h.when == When::After)
    }

    /// Runs the hooks before the call, in order. Returns why the call is
    /// stopped when one blocks it.
    pub async fn before(&mut self) -> Option<String> {
        for hook in self.of(When::Before) {
            let Some(outcome) = self.run(&hook, When::Before, None).await else {
                continue;
            };
            if outcome.exit_code == Some(BLOCK_EXIT_CODE) {
                let said = body(&outcome.output);
                let reason = if said.is_empty() {
                    "it gave no reason".to_string()
                } else {
                    clip(said)
                };
                return Some(format!(
                    "The hook `{}` blocked this {} call before it ran: {reason}",
                    hook.label(),
                    self.tool
                ));
            }
            self.check(&hook, When::Before, &outcome);
        }
        None
    }

    /// Runs the hooks after the call, in order; `failed` tells them whether
    /// the call failed.
    pub async fn after(&mut self, failed: bool) {
        for hook in self.of(When::After) {
            if let Some(outcome) = self.run(&hook, When::After, Some(failed)).await {
                self.check(&hook, When::After, &outcome);
            }
        }
    }

    /// Runs the hooks after the call and adds every note to its result.
    pub async fn finish(&mut self, mut outcome: ToolOutcome) -> ToolOutcome {
        self.after(outcome.is_error).await;
        outcome.output.push_str(&self.take_notes());
        outcome
    }

    /// Adds a note for the agent to the call's result.
    pub fn note(&mut self, text: impl Into<String>) {
        self.notes.push(text.into());
    }

    /// The notes so far, as text to add to the call's result; empty when
    /// there are none.
    pub fn take_notes(&mut self) -> String {
        if self.notes.is_empty() {
            return String::new();
        }
        let mut text = String::from("\n\nHooks:");
        for note in self.notes.drain(..) {
            text.push_str("\n- ");
            text.push_str(&note);
        }
        text
    }

    fn of(&self, when: When) -> Vec<Hook> {
        self.hooks
            .iter()
            .filter(|h| h.when == when)
            .cloned()
            .collect()
    }

    /// Notes a hook that did not succeed.
    fn check(&mut self, hook: &Hook, when: When, outcome: &ShellOutcome) {
        let name = &hook.label();
        let tool = &self.tool;
        let at = when.as_str();
        if outcome.is_error {
            self.note(format!(
                "The hook `{name}` ({at} {tool}) could not run: {}",
                clip(outcome.output.trim())
            ));
        } else if outcome.interrupted {
            if !self.runner.as_ref().is_some_and(|r| *r.stop.borrow()) {
                let secs = hook.timeout().as_secs();
                self.note(format!(
                    "The hook `{name}` ({at} {tool}) did not finish within {secs} s and was stopped."
                ));
            }
        } else if outcome.exit_code != Some(0) {
            let code = outcome
                .exit_code
                .map_or("unknown".to_string(), |c| c.to_string());
            let said = body(&outcome.output);
            let mut note = format!("The hook `{name}` ({at} {tool}) failed with exit code {code}");
            if !said.is_empty() {
                note.push_str(": ");
                note.push_str(&clip(said));
            }
            self.note(note);
        }
    }

    /// Runs one hook, stopping it when it runs out of time or the turn is
    /// stopped. `None` when there is nowhere to run it.
    async fn run(&self, hook: &Hook, when: When, failed: Option<bool>) -> Option<ShellOutcome> {
        let runner = self.runner.as_ref()?;
        let line = self.command_line(hook, when, failed);
        let timeout = hook.timeout();
        let policy = match &hook.bounds {
            Some(bounds) => bounds.narrow(&runner.policy),
            None => runner.policy.clone(),
        };
        let (tx, rx) = watch::channel(false);
        let mut turn = runner.stop.clone();
        let guard = tokio::spawn(async move {
            tokio::select! {
                _ = tokio::time::sleep(timeout) => {}
                Ok(_) = turn.wait_for(|stop| *stop) => {}
            }
            let _ = tx.send(true);
            // Keep the channel open until the hook has been stopped.
            std::future::pending::<()>().await;
        });
        let outcome =
            shell::run_in(&runner.sandbox, &policy, &runner.root, &line, |_| {}, rx).await;
        guard.abort();
        Some(outcome)
    }

    /// The shell command that runs `hook`, with the call in its environment.
    fn command_line(&self, hook: &Hook, when: When, failed: Option<bool>) -> String {
        let folder = hook.bounds.as_ref().map_or(&self.folder, |b| &b.dir);
        let mut vars = vec![
            ("INGENIOUS_HOOK", when.as_str().to_string()),
            ("INGENIOUS_HOOKS_DIR", folder.to_string_lossy().into_owned()),
            ("INGENIOUS_TOOL_NAME", self.tool.clone()),
            ("INGENIOUS_TOOL_INPUT", self.input.to_string()),
        ];
        if let Some(file) = &self.file {
            vars.push(("INGENIOUS_FILE", file.clone()));
        }
        if let Some(failed) = failed {
            vars.push(("INGENIOUS_TOOL_FAILED", u8::from(failed).to_string()));
        }
        let mut line = String::from("export");
        for (name, value) in vars {
            line.push_str(&format!(" {name}={}", quote(&value)));
        }
        line.push('\n');
        line.push_str(&resolve(folder, hook.command.trim()));
        line
    }
}

/// `command` with a program given as `./` or `../` found in `folder`.
fn resolve(folder: &Path, command: &str) -> String {
    if command.starts_with("./") || command.starts_with("../") {
        format!("{}/{command}", quote(&folder.to_string_lossy()))
    } else {
        command.to_string()
    }
}

/// What a command printed, without the exit code line the shell adds.
fn body(output: &str) -> &str {
    let output = output.trim_end();
    match output.rsplit_once('\n') {
        Some((rest, last)) if last.starts_with("Exit code:") => rest.trim(),
        None if output.starts_with("Exit code:") => "",
        _ => output.trim(),
    }
}

fn clip(text: &str) -> String {
    if text.chars().count() <= MAX_NOTE_CHARS {
        return text.to_string();
    }
    let kept: String = text.chars().take(MAX_NOTE_CHARS).collect();
    format!("{kept}…")
}

/// `text` as one shell word.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ig-hooks-unit-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_folder_without_a_hooks_file_has_no_hooks() {
        let dir = folder("none");
        assert!(load(&dir).unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hooks_are_read_and_match_their_tools() {
        let dir = folder("read");
        std::fs::write(
            dir.join(FILE),
            r#"{"hooks":[{"when":"after","tools":["edit"],"command":"fmt"},{"when":"before","command":"x","timeout_secs":5}]}"#,
        )
        .unwrap();
        let hooks = load(&dir).unwrap();
        assert_eq!(hooks.len(), 2);
        assert!(hooks[0].matches("edit") && !hooks[0].matches("bash"));
        assert!(hooks[1].matches("bash"), "no tools means every tool");
        assert_eq!(hooks[1].timeout_secs, Some(5));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_invalid_hooks_file_says_why() {
        let dir = folder("invalid");
        std::fs::write(
            dir.join(FILE),
            r#"{"hooks":[{"when":"during","command":"x"}]}"#,
        )
        .unwrap();
        assert!(load(&dir).unwrap_err().contains("is not valid"));
        std::fs::write(
            dir.join(FILE),
            r#"{"hooks":[{"when":"after","command":" "}]}"#,
        )
        .unwrap();
        assert!(load(&dir).unwrap_err().contains("hook 1 has no command"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_command_line_exports_the_call_and_finds_scripts_in_the_hooks_folder() {
        let run = HookRun {
            folder: PathBuf::from("/h"),
            hooks: Vec::new(),
            runner: None,
            tool: "edit".into(),
            input: json!({ "file_path": "it's.txt" }),
            file: Some("/p/it's.txt".into()),
            notes: Vec::new(),
        };
        let hook = Hook {
            when: When::After,
            tools: vec![],
            command: "./fmt.sh \"$INGENIOUS_FILE\"".into(),
            timeout_secs: None,
            bounds: None,
        };
        assert_eq!(
            run.command_line(&hook, When::After, Some(false)),
            "export INGENIOUS_HOOK='after' INGENIOUS_HOOKS_DIR='/h' INGENIOUS_TOOL_NAME='edit' \
             INGENIOUS_TOOL_INPUT='{\"file_path\":\"it'\\''s.txt\"}' \
             INGENIOUS_FILE='/p/it'\\''s.txt' INGENIOUS_TOOL_FAILED='0'\n'/h'/./fmt.sh \"$INGENIOUS_FILE\""
        );
    }

    #[test]
    fn the_exit_code_line_is_not_part_of_what_a_hook_said() {
        assert_eq!(body("no rm here\nExit code: 2"), "no rm here");
        assert_eq!(body("\nExit code: 2"), "");
        assert_eq!(body("Exit code: 0"), "");
    }

    #[test]
    fn a_plugin_s_hook_is_bounded_in_time_and_by_its_permissions() {
        let policy = Policy {
            writable: vec![PathBuf::from("/project")],
            network: true,
            read_only: Vec::new(),
            docker: None,
        };
        let bounds = Bounds {
            plugin: "notes".into(),
            dir: PathBuf::from("/plugins/notes"),
            network: false,
            write: false,
        };
        let narrowed = bounds.narrow(&policy);
        assert!(!narrowed.network);
        assert!(narrowed.writable.is_empty());
        let open = Bounds {
            network: true,
            write: true,
            ..bounds.clone()
        };
        assert_eq!(open.narrow(&policy), policy);
        let offline = Policy {
            network: false,
            ..policy.clone()
        };
        assert!(
            !open.narrow(&offline).network,
            "never more than the session"
        );

        let hook = Hook {
            when: When::Before,
            tools: vec![],
            command: "'lint'".into(),
            timeout_secs: Some(600),
            bounds: Some(bounds),
        };
        assert_eq!(hook.timeout(), Duration::from_secs(MAX_PLUGIN_SECS));
        assert_eq!(hook.label(), "'lint' (plugin notes)");

        let run = HookRun {
            folder: PathBuf::from("/h"),
            hooks: Vec::new(),
            runner: None,
            tool: "edit".into(),
            input: json!({}),
            file: None,
            notes: Vec::new(),
        };
        let line = run.command_line(&hook, When::Before, None);
        assert!(
            line.contains("INGENIOUS_HOOKS_DIR='/plugins/notes'"),
            "{line}"
        );
    }
}
