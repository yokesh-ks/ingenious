//! Plugins (PRD §6.2 Plugin architecture; ADR 0020): folders in the
//! plugins folder, each with a `plugin.json` manifest that declares the
//! tools it adds. A plugin's tool is a program in its folder that the agent
//! runs like a shell command: in the project folder, inside the session's
//! sandbox, with the call's arguments as JSON in `INGENIOUS_TOOL_INPUT`.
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
//!   }]
//! }
//! ```

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

/// The manifest every plugin folder holds.
pub const MANIFEST: &str = "plugin.json";
/// The prefix of every tool a plugin adds.
pub const PREFIX: &str = "plugin__";

/// A plugin as its manifest declares it.
#[derive(Debug, Clone, PartialEq)]
pub struct Plugin {
    /// The plugin's folder name; it names its tools (`plugin__<id>__<tool>`).
    pub id: String,
    pub name: String,
    pub description: String,
    pub dir: PathBuf,
    pub tools: Vec<PluginTool>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    tools: Vec<ToolManifest>,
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
                }
            })
        })
        .collect();
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found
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
    Ok(Plugin {
        id: id.to_string(),
        name: manifest
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| id.to_string()),
        description: manifest.description,
        dir: dir.to_path_buf(),
        tools,
    })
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
}
