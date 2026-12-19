//! Toolsets (PRD 2.0 §9 Tools, #526): every tool the agent can offer
//! belongs to one named toolset, and a bot or a session can turn toolsets
//! on or off. Built-in tools are grouped by what they do; each MCP server,
//! plugin and RPC tool bridge is a toolset of its own. The `core` toolset
//! (planning, questions and subagents) is always on.

use crate::{browser, extensions, skills, tools};

/// The toolset that cannot be turned off.
pub const CORE: &str = "core";

/// The built-in toolsets, by id, with a short description, in the order
/// Settings lists them.
pub const BUILT_IN: &[(&str, &str)] = &[
    (CORE, "Plan, ask the user and hand work to subagents"),
    ("files", "Read, search and change files"),
    ("shell", "Run commands"),
    ("web", "Fetch web pages"),
    ("browser", "Drive a web browser"),
    ("preview", "Open previews and publish artifacts"),
    (
        "chat",
        "Present files, search documents, use the scratchpad and show widgets",
    ),
    ("memory", "Save and recall memory, and search past sessions"),
    ("skills", "Load and save skills"),
];

/// The built-in toolset `name` belongs to.
fn built_in(name: &str) -> &'static str {
    use tools::*;
    match name {
        READ | WRITE | EDIT | GLOB | GREP | CODE_SEARCH | DEPENDENTS => "files",
        BASH => "shell",
        WEB_FETCH | WEB_SEARCH => "web",
        PREVIEW_OPEN | PUBLISH_ARTIFACT => "preview",
        PRESENT_FILES | DOCUMENT_SEARCH | SCRATCHPAD_READ | SCRATCHPAD_INSERT | WIDGET => "chat",
        MEMORY_SAVE | MEMORY_READ | SESSION_SEARCH => "memory",
        _ if name == skills::LOAD || name == skills::SAVE => "skills",
        _ if name.starts_with("browser_") || name == browser::OPEN => "browser",
        _ => CORE,
    }
}

/// The toolset a tool belongs to: its extension's, or a built-in one.
pub fn toolset_of(name: &str, extensions: &extensions::ExtensionTools) -> String {
    match extensions.get(name) {
        Some(tool) => tool.toolset.to_string(),
        None => built_in(name).to_string(),
    }
}

/// The toolset id of the MCP server `server`.
pub fn mcp(server: &str) -> String {
    format!("mcp:{server}")
}

/// The toolset id of the plugin `plugin`.
pub fn plugin(plugin: &str) -> String {
    format!("plugin:{plugin}")
}

/// The toolset id of the RPC tool bridge `bridge`.
pub fn rpc(bridge: &str) -> String {
    format!("rpc:{bridge}")
}

/// The name a connected app's tool bridge registers under (#534).
pub fn app_bridge(app: &str) -> String {
    format!("{APP_BRIDGE}{app}")
}

/// The prefix of a connected app's bridge name (#534).
pub const APP_BRIDGE: &str = "app-";

/// The app whose actions `toolset` holds, when it is a connected app's.
pub fn app_of(toolset: &str) -> Option<&str> {
    toolset.strip_prefix("rpc:")?.strip_prefix(APP_BRIDGE)
}

/// Whether `toolset` is on given the ids turned on, `None` meaning every
/// toolset. `core` is always on.
pub fn enabled(toolset: &str, on: Option<&[String]>) -> bool {
    toolset == CORE || on.is_none_or(|on| on.iter().any(|t| t == toolset))
}

/// The ids tidied: trimmed, blanks and repeats dropped, `core` left out
/// because it is always on.
pub fn tidy(ids: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        if id != CORE && !out.iter().any(|kept| kept == id) {
            out.push(id.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connected_apps_toolset_names_its_app() {
        let toolset = rpc(&app_bridge("google-calendar"));
        assert_eq!(app_of(&toolset), Some("google-calendar"));
        assert_eq!(app_of("rpc:browser"), None);
        assert_eq!(app_of("mcp:app-x"), None);
    }

    #[test]
    fn built_in_tools_fall_into_their_toolsets() {
        let none = extensions::ExtensionTools::default();
        assert_eq!(toolset_of(tools::READ, &none), "files");
        assert_eq!(toolset_of(tools::BASH, &none), "shell");
        assert_eq!(toolset_of(browser::CLICK, &none), "browser");
        assert_eq!(toolset_of(skills::LOAD, &none), "skills");
        assert_eq!(toolset_of(tools::TODO_WRITE, &none), CORE);
        assert_eq!(toolset_of("something_new", &none), CORE);
        for (id, _) in BUILT_IN {
            assert!(!id.contains(':'), "{id}");
        }
    }

    #[test]
    fn core_is_always_on_and_the_rest_follow_the_list() {
        let on = vec!["files".to_string()];
        assert!(enabled(CORE, Some(&on)));
        assert!(enabled("files", Some(&on)));
        assert!(!enabled("shell", Some(&on)));
        assert!(enabled("shell", None));
        assert!(!enabled("shell", Some(&[])));
        assert_eq!(
            tidy(&[
                " files ".into(),
                "core".into(),
                "".into(),
                "files".into(),
                "mcp:a".into()
            ]),
            vec!["files".to_string(), "mcp:a".to_string()]
        );
    }

    #[test]
    fn a_tool_box_refuses_tools_whose_toolset_is_off() {
        let dir = std::env::temp_dir();
        let all = tools::ToolBox::new(&dir);
        assert!(all.allows(tools::BASH));
        let files = all.with_toolsets(Some(vec!["files".into()]));
        assert!(files.allows(tools::READ));
        assert!(!files.allows(tools::BASH));
        assert!(files.allows(tools::TODO_WRITE));
        assert!(files.refusal(tools::BASH).contains("shell"));
        assert!(files.with_toolsets(None).allows(tools::BASH));
    }
}
