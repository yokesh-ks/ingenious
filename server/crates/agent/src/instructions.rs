//! Project instructions (PRD §6.1 Project instructions): `AGENTS.md` files
//! that tell the agent how to work in a repository. The root file goes in
//! the system prompt at session start; a nested one is added to the first
//! tool result that touches its folder.

use std::collections::BTreeSet;

use crate::tools::ToolBox;

pub const FILE_NAME: &str = "AGENTS.md";

/// The system prompt for a session in `tools`' project, or `None` when the
/// project has no usable root `AGENTS.md`. A chat started in a chat folder
/// gets the folder's instruction instead (PRD §6.2 Chats).
pub fn system_prompt(tools: &ToolBox) -> Option<String> {
    if let Some(text) = tools.chat_instructions() {
        return Some(format!(
            "This chat is in a folder whose instruction holds the user's directions for \
             every chat in it. Follow them.\n\n<chat_folder_instructions>\n{}\n\
             </chat_folder_instructions>",
            text.trim_end()
        ));
    }
    let text = read(tools, FILE_NAME)?;
    Some(format!(
        "The project's {FILE_NAME} holds the user's instructions for working in this \
         repository. Follow them.\n\n<project_instructions path=\"{FILE_NAME}\">\n{text}\n\
         </project_instructions>"
    ))
}

/// A note naming the other repositories in the session's workspace and
/// where they are, or `None` when it has none (#502).
pub fn workspace_note(tools: &ToolBox) -> Option<String> {
    if tools.linked().is_empty() {
        return None;
    }
    let list = tools
        .linked()
        .iter()
        .map(|root| format!("- {}: {}", root.name, root.path.display()))
        .collect::<Vec<_>>()
        .join("\n");
    Some(format!(
        "This repository is in a workspace with other repositories. You can read, glob \
         and grep their files by giving a full path inside them; you can change files \
         only in this repository.\n\n<workspace_repositories>\n{list}\n\
         </workspace_repositories>"
    ))
}

/// The project's instructions, then the workspace note, as one prompt.
pub fn with_workspace(project: Option<String>, workspace: Option<String>) -> Option<String> {
    match (project, workspace) {
        (Some(project), Some(workspace)) => Some(format!("{project}\n\n{workspace}")),
        (project, workspace) => project.or(workspace),
    }
}

/// The user's own rules, then the project's or chat folder's instructions,
/// as one system prompt; `None` when there are neither (PRD 2.0 §15 Rules &
/// Memory).
pub fn with_user_rules(user: Option<String>, project: Option<String>) -> Option<String> {
    match (user, project) {
        (Some(user), Some(project)) => Some(format!("{user}\n\n{project}")),
        (user, project) => user.or(project),
    }
}

/// The nested `AGENTS.md` files that apply to `path` and are not in
/// `loaded` yet, outermost first, as `(file path, text)`. `is_dir` says
/// whether `path` is itself a folder. Each returned file is added to
/// `loaded`; the root file is never returned, since it is in the system
/// prompt.
pub fn nested(
    tools: &ToolBox,
    path: &str,
    is_dir: bool,
    loaded: &mut BTreeSet<String>,
) -> Vec<(String, String)> {
    let Ok(path) = tools.project_path(path) else {
        return Vec::new();
    };
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let depth = if is_dir {
        parts.len()
    } else {
        parts.len().saturating_sub(1)
    };
    let mut found = Vec::new();
    for end in 1..=depth {
        let file = format!("{}/{FILE_NAME}", parts[..end].join("/"));
        if !loaded.insert(file.clone()) {
            continue;
        }
        if let Some(text) = read(tools, &file) {
            found.push((file, text));
        }
    }
    found
}

/// Formats nested instructions for appending to a tool result.
pub fn render_nested(found: &[(String, String)]) -> String {
    found
        .iter()
        .map(|(file, text)| {
            let folder = file.trim_end_matches(FILE_NAME);
            format!(
                "\n\n<project_instructions path=\"{file}\">\nThese instructions apply to \
                 files under {folder}. Follow them there.\n\n{text}\n</project_instructions>"
            )
        })
        .collect()
}

fn read(tools: &ToolBox, rel: &str) -> Option<String> {
    if !tools.loads_instructions() {
        return None;
    }
    match tools.read_text(rel) {
        Ok(Some(text)) if !text.trim().is_empty() => Some(text.trim_end().to_string()),
        Ok(_) => None,
        Err(err) => {
            tracing::warn!(%err, "skipping project instructions");
            None
        }
    }
}
