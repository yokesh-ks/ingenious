//! Agents a project defines (PRD §6.2 Plugin architecture): each is a
//! Markdown file in the project's `.agents/agents/` whose frontmatter gives
//! its `name`, a `description` and, optionally, the `tools` it may use, and
//! whose body holds its instructions. The file lives in the repository, so
//! the agent travels with it.
//!
//! ```markdown
//! ---
//! name: reviewer
//! description: Reviews changes without editing files
//! tools: read, glob, grep
//! ---
//! Review the change the user names. Report findings by priority.
//! ```
//!
//! `tools` is a comma-separated list, a `[a, b]` list or a block list of
//! `- name` lines; without it the agent uses every tool the session has.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::skills;

/// A project's agents folder, relative to its root.
pub const PROJECT_FOLDER: &str = ".agents/agents";

/// An agent read from a project's agents folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDef {
    pub name: String,
    pub description: String,
    /// The tools it may use; `None` for every tool the session has.
    pub tools: Option<Vec<String>>,
    pub instructions: String,
    /// Its file, relative to the project folder.
    pub path: String,
}

/// What a project's agents folder holds: the agents that could be read,
/// by name, and the files that could not, with why.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    pub agents: Vec<AgentDef>,
    /// `(file relative to the project, error)`, by file.
    pub problems: Vec<(String, String)>,
}

impl AgentDef {
    /// The part of the system prompt that makes the session act as this
    /// agent.
    pub fn system_prompt(&self) -> String {
        format!(
            "In this session you act as the project's {name} agent, defined in {path}. \
             Follow its instructions.\n\n<agent name=\"{name}\" path=\"{path}\">\n{text}\n</agent>",
            name = self.name,
            path = self.path,
            text = self.instructions,
        )
    }

    /// The tools this agent names that are not in `available`, in the
    /// order the agent names them.
    pub fn missing_tools(&self, available: &[&str]) -> Vec<String> {
        self.tools
            .iter()
            .flatten()
            .filter(|name| !available.contains(&name.as_str()))
            .cloned()
            .collect()
    }

    /// Why a session whose tools are `available` cannot use this agent, or
    /// `None` when it can.
    pub fn refusal(&self, available: &[&str]) -> Option<String> {
        let missing = self.missing_tools(available);
        if missing.is_empty() {
            return None;
        }
        let (noun, verb) = if missing.len() == 1 {
            ("tool", "it")
        } else {
            ("tools", "them")
        };
        Some(format!(
            "The {name} agent cannot run in this session: it names the {noun} {list}, which \
             this session does not have. Remove {verb} from {path}, or connect what \
             provides {verb}, then choose the agent again.",
            name = self.name,
            list = missing.join(", "),
            path = self.path,
        ))
    }
}

/// The agents in `project`'s agents folder. Only `.md` files directly in
/// the folder count; each one that cannot be read as an agent is listed
/// in `problems`.
pub fn scan(project: &Path) -> Scan {
    let folder = project.join(PROJECT_FOLDER);
    let Ok(entries) = fs::read_dir(&folder) else {
        return Scan::default();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    files.sort();
    let mut scan = Scan::default();
    for file in files {
        let rel = format!(
            "{PROJECT_FOLDER}/{}",
            file.file_name().unwrap_or_default().to_string_lossy()
        );
        let read = fs::read_to_string(&file).map_err(|e| format!("cannot read the file: {e}"));
        match read.and_then(|text| parse(&rel, &text)) {
            Ok(agent) => scan.agents.push(agent),
            Err(err) => {
                tracing::warn!(path = %file.display(), %err, "skipping broken agent");
                scan.problems.push((rel, err));
            }
        }
    }
    scan.agents.sort_by(|a, b| a.name.cmp(&b.name));
    scan
}

/// The agent named `name` in `project`, or why there is none.
pub fn find(project: &Path, name: &str) -> Result<AgentDef, String> {
    let scan = scan(project);
    if let Some(agent) = scan.agents.into_iter().find(|a| a.name == name) {
        return Ok(agent);
    }
    let file = format!("{PROJECT_FOLDER}/{name}.md");
    match scan.problems.into_iter().find(|(path, _)| *path == file) {
        Some((path, err)) => Err(format!("The {name} agent in {path} is broken: {err}")),
        None => Err(format!("This project has no agent named {name}.")),
    }
}

/// Reads the agent file at `rel` (relative to the project) from `text`.
pub fn parse(rel: &str, text: &str) -> Result<AgentDef, String> {
    let fields =
        skills::frontmatter(text).ok_or("the file has no frontmatter between --- lines")?;
    let get = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.trim().to_string())
    };
    let name = get("name")
        .filter(|v| !v.is_empty())
        .ok_or("the frontmatter has no name")?;
    if !skills::valid_name(&name) {
        return Err(format!(
            "the name {name:?} must be lowercase letters, digits and hyphens, at most 64"
        ));
    }
    let stem = Path::new(rel)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if stem != name {
        return Err(format!(
            "the name {name} does not match the file name; name the file {name}.md"
        ));
    }
    let description = get("description")
        .filter(|v| !v.is_empty())
        .ok_or("the frontmatter has no description")?;
    let tools = match get("tools") {
        None => None,
        Some(value) => Some(tool_list(&value, text)?),
    };
    let instructions = skills::body(text).trim().to_string();
    if instructions.is_empty() {
        return Err("the file has no instructions after its frontmatter".into());
    }
    Ok(AgentDef {
        name,
        description,
        tools,
        instructions,
        path: rel.to_string(),
    })
}

/// The tool names `tools: value` gives: a comma-separated or `[a, b]`
/// list, or, when `value` is empty, the `- name` lines under `tools:` in
/// `text`'s frontmatter.
fn tool_list(value: &str, text: &str) -> Result<Vec<String>, String> {
    let items: Vec<String> = if value.is_empty() {
        block_list(text, "tools")
    } else {
        let inner = value
            .strip_prefix('[')
            .and_then(|v| v.strip_suffix(']'))
            .unwrap_or(value);
        inner.split(',').map(unquote).collect()
    };
    let mut names = Vec::new();
    for item in items {
        if item.is_empty() {
            continue;
        }
        if !item
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(format!("{item:?} in tools is not a tool name"));
        }
        if !names.contains(&item) {
            names.push(item);
        }
    }
    Ok(names)
}

/// The `- item` lines that follow `key:` in `text`'s frontmatter.
fn block_list(text: &str, key: &str) -> Vec<String> {
    let mut lines = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .lines()
        .skip(1)
        .take_while(|line| line.trim_end() != "---");
    let opener = format!("{key}:");
    if !lines.any(|line| line.trim_end() == opener) {
        return Vec::new();
    }
    lines
        .map_while(|line| line.trim_start().strip_prefix('-'))
        .map(unquote)
        .collect()
}

fn unquote(item: &str) -> String {
    let item = item.trim();
    item.strip_prefix('"')
        .and_then(|i| i.strip_suffix('"'))
        .or_else(|| item.strip_prefix('\'').and_then(|i| i.strip_suffix('\'')))
        .unwrap_or(item)
        .trim()
        .to_string()
}

impl From<&AgentDef> for api_types::ProjectAgent {
    fn from(agent: &AgentDef) -> Self {
        Self {
            name: agent.name.clone(),
            description: agent.description.clone(),
            tools: agent.tools.clone(),
            path: agent.path.clone(),
        }
    }
}

impl From<&Scan> for api_types::ProjectAgents {
    fn from(scan: &Scan) -> Self {
        Self {
            agents: scan.agents.iter().map(Into::into).collect(),
            problems: scan
                .problems
                .iter()
                .map(|(path, error)| api_types::AgentProblem {
                    path: path.clone(),
                    error: error.clone(),
                })
                .collect(),
        }
    }
}
