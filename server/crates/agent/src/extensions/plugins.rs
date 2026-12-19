//! Plugins (PRD §6.2 Plugin architecture; ADR 0020): folders in the
//! plugins folder, each with a `plugin.json` manifest that declares the
//! tools and model providers it adds. A plugin's tool is a program in its
//! folder that the agent runs like a shell command: in the project folder,
//! inside the session's sandbox, with the call's arguments as JSON in
//! `INGENIOUS_TOOL_INPUT`. A plugin's model provider is a program that
//! answers one model request at a time (see [`super::provider`]).
//!
//! ```json
//! {
//!   "name": "Word count",
//!   "description": "Counts words",
//!   "tools": [{
//!     "name": "count",
//!     "description": "Count the words in a file",
//!     "input_schema": { "type": "object", "properties": { "path": { "type": "string" } } },
//!     "command": ["./count.sh"]
//!   }],
//!   "providers": [{
//!     "id": "local",
//!     "name": "Local models",
//!     "command": ["python3", "./serve.py"],
//!     "models": [{ "id": "small", "name": "Small" }]
//!   }],
//!   "hooks": [{
//!     "when": "after",
//!     "tools": ["edit"],
//!     "command": ["./check.sh"],
//!     "timeout_secs": 10
//!   }]
//! }
//! ```
//!
//! A plugin can also carry the package manifest every Ingenious package
//! has, `ingenious.package.json` (#525): its name and description then
//! come from there, its capabilities must include `tool` for tools and
//! hooks and `provider` for providers, and its `permissions` bound what
//! its hooks may do. A hook runs like one in `hooks.json`, but with the
//! network only when the plugin declares `network`, writing only when it
//! declares `fs.write`, and for at most [`hooks::MAX_PLUGIN_SECS`]
//! seconds. A plugin installed as a package from a catalogue always has
//! one; a plugin copied into the plugins folder by hand may go without,
//! and its hooks then run offline and read-only.

use std::path::{Path, PathBuf};

use crate::hooks::{self, When};
use api_types::ReasoningEffort;
use serde::Deserialize;
use serde_json::Value;

/// The manifest every plugin folder holds.
pub const MANIFEST: &str = "plugin.json";
/// The prefix of every tool a plugin adds.
pub const PREFIX: &str = "plugin__";
/// The package manifest a plugin may carry (#525).
pub const PACKAGE_MANIFEST: &str = packages::MANIFEST_FILE;
/// How long a plugin's hook runs when it sets no `timeout_secs`.
pub const DEFAULT_HOOK_SECS: u64 = 10;

/// A plugin as its manifest declares it.
#[derive(Debug, Clone, PartialEq)]
pub struct Plugin {
    /// The plugin's folder name; it names its tools (`plugin__<id>__<tool>`).
    pub id: String,
    pub name: String,
    pub description: String,
    pub dir: PathBuf,
    pub tools: Vec<PluginTool>,
    pub providers: Vec<PluginProvider>,
    /// The hooks it runs around tool calls.
    pub hooks: Vec<PluginHook>,
    /// What its package manifest says it may do; empty without one.
    pub permissions: Vec<String>,
    /// Its package id and version, when it carries a package manifest.
    pub package: Option<(String, String)>,
}

/// A hook a plugin runs around tool calls (#525).
#[derive(Debug, Clone, PartialEq)]
pub struct PluginHook {
    pub when: When,
    /// The tools it runs for, by name; empty runs it for every tool.
    pub tools: Vec<String>,
    /// The program and its arguments, as for a tool.
    pub command: Vec<String>,
    /// How long it may run, at most [`hooks::MAX_PLUGIN_SECS`].
    pub timeout_secs: u64,
}

impl Plugin {
    /// Its hooks as the hook runner takes them, bounded by its permissions.
    pub fn runner_hooks(&self) -> Vec<hooks::Hook> {
        let bounds = hooks::Bounds {
            plugin: self.id.clone(),
            dir: self.dir.clone(),
            network: self.permissions.iter().any(|p| p == "network"),
            write: self.permissions.iter().any(|p| p == "fs.write"),
        };
        self.hooks
            .iter()
            .map(|hook| hooks::Hook {
                when: hook.when,
                tools: hook.tools.clone(),
                command: resolve(&self.dir, &hook.command)
                    .iter()
                    .map(|word| quote(word))
                    .collect::<Vec<_>>()
                    .join(" "),
                timeout_secs: Some(hook.timeout_secs),
                bounds: Some(bounds.clone()),
            })
            .collect()
    }
}

/// A tool a plugin adds.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    /// The program and its arguments; a program starting with `./` or
    /// `../` is in the plugin's folder.
    pub command: Vec<String>,
}

/// A model provider a plugin adds.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginProvider {
    /// Its id within the plugin.
    pub id: String,
    pub name: String,
    /// The program that answers a request, and its arguments.
    pub command: Vec<String>,
    /// The models offered, the default first.
    pub models: Vec<PluginModel>,
}

/// A model a plugin's provider offers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginModel {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    /// The efforts the model accepts; none when it has no effort setting.
    #[serde(default)]
    pub efforts: Vec<ReasoningEffort>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    tools: Vec<ToolManifest>,
    #[serde(default)]
    providers: Vec<ProviderManifest>,
    #[serde(default)]
    hooks: Vec<HookManifest>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HookManifest {
    when: When,
    #[serde(default)]
    tools: Vec<String>,
    command: Vec<String>,
    #[serde(default)]
    timeout_secs: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProviderManifest {
    id: String,
    #[serde(default)]
    name: Option<String>,
    command: Vec<String>,
    models: Vec<PluginModel>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolManifest {
    name: String,
    description: String,
    #[serde(default)]
    input_schema: Option<Value>,
    command: Vec<String>,
}

/// One folder found in the plugins folder, loaded or not.
#[derive(Debug, Clone)]
pub struct Found {
    pub id: String,
    pub dir: PathBuf,
    pub loaded: Result<Plugin, String>,
    /// It may not run at all, such as a package that failed its integrity
    /// check, so no earlier version of it is kept in use either.
    pub refused: bool,
}

/// Every plugin folder in `folder`, by name. A missing folder holds none.
pub fn load_folder(folder: &Path) -> Vec<Found> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<Found> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.to_string();
            (!id.starts_with('.')).then(|| {
                let dir = entry.path();
                Found {
                    loaded: load(&id, &dir),
                    id,
                    dir,
                    refused: false,
                }
            })
        })
        .collect();
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found
}

/// The plugins installed as packages, each in its own folder, under the
/// id [`package_plugin_id`] gives it; `problem` is why one may not load,
/// such as a failed integrity check.
pub fn load_packages(dirs: &[(String, PathBuf, Option<String>)]) -> Vec<Found> {
    dirs.iter()
        .map(|(package, dir, problem)| {
            let id = package_plugin_id(package);
            Found {
                loaded: match problem {
                    Some(problem) => Err(problem.clone()),
                    None => load(&id, dir),
                },
                id,
                dir: dir.clone(),
                refused: problem.is_some(),
            }
        })
        .collect()
}

/// The plugin id of package `package`: its id with every character that
/// cannot be in a tool name made a `-`, kept within 40 characters.
pub fn package_plugin_id(package: &str) -> String {
    package
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .take(40)
        .collect()
}

fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 40
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The plugin in `dir`, or why it cannot be loaded.
pub fn load(id: &str, dir: &Path) -> Result<Plugin, String> {
    if !is_name(id) {
        return Err(format!(
            "the folder name {id:?} must be letters, digits, - and _ only"
        ));
    }
    let text = std::fs::read_to_string(dir.join(MANIFEST))
        .map_err(|err| format!("cannot read {MANIFEST}: {err}"))?;
    let manifest: Manifest =
        serde_json::from_str(&text).map_err(|err| format!("{MANIFEST} is not valid: {err}"))?;
    let package = package_manifest(dir)?;
    if let Some(package) = &package {
        let has = |capability: &str| package.capabilities.iter().any(|c| c == capability);
        if (!manifest.tools.is_empty() || !manifest.hooks.is_empty()) && !has("tool") {
            return Err(format!(
                "{PACKAGE_MANIFEST} must list the capability \"tool\" for the plugin's tools and hooks"
            ));
        }
        if !manifest.providers.is_empty() && !has("provider") {
            return Err(format!(
                "{PACKAGE_MANIFEST} must list the capability \"provider\" for the plugin's providers"
            ));
        }
    }
    let mut tools: Vec<PluginTool> = Vec::new();
    for tool in manifest.tools {
        if !is_name(&tool.name) {
            return Err(format!(
                "the tool name {:?} must be letters, digits, - and _ only",
                tool.name
            ));
        }
        if tools.iter().any(|t| t.name == tool.name) {
            return Err(format!("the tool {} is declared twice", tool.name));
        }
        if tool.command.first().is_none_or(|p| p.trim().is_empty()) {
            return Err(format!("the tool {} has no command", tool.name));
        }
        let input_schema = tool
            .input_schema
            .unwrap_or_else(|| serde_json::json!({ "type": "object", "properties": {} }));
        if input_schema["type"] != "object" {
            return Err(format!(
                "the input_schema of {} must be a JSON Schema of type object",
                tool.name
            ));
        }
        tools.push(PluginTool {
            name: tool.name,
            description: tool.description,
            input_schema,
            command: tool.command,
        });
    }
    let mut providers: Vec<PluginProvider> = Vec::new();
    for provider in manifest.providers {
        if !is_name(&provider.id) {
            return Err(format!(
                "the provider id {:?} must be letters, digits, - and _ only",
                provider.id
            ));
        }
        if providers.iter().any(|p| p.id == provider.id) {
            return Err(format!("the provider {} is declared twice", provider.id));
        }
        if provider.command.first().is_none_or(|p| p.trim().is_empty()) {
            return Err(format!("the provider {} has no command", provider.id));
        }
        if provider.models.is_empty() {
            return Err(format!("the provider {} offers no models", provider.id));
        }
        let mut models: Vec<PluginModel> = Vec::new();
        for model in provider.models {
            if model.id.trim().is_empty() {
                return Err(format!("a model of {} has no id", provider.id));
            }
            if models.iter().any(|m| m.id == model.id) {
                return Err(format!(
                    "the model {} of {} is declared twice",
                    model.id, provider.id
                ));
            }
            models.push(model);
        }
        providers.push(PluginProvider {
            name: provider
                .name
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| provider.id.clone()),
            id: provider.id,
            command: provider.command,
            models,
        });
    }
    let mut plugin_hooks: Vec<PluginHook> = Vec::new();
    for (n, hook) in manifest.hooks.into_iter().enumerate() {
        let n = n + 1;
        if hook.command.first().is_none_or(|p| p.trim().is_empty()) {
            return Err(format!("hook {n} has no command"));
        }
        let timeout_secs = hook.timeout_secs.unwrap_or(DEFAULT_HOOK_SECS);
        if timeout_secs == 0 || timeout_secs > hooks::MAX_PLUGIN_SECS {
            return Err(format!(
                "hook {n} must run for 1 to {} seconds, not {timeout_secs}",
                hooks::MAX_PLUGIN_SECS
            ));
        }
        plugin_hooks.push(PluginHook {
            when: hook.when,
            tools: hook.tools,
            command: hook.command,
            timeout_secs,
        });
    }
    let named = manifest.name.filter(|n| !n.trim().is_empty());
    let (name, description, permissions, package) = match package {
        Some(p) => (
            named.unwrap_or(p.name),
            if manifest.description.trim().is_empty() {
                p.description
            } else {
                manifest.description
            },
            p.permissions,
            Some((p.id, p.version.to_string())),
        ),
        None => (
            named.unwrap_or_else(|| id.to_string()),
            manifest.description,
            Vec::new(),
            None,
        ),
    };
    Ok(Plugin {
        id: id.to_string(),
        name,
        description,
        dir: dir.to_path_buf(),
        tools,
        providers,
        hooks: plugin_hooks,
        permissions,
        package,
    })
}

/// The package manifest in `dir`, if it has one.
fn package_manifest(dir: &Path) -> Result<Option<packages::Manifest>, String> {
    let path = dir.join(PACKAGE_MANIFEST);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("cannot read {PACKAGE_MANIFEST}: {err}")),
    };
    packages::parse_manifest(&text)
        .map(Some)
        .map_err(|err| err.to_string())
}

/// `command` with a program in the plugin's folder made absolute.
pub fn resolve(dir: &Path, command: &[String]) -> Vec<String> {
    let mut argv = command.to_vec();
    if let Some(program) = argv.first_mut() {
        if program.starts_with("./") || program.starts_with("../") {
            *program = dir.join(&*program).to_string_lossy().into_owned();
        }
    }
    argv
}

/// The shell command that runs a plugin tool: its program with the
/// plugin's folder and the call's arguments in the environment.
pub fn command_line(dir: &Path, command: &[String], input: &Value) -> String {
    let mut line = format!(
        "INGENIOUS_PLUGIN_DIR={} INGENIOUS_TOOL_INPUT={}",
        quote(&dir.to_string_lossy()),
        quote(&input.to_string())
    );
    for arg in resolve(dir, command) {
        line.push(' ');
        line.push_str(&quote(&arg));
    }
    line
}

/// `text` as one shell word.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_command_line_quotes_every_word_and_finds_the_program_in_the_plugin() {
        let line = command_line(
            Path::new("/p/count"),
            &["./run.sh".into(), "it's".into()],
            &json!({ "a": "b'c" }),
        );
        assert_eq!(
            line,
            r#"INGENIOUS_PLUGIN_DIR='/p/count' INGENIOUS_TOOL_INPUT='{"a":"b'\''c"}' '/p/count/./run.sh' 'it'\''s'"#
        );
        assert_eq!(
            resolve(Path::new("/p"), &["python3".into()]),
            ["python3".to_string()]
        );
    }

    fn plugin_dir(name: &str, plugin: Value, package: Option<Value>) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ingenious-plugin-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MANIFEST), plugin.to_string()).unwrap();
        if let Some(package) = package {
            std::fs::write(dir.join(PACKAGE_MANIFEST), package.to_string()).unwrap();
        }
        dir
    }

    fn package(capabilities: &[&str], permissions: &[&str]) -> Value {
        json!({
            "name": "@acme/notes",
            "id": "dev.acme.notes",
            "version": "1.2.0",
            "description": "Notes from the package",
            "author": "Acme",
            "license": "MIT",
            "capabilities": capabilities,
            "permissions": permissions,
            "dependencies": {},
            "entrypoints": { "plugin": "plugin.json" },
            "compatibility": { "ingenious": ">=2.0.0" },
            "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
        })
    }

    fn hooked() -> Value {
        json!({
            "tools": [{ "name": "add", "description": "Add a note", "command": ["./add.sh"] }],
            "hooks": [
                { "when": "after", "tools": ["edit"], "command": ["./check.sh", "it's"] },
                { "when": "before", "command": ["lint"], "timeout_secs": 30 }
            ]
        })
    }

    #[test]
    fn a_plugin_takes_its_name_and_permissions_from_its_package_manifest() {
        let dir = plugin_dir(
            "package",
            hooked(),
            Some(package(&["tool"], &["fs.read", "network"])),
        );
        let plugin = load("notes", &dir).unwrap();
        assert_eq!(plugin.name, "@acme/notes");
        assert_eq!(plugin.description, "Notes from the package");
        assert_eq!(plugin.permissions, ["fs.read", "network"]);
        assert_eq!(
            plugin.package,
            Some(("dev.acme.notes".to_string(), "1.2.0".to_string()))
        );
        assert_eq!(plugin.hooks[0].timeout_secs, DEFAULT_HOOK_SECS);
        assert_eq!(plugin.hooks[1].timeout_secs, 30);

        let hooks = plugin.runner_hooks();
        let bounds = hooks[0].bounds.clone().unwrap();
        assert!(bounds.network);
        assert!(!bounds.write);
        assert_eq!(bounds.dir, dir);
        assert_eq!(
            hooks[0].command,
            format!("'{}/./check.sh' 'it'\\''s'", dir.display())
        );
        assert_eq!(hooks[1].command, "'lint'");
    }

    #[test]
    fn a_package_manifest_must_declare_what_the_plugin_adds() {
        let dir = plugin_dir("capability", hooked(), Some(package(&["ui"], &[])));
        let err = load("notes", &dir).unwrap_err();
        assert!(err.contains("capability \"tool\""), "{err}");

        let dir = plugin_dir("broken", hooked(), Some(json!({ "name": "@acme/notes" })));
        let err = load("notes", &dir).unwrap_err();
        assert!(err.contains("ingenious.package.json is invalid"), "{err}");
    }

    #[test]
    fn a_hook_runs_for_a_bounded_time_and_needs_a_command() {
        let long = json!({ "hooks": [{ "when": "after", "command": ["x"], "timeout_secs": 31 }] });
        let err = load("notes", &plugin_dir("long", long, None)).unwrap_err();
        assert_eq!(err, "hook 1 must run for 1 to 30 seconds, not 31");
        let empty = json!({ "hooks": [{ "when": "after", "command": [] }] });
        let err = load("notes", &plugin_dir("empty", empty, None)).unwrap_err();
        assert_eq!(err, "hook 1 has no command");
    }

    #[test]
    fn a_plugin_without_a_package_manifest_gets_no_permissions() {
        let plugin = load("notes", &plugin_dir("bare", hooked(), None)).unwrap();
        assert!(plugin.permissions.is_empty());
        assert_eq!(plugin.package, None);
        let bounds = plugin.runner_hooks()[0].bounds.clone().unwrap();
        assert!(!bounds.network && !bounds.write);
    }

    #[test]
    fn a_package_s_id_becomes_a_plugin_id() {
        assert_eq!(package_plugin_id("dev.acme.notes"), "dev-acme-notes");
        let found = load_packages(&[(
            "dev.acme.gone".into(),
            PathBuf::from("/nowhere"),
            Some("integrity check failed".into()),
        )]);
        assert_eq!(found[0].id, "dev-acme-gone");
        assert_eq!(found[0].loaded, Err("integrity check failed".into()));
        assert!(found[0].refused);
    }
}
