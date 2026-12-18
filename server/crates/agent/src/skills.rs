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

/// The frontmatter fields the Agent Skills format allows (#524).
pub const FORMAT_FIELDS: [&str; 6] = [
    "name",
    "description",
    "license",
    "compatibility",
    "metadata",
    "allowed-tools",
];
/// The longest description the Agent Skills format allows, in characters.
pub const MAX_DESCRIPTION: usize = 1024;
/// The longest `compatibility` the Agent Skills format allows.
pub const MAX_COMPATIBILITY: usize = 500;

/// Checks a drafted `SKILL.md` against the Agent Skills format: a valid
/// name and a description of at most 1,024 characters, a `compatibility`
/// of at most 500, and no frontmatter field the format does not define.
/// Skills already installed are read leniently; this is for new drafts.
pub fn check_format(text: &str) -> Result<(String, String), String> {
    let (name, description) = parse(text)?;
    if description.chars().count() > MAX_DESCRIPTION {
        return Err(format!(
            "the description must be at most {MAX_DESCRIPTION} characters"
        ));
    }
    let fields = frontmatter(text).unwrap_or_default();
    if let Some((_, value)) = fields.iter().find(|(k, _)| k == "compatibility") {
        if value.chars().count() > MAX_COMPATIBILITY {
            return Err(format!(
                "compatibility must be at most {MAX_COMPATIBILITY} characters"
            ));
        }
    }
    if let Some((key, _)) = fields
        .iter()
        .find(|(k, _)| !FORMAT_FIELDS.contains(&k.as_str()))
    {
        return Err(format!(
            "the frontmatter field {key:?} is not part of the Agent Skills format; use {}, \
             and put anything else under metadata",
            FORMAT_FIELDS.join(", ")
        ));
    }
    Ok((name, description))
}

/// The text after the frontmatter, or all of it when there is none.
pub(crate) fn body(text: &str) -> &str {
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
pub(crate) fn frontmatter(text: &str) -> Option<Vec<(String, String)>> {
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

/// The tool that saves a skill the agent drafted.
pub const SAVE: &str = "skill_save";

/// A skill the agent drafted with `skill_save`: its name and its files,
/// by path inside the skill's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub name: String,
    pub files: Vec<(String, String)>,
    /// Whether it may replace a skill of the same name.
    pub replace: bool,
}

/// The draft a `skill_save` call gives: a valid name, a `SKILL.md` whose
/// frontmatter names the same skill and describes it, and every other file
/// at a relative path inside the skill's folder.
pub fn parse_draft(input: &serde_json::Value) -> Result<Draft, String> {
    let name = input["name"]
        .as_str()
        .ok_or("missing string argument: name")?
        .trim()
        .to_string();
    if !valid_name(&name) {
        return Err(format!(
            "invalid skill name {name:?}: use lowercase letters, digits and single hyphens \
             (kebab-case), at most 64 characters"
        ));
    }
    let raw = input["files"]
        .as_object()
        .ok_or("missing object argument: files")?;
    let mut files = Vec::with_capacity(raw.len());
    for (path, content) in raw {
        let content = content
            .as_str()
            .ok_or_else(|| format!("the content of {path} must be a string"))?;
        let clean = relative_path(path)?;
        files.push((clean, content.to_string()));
    }
    let skill_md = files
        .iter()
        .find(|(path, _)| path == FILE_NAME)
        .ok_or("files must include SKILL.md")?;
    let (declared, _) =
        check_format(&skill_md.1).map_err(|err| format!("invalid SKILL.md: {err}"))?;
    if declared != name {
        return Err(format!(
            "SKILL.md names the skill {declared:?}, but the call saves {name:?}"
        ));
    }
    files.sort_by(|a, b| (a.0 != FILE_NAME, &a.0).cmp(&(b.0 != FILE_NAME, &b.0)));
    Ok(Draft {
        name,
        files,
        replace: input["replace"].as_bool().unwrap_or(false),
    })
}

/// `path` as a `/`-separated path inside a skill's folder, or why it is
/// not one.
fn relative_path(path: &str) -> Result<String, String> {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    let inside = !path.is_empty()
        && !path.starts_with(['/', '\\'])
        && !path.contains(':')
        && parts
            .iter()
            .all(|p| !p.is_empty() && *p != "." && *p != "..");
    if !inside {
        return Err(format!(
            "{path:?} is not a relative path inside the skill's folder"
        ));
    }
    Ok(parts.join("/"))
}

/// Writes `draft` into `folder` (a skills folder) as `folder/<name>/`, and
/// returns the skill's folder. A skill already there is replaced only when
/// the draft says so.
pub fn save(draft: &Draft, folder: &Path) -> Result<PathBuf, String> {
    let dir = folder.join(&draft.name);
    if dir.exists() && !draft.replace {
        return Err(format!(
            "a skill named {} already exists at {}; call skill_save again with replace: true \
             to replace it",
            draft.name,
            dir.display()
        ));
    }
    for (path, content) in &draft.files {
        let file = dir.join(path);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        fs::write(&file, content).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
    }
    Ok(dir)
}

/// The `skill_save` tool as sent to the model.
pub fn save_spec() -> ToolSpec {
    ToolSpec {
        name: SAVE,
        description: "Save a reusable skill drafted from this session's work, when the user asks \
                      to turn the work into a skill. Give SKILL.md, whose frontmatter between \
                      --- lines has `name` (the same kebab-case name) and `description` (what \
                      the skill does and when to use it), followed by the instructions; add any \
                      scripts it needs. The user sees the files as a diff and chooses whether \
                      to save them and where; nothing is saved without their approval. While \
                      using a skill, you can also propose an improvement to it: call this with \
                      its name, replace: true and the changed files; the user sees the change \
                      as a diff, and approving it saves a new version of the skill.",
        input_schema: json!({
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": "The skill's name, in kebab-case." },
                "files": {
                    "type": "object",
                    "description": "The skill's files: each key a path inside the skill's folder (SKILL.md, scripts/report.py), each value the file's whole content.",
                    "additionalProperties": { "type": "string" }
                },
                "replace": { "type": "boolean", "description": "Update the existing skill of this name, proposing the change for approval. Leave out for a new skill." }
            },
            "required": ["name", "files"],
            "additionalProperties": false
        }),
    }
}

#[cfg(test)]
mod format_tests {
    use super::*;

    fn skill(front: &str) -> String {
        format!("---\n{front}\n---\n\nDo the thing.\n")
    }

    #[test]
    fn drafts_follow_the_agent_skills_format() {
        let ok = skill("name: weekly-report\ndescription: Writes the weekly report\nlicense: MIT\nmetadata:\n  author: ada");
        assert_eq!(check_format(&ok).unwrap().0, "weekly-report");
        let long = skill(&format!(
            "name: a\ndescription: {}",
            "x".repeat(MAX_DESCRIPTION + 1)
        ));
        assert!(check_format(&long).unwrap_err().contains("1024"));
        let odd = skill("name: a\ndescription: b\nauthor: ada");
        assert!(check_format(&odd).unwrap_err().contains("\"author\""));
        let wide = skill(&format!(
            "name: a\ndescription: b\ncompatibility: {}",
            "y".repeat(501)
        ));
        assert!(check_format(&wide).is_err());
        let draft = serde_json::json!({ "name": "a", "files": { "SKILL.md": odd } });
        assert!(parse_draft(&draft)
            .unwrap_err()
            .contains("Agent Skills format"));
    }
}
