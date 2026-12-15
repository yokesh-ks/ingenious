//! Skills (PRD §6.1 Skills): reusable instruction packs, each a folder
//! holding a `SKILL.md` whose frontmatter gives its `name` and
//! `description`. Only those two sit in the system prompt; the agent loads
//! a skill's full instructions with `skill_load` when a task matches it.
//!
//! Skills come from a project's `.agents/skills/`, the user's skills folder
//! (`~/.agents/skills/`) and Ingenious's built-in folder. A project skill
//! wins over a user skill of the same name, and a user skill over a
//! built-in one.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use api_types::SkillSource;
use serde_json::json;

use crate::tools::ToolSpec;

/// The file that makes a folder a skill.
pub const FILE_NAME: &str = "SKILL.md";
/// A project's skills folder, relative to its root.
pub const PROJECT_FOLDER: &str = ".agents/skills";
/// The tool that loads a skill's instructions.
pub const LOAD: &str = "skill_load";

/// Where skills are found beside a session's project, and which are off.
#[derive(Debug, Clone, Default)]
pub struct SkillFolders {
    /// The user's skills folder, shared by every chat and project.
    pub user: Option<PathBuf>,
    /// The skills that ship with Ingenious.
    pub builtin: Option<PathBuf>,
    /// The folders of skills the user turned off.
    pub disabled: Arc<RwLock<BTreeSet<PathBuf>>>,
}

/// A skill found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub source: SkillSource,
    /// The skill's folder, which holds its `SKILL.md`.
    pub dir: PathBuf,
    pub enabled: bool,
}

impl Skill {
    /// The skill as the API shows it.
    pub fn info(&self) -> api_types::Skill {
        api_types::Skill {
            name: self.name.clone(),
            description: self.description.clone(),
            source: self.source,
            path: self.dir.to_string_lossy().into_owned(),
            enabled: self.enabled,
        }
    }

    /// The skill's instructions: its `SKILL.md` without the frontmatter.
    pub fn instructions(&self) -> Result<String, String> {
        let text = fs::read_to_string(self.dir.join(FILE_NAME))
            .map_err(|e| format!("cannot read the {} skill: {e}", self.name))?;
        Ok(body(&text).trim().to_string())
    }

    /// The text the model reads when the skill is loaded.
    pub fn render(&self) -> Result<String, String> {
        let instructions = self.instructions()?;
        Ok(format!(
            "<skill name=\"{}\" path=\"{}\">\nThe {} skill's instructions follow. Follow them \
             for this task. Files the instructions name are relative to the skill's folder, \
             {}.\n\n{instructions}\n</skill>",
            self.name,
            self.dir.display(),
            self.name,
            self.dir.display(),
        ))
    }
}

/// The user's skills folder, `~/.agents/skills/`, which other agents that
/// read that folder share; `None` when the home folder is not known.
pub fn user_folder() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let home = var("HOME").or_else(|| var("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".agents").join("skills"))
}

impl SkillFolders {
    /// Every skill installed for a session whose project is `project`
    /// (`None` for a chat), turned off or not, including ones a skill of
    /// the same name hides; project skills first, then the user's, then
    /// built-in ones, each by name.
    pub fn installed(&self, project: Option<&Path>) -> Vec<Skill> {
        let disabled = self.disabled.read().unwrap().clone();
        let mut out = Vec::new();
        let sources = [
            (
                project.map(|p| p.join(PROJECT_FOLDER)),
                SkillSource::Project,
            ),
            (self.user.clone(), SkillSource::User),
            (self.builtin.clone(), SkillSource::BuiltIn),
        ];
        for (folder, source) in sources {
            let Some(folder) = folder else { continue };
            for mut skill in scan(&folder, source) {
                skill.enabled = !disabled.contains(&skill.dir);
                out.push(skill);
            }
        }
        out
    }

    /// The skills a session in `project` can load: those turned on, one per
    /// name, a project skill winning over a user skill and a user skill
    /// over a built-in one.
    pub fn available(&self, project: Option<&Path>) -> Vec<Skill> {
        let mut seen = BTreeSet::new();
        let mut out: Vec<Skill> = self
            .installed(project)
            .into_iter()
            .filter(|s| s.enabled)
            .filter(|s| seen.insert(s.name.clone()))
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// The skill named `name` that a session in `project` can load.
    pub fn find(&self, project: Option<&Path>, name: &str) -> Option<Skill> {
        self.available(project).into_iter().find(|s| s.name == name)
    }
}

/// The skills in `folder`: each sub-folder with a `SKILL.md` whose
/// frontmatter is valid. A malformed one is skipped with a warning.
fn scan(folder: &Path, source: SkillSource) -> Vec<Skill> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut skills = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        let file = dir.join(FILE_NAME);
        if !file.is_file() {
            continue;
        }
        let parsed = fs::read_to_string(&file)
            .map_err(|e| e.to_string())
            .and_then(|text| parse(&text));
        let (name, description) = match parsed {
            Ok(found) => found,
            Err(err) => {
                tracing::warn!(path = %file.display(), %err, "skipping malformed skill");
                continue;
            }
        };
        if dir.file_name().and_then(|n| n.to_str()) != Some(name.as_str()) {
            tracing::warn!(
                path = %file.display(),
                %name,
                "skipping skill whose name does not match its folder"
            );
            continue;
        }
        skills.push(Skill {
            name,
            description,
            source,
            dir,
            enabled: true,
        });
    }
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    skills
}

/// Whether `name` is a valid skill name: 1 to 64 lowercase letters, digits
/// and single hyphens, not starting or ending with one.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
}

/// The `name` and `description` a `SKILL.md`'s frontmatter gives.
pub fn parse(text: &str) -> Result<(String, String), String> {
    let fields = frontmatter(text).ok_or("SKILL.md has no frontmatter between --- lines")?;
    let get = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let name = get("name").ok_or("the frontmatter has no name")?;
    if !valid_name(&name) {
        return Err(format!(
            "the name {name:?} must be lowercase letters, digits and hyphens, at most 64"
        ));
    }
    let description = get("description").ok_or("the frontmatter has no description")?;
    Ok((name, description))
}

/// The text after the frontmatter, or all of it when there is none.
fn body(text: &str) -> &str {
    let Some(rest) = strip_open(text) else {
        return text;
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        offset += line.len();
        if line.trim_end() == "---" {
            return &rest[offset..];
        }
    }
    text
}

fn strip_open(text: &str) -> Option<&str> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first = text.lines().next()?;
    (first.trim_end() == "---")
        .then(|| &text[first.len()..])
        .map(|r| {
            r.strip_prefix("\r\n")
                .or_else(|| r.strip_prefix('\n'))
                .unwrap_or(r)
        })
}

/// The top-level `key: value` pairs of the frontmatter: plain, quoted and
/// block (`|`, `>`) scalars. Nested values are ignored.
fn frontmatter(text: &str) -> Option<Vec<(String, String)>> {
    let rest = strip_open(text)?;
    let mut lines = Vec::new();
    let mut closed = false;
    for line in rest.lines() {
        if line.trim_end() == "---" {
            closed = true;
            break;
        }
        lines.push(line);
    }
    if !closed {
        return None;
    }
    let mut fields = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        if line.starts_with([' ', '\t', '#']) || line.trim().is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let value = if value.starts_with('|') || value.starts_with('>') {
            let mut block = Vec::new();
            while i < lines.len() && (lines[i].starts_with([' ', '\t']) || lines[i].is_empty()) {
                block.push(lines[i].trim());
                i += 1;
            }
            if value.starts_with('|') {
                block.join("\n")
            } else {
                block.join(" ")
            }
        } else if let Some(inner) = value.strip_prefix('"') {
            inner
                .strip_suffix('"')
                .unwrap_or(inner)
                .replace("\\\"", "\"")
                .replace("\\\\", "\\")
        } else if let Some(inner) = value.strip_prefix('\'') {
            inner.strip_suffix('\'').unwrap_or(inner).replace("''", "'")
        } else {
            value.to_string()
        };
        fields.push((key.trim().to_string(), value));
    }
    Some(fields)
}

/// The system prompt section that lists `skills`, or `None` when there are
/// none.
pub fn system_prompt(skills: &[Skill]) -> Option<String> {
    if skills.is_empty() {
        return None;
    }
    let list: String = skills
        .iter()
        .map(|s| format!("- {}: {}\n", s.name, s.description))
        .collect();
    Some(format!(
        "Skills are instructions for tasks the user does often. When a task matches a \
         skill's description, call {LOAD} with its name before you start, then follow \
         the instructions it returns. Do not load a skill the task does not need.\n\n\
         <available_skills>\n{list}</available_skills>"
    ))
}

/// The `skill_load` tool as sent to the model.
pub fn spec() -> ToolSpec {
    ToolSpec {
        name: LOAD,
        description: "Load the full instructions of a skill listed in <available_skills>, \
                      and the path of its folder. Call it when the task matches the skill's \
                      description.",
        input_schema: json!({
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": "The skill's name, as listed." }
            },
            "required": ["name"],
            "additionalProperties": false
        }),
    }
}
