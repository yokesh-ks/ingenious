//! The agent's built-in file tools (PRD §6.1 Built-in tools: `read`,
//! `write`, `edit`, `glob` and `grep`). Every path is resolved inside the
//! project root; a path that escapes it is refused. Each result keeps
//! structured details (`meta`) beside its text for the UI (ADR 0012).
//! Searching uses `ignore`, `globset` and `regex` (ADR 0014).

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use serde::Serialize;
use serde_json::{json, Value};

use crate::{browser, changes, extensions, skills};

pub const READ: &str = "read";
pub const WRITE: &str = "write";
pub const EDIT: &str = "edit";
pub const GLOB: &str = "glob";
pub const GREP: &str = "grep";
/// Runs in the agent rather than here, since it streams (see `shell`).
pub const BASH: &str = "bash";
/// Runs in the agent rather than here, since it needs the network policy.
pub const WEB_FETCH: &str = "web_fetch";
/// Runs in the agent rather than here, since it needs the network policy
/// and the user's search settings (#468).
pub const WEB_SEARCH: &str = "web_search";
/// Runs in the agent rather than here, since the plan is session state.
pub const TODO_WRITE: &str = "todo_write";
/// Runs in the agent rather than here, since it waits for the user.
pub const ASK_USER_QUESTION: &str = "ask_user_question";
/// Runs in the agent rather than here, since it spawns a helper agent.
pub const SUBAGENT: &str = "subagent";
/// Shows the user a chat's result files as cards (PRD §6.2 Chats).
pub const PRESENT_FILES: &str = "present_files";
/// Runs in the agent rather than here, since it opens the session's
/// Preview tab (PRD §6.2 Workspace panel).
pub const PREVIEW_OPEN: &str = "preview_open";
/// Runs in the agent rather than here, since it stores the page in the
/// data folder (PRD 2.0 §11 Artifacts).
pub const PUBLISH_ARTIFACT: &str = "publish_artifact";
/// Runs in the agent rather than here, since it searches the host's
/// sessions (PRD 2.0 §8.2, #507).
pub const SESSION_SEARCH: &str = "session_search";
/// Searches the documents attached to a chat (#472).
pub const DOCUMENT_SEARCH: &str = "document_search";
/// Reads the scratchpad a side chat sits beside (#474).
pub const SCRATCHPAD_READ: &str = "scratchpad_read";
/// Adds text to the end of the scratchpad a side chat sits beside (#474).
pub const SCRATCHPAD_INSERT: &str = "scratchpad_insert";
/// Keeps a short note for later sessions (#508).
pub const MEMORY_SAVE: &str = "memory_save";
/// Reads the notes kept for later sessions (#508).
pub const MEMORY_READ: &str = "memory_read";
/// Looks up where symbols are defined in the code index (#510).
pub const CODE_SEARCH: &str = "code_search";
/// Lists the files that import a file or a symbol's file (#510).
pub const DEPENDENTS: &str = "dependents";
/// Shows a calculation, the weather or a stock price as a widget (#469).
pub const WIDGET: &str = "widget";
/// The tools a read-only turn may call: none of them can change a file.
pub const READ_ONLY: &[&str] = &[READ, GLOB, GREP];

/// Tools that leave nothing behind outside the conversation: they read,
/// plan or ask. A call to any other tool acts on the project.
const WITHOUT_EFFECT: &[&str] = &[
    READ,
    GLOB,
    GREP,
    WEB_FETCH,
    WEB_SEARCH,
    TODO_WRITE,
    ASK_USER_QUESTION,
    PRESENT_FILES,
    PREVIEW_OPEN,
    SESSION_SEARCH,
    DOCUMENT_SEARCH,
    SCRATCHPAD_READ,
    MEMORY_READ,
    CODE_SEARCH,
    DEPENDENTS,
    WIDGET,
];

/// Whether a call to tool `name` can change files or run commands, so a
/// message whose turn made one cannot simply be taken back.
pub fn acts(name: &str) -> bool {
    !WITHOUT_EFFECT.contains(&name)
}

const MAX_READ_BYTES: usize = 200_000;
const DEFAULT_READ_LINES: usize = 2_000;
const MAX_GLOB_FILES: usize = 100;
const MAX_GREP_MATCHES: usize = 250;
/// Longer matching lines are cut, so one minified file cannot fill a result.
const MAX_GREP_LINE: usize = 500;
/// Files larger than this are not searched.
const MAX_GREP_FILE_BYTES: u64 = 5_000_000;

/// Why a read-only turn refuses tool `name`.
pub fn not_allowed(name: &str) -> String {
    format!(
        "{name} is not available: this turn is read-only and may not change files. \
         Use {} to look at the code.",
        READ_ONLY.join(", ")
    )
}

/// Why Plan mode refuses `name` (PRD 2.0 §8.2).
pub fn plan_refusal(name: &str) -> String {
    format!(
        "{name} is not available: the session is in Plan mode, which reads the project \
         and plans but changes nothing. Use {} to look at the code and describe the \
         changes you would make; the user switches to Build mode to let you make them.",
        READ_ONLY.join(", ")
    )
}

/// A tool definition as sent to the model.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutcome {
    pub output: String,
    pub is_error: bool,
    /// Structured details of a successful call, for the UI.
    pub meta: Option<Value>,
}

impl ToolOutcome {
    pub fn error(output: impl Into<String>) -> Self {
        Self {
            output: output.into(),
            is_error: true,
            meta: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ToolBox {
    root: PathBuf,
    /// False for a chat, whose scratch folder holds no project instructions
    /// (PRD §6.2 Chats).
    instructions: bool,
    /// Offers and runs only the [`READ_ONLY`] tools.
    read_only: bool,
    /// Read-only because the session is in Plan mode, which the refusal
    /// says (PRD 2.0 §8.2).
    plan: bool,
    /// Offers [`PRESENT_FILES`], which only a chat has.
    presents_files: bool,
    /// Offers the scratchpad tools, in the chat beside a scratchpad.
    scratchpad: bool,
    /// Offers and runs no tool at all, for a quick answer.
    none: bool,
    /// Offers [`skills::LOAD`], when the session has skills to load.
    skills: bool,
    /// The tools MCP servers and plugins add (PRD §6.1 MCP tools).
    extensions: extensions::ExtensionTools,
    /// For a chat started in a chat folder, the folder's instruction as it
    /// was then (PRD §6.2 Chats).
    chat_instructions: Option<String>,
    /// Folders inside the root, by relative path, that the agent may read
    /// but not change, such as a chat's `reference/`.
    read_only_dirs: Vec<String>,
    /// The project agent the session acts as, by name (PRD §6.2 Composer).
    agent: Option<String>,
    /// The tools that agent may use; `None` for every tool.
    agent_tools: Option<Vec<String>>,
    /// The other repositories in the session's workspace, which the read,
    /// glob and grep tools reach by absolute path (#502).
    linked: Vec<LinkedRoot>,
    /// The toolsets turned on, by id; `None` for every toolset (#526).
    toolsets: Option<Vec<String>>,
    /// The connected apps whose actions are offered, by app id (#534).
    /// An app's toolset is offered only to tools that list it here.
    apps: Vec<String>,
}

/// Another repository in a session's workspace: its name, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedRoot {
    pub name: String,
    pub path: PathBuf,
}

impl ToolBox {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            instructions: true,
            read_only: false,
            plan: false,
            presents_files: false,
            scratchpad: false,
            none: false,
            skills: false,
            extensions: extensions::ExtensionTools::default(),
            chat_instructions: None,
            read_only_dirs: Vec::new(),
            agent: None,
            agent_tools: None,
            linked: Vec::new(),
            toolsets: None,
            apps: Vec::new(),
        }
    }

    /// The same tools with only the toolsets `on` turned on, or every
    /// toolset for `None` (#526). The `core` toolset is always on.
    pub fn with_toolsets(&self, on: Option<Vec<String>>) -> Self {
        Self {
            toolsets: on.map(|on| crate::toolsets::tidy(&on)),
            ..self.clone()
        }
    }

    /// The toolsets turned on, `None` meaning every toolset.
    pub fn toolsets(&self) -> Option<&[String]> {
        self.toolsets.as_deref()
    }

    /// The same tools, also offering the actions of the connected apps
    /// `apps`, by app id (#534).
    pub fn with_apps(&self, apps: Vec<String>) -> Self {
        Self {
            apps,
            ..self.clone()
        }
    }

    /// Whether the toolset `name` belongs to is turned on.
    fn toolset_allows(&self, name: &str) -> bool {
        let toolset = crate::toolsets::toolset_of(name, &self.extensions);
        if let Some(app) = crate::toolsets::app_of(&toolset) {
            return self.apps.iter().any(|a| a == app);
        }
        crate::toolsets::enabled(&toolset, self.toolsets())
    }

    /// The same tools, also reading the repositories in `roots`: the read,
    /// glob and grep tools take a path inside any of them, given in full.
    /// Writes and edits stay inside the session's own folder.
    pub fn with_linked(&self, roots: Vec<LinkedRoot>) -> Self {
        Self {
            linked: roots,
            ..self.clone()
        }
    }

    /// The other repositories in the session's workspace.
    pub fn linked(&self) -> &[LinkedRoot] {
        &self.linked
    }

    /// The same tools for a session acting as the project agent `name`,
    /// limited to `tools` when it names them; `None` for the default
    /// agent, with every tool.
    pub fn with_agent(&self, name: Option<&str>, tools: Option<Vec<String>>) -> Self {
        Self {
            agent: name.map(str::to_string),
            agent_tools: name.and(tools),
            ..self.clone()
        }
    }

    /// The project agent the session acts as, if any.
    pub fn agent(&self) -> Option<&str> {
        self.agent.as_deref()
    }

    /// The same tools, also offering `tools` that extensions add.
    pub fn with_extensions(&self, tools: extensions::ExtensionTools) -> Self {
        Self {
            extensions: tools,
            ..self.clone()
        }
    }

    /// The extension tool named `name`, if it is one.
    pub fn extension(&self, name: &str) -> Option<&extensions::ExtensionTool> {
        self.extensions.get(name)
    }

    /// The same tools, keeping folder `rel` inside the root read-only: the
    /// agent's edits there are refused and its commands' writes are denied
    /// by the sandbox.
    pub fn with_read_only_dir(mut self, rel: &str) -> Self {
        self.read_only_dirs.push(rel.trim_matches('/').to_string());
        self
    }

    /// The folders kept read-only that exist, resolved through symlinks,
    /// for the sandbox.
    pub fn read_only_paths(&self) -> Vec<PathBuf> {
        self.read_only_dirs
            .iter()
            .filter_map(|rel| self.root.join(rel).canonicalize().ok())
            .filter(|path| path.is_dir())
            .collect()
    }

    /// Refuses a change to `path` (resolved from `rel`) inside a folder
    /// kept read-only.
    fn check_writable(&self, rel: &str, path: &Path) -> Result<(), String> {
        let Ok(root) = std::path::absolute(&self.root).map(|p| normalize(&p)) else {
            return Ok(());
        };
        let real = |p: &Path| {
            let mut existing = p;
            while !existing.exists() {
                match existing.parent() {
                    Some(parent) => existing = parent,
                    None => return None,
                }
            }
            existing.canonicalize().ok()
        };
        let real_path = real(path);
        for dir in &self.read_only_dirs {
            let inside = path.starts_with(normalize(&root.join(dir)))
                || matches!(
                    (&real_path, self.root.join(dir).canonicalize()),
                    (Some(p), Ok(d)) if p.starts_with(&d)
                );
            if inside {
                return Err(format!(
                    "{rel} is in {dir}/, which is read-only: its files are reference copies \
                     that cannot be changed or deleted. Write your own files elsewhere."
                ));
            }
        }
        Ok(())
    }

    /// The same tools for a chat started with `text`, its chat folder's
    /// instruction, which goes in the system prompt in place of
    /// `AGENTS.md` (PRD §6.2 Chats).
    pub fn with_chat_instructions(self, text: Option<String>) -> Self {
        Self {
            chat_instructions: text.filter(|t| !t.trim().is_empty()),
            ..self
        }
    }

    /// The chat folder's instruction this chat started with, if any.
    pub fn chat_instructions(&self) -> Option<&str> {
        self.chat_instructions.as_deref()
    }

    /// The same tools, offering `skill_load` when `skills` is true (PRD
    /// §6.1 Skills).
    pub fn with_skill_tool(&self, skills: bool) -> Self {
        Self {
            skills,
            ..self.clone()
        }
    }

    /// Tools for a chat's scratch folder: no `AGENTS.md` is loaded from it,
    /// and the agent can present its result files.
    /// The same tools with the scratchpad tools, for the chat beside a
    /// scratchpad (#474).
    pub fn with_scratchpad(self) -> Self {
        Self {
            scratchpad: true,
            ..self
        }
    }

    pub fn for_chat(root: impl Into<PathBuf>) -> Self {
        Self {
            instructions: false,
            presents_files: true,
            ..Self::new(root)
        }
    }

    /// The same tools without loading the folder's `AGENTS.md` files, when
    /// the user switched the repository's rules off.
    pub fn without_instructions(self) -> Self {
        Self {
            instructions: false,
            ..self
        }
    }

    /// Whether the agent loads `AGENTS.md` files from the folder.
    pub fn loads_instructions(&self) -> bool {
        self.instructions
    }

    /// The same tools limited to those that cannot change a file, for a
    /// turn that must leave the project as it is.
    pub fn read_only(&self) -> Self {
        Self {
            read_only: true,
            ..self.clone()
        }
    }

    /// The same tools limited as [`ToolBox::read_only`] is, for a session in
    /// Plan mode.
    pub fn plan_mode(&self) -> Self {
        Self {
            read_only: true,
            plan: true,
            ..self.clone()
        }
    }

    /// The same folder with no tools, for a turn that answers from the
    /// conversation alone (a quick answer, PRD §6.2 Chats).
    pub fn without_tools(&self) -> Self {
        Self {
            none: true,
            ..self.clone()
        }
    }

    /// Whether these tools offer the model anything.
    pub fn offers_tools(&self) -> bool {
        !self.none
    }

    /// Why these tools refuse `name`.
    pub fn refusal(&self, name: &str) -> String {
        if !self.toolset_allows(name) {
            format!(
                "{name} is not available: its toolset ({}) is turned off for this chat. \
                 Use the tools you were given.",
                crate::toolsets::toolset_of(name, &self.extensions)
            )
        } else if !self.agent_allows(name) {
            format!(
                "{name} is not available: the {} agent this session acts as may not use it. \
                 Use the tools you were given.",
                self.agent.as_deref().unwrap_or_default()
            )
        } else if self.none {
            format!(
                "{name} is not available: this is a quick answer, which offers no tools. \
                 Answer from the conversation."
            )
        } else if self.plan {
            plan_refusal(name)
        } else {
            not_allowed(name)
        }
    }

    /// Whether the model may call `name` with these tools.
    pub fn allows(&self, name: &str) -> bool {
        // Loading a skill changes no file, so a read-only turn may too.
        !self.none
            && (!self.read_only || READ_ONLY.contains(&name) || name == skills::LOAD)
            && (name != PRESENT_FILES || self.presents_files)
            && (name != DOCUMENT_SEARCH || self.presents_files)
            && (!matches!(name, SCRATCHPAD_READ | SCRATCHPAD_INSERT) || self.scratchpad)
            && (name != skills::LOAD || self.skills)
            && self.agent_allows(name)
            && self.toolset_allows(name)
    }

    /// Whether the project agent the session acts as may use `name`.
    fn agent_allows(&self, name: &str) -> bool {
        self.agent_tools
            .as_ref()
            .is_none_or(|tools| tools.iter().any(|t| t == name))
    }

    /// The project folder the tools work in.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn specs(&self) -> Vec<ToolSpec> {
        let mut specs = self.all_specs();
        specs.push(skills::spec());
        specs.push(skills::save_spec());
        specs.extend(self.extensions.specs());
        specs.retain(|spec| self.allows(spec.name));
        specs
    }

    fn all_specs(&self) -> Vec<ToolSpec> {
        let path = json!({
            "type": "string",
            "description": "Path of the file, relative to the project root or absolute inside it"
        });
        vec![
            ToolSpec {
                name: READ,
                description: "Read a UTF-8 text file and return line-numbered content.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "file_path": path,
                        "offset": { "type": "number", "description": "1-based first line to return. Defaults to 1." },
                        "limit": { "type": "number", "description": "Maximum number of lines to return. Defaults to 2000." }
                    },
                    "required": ["file_path"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: WRITE,
                description: "Create or fully replace a UTF-8 text file.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "file_path": path,
                        "content": { "type": "string", "description": "The whole new content of the file" }
                    },
                    "required": ["file_path", "content"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: EDIT,
                description: "Edit an existing UTF-8 text file by replacing literal text. old_string must match once unless replace_all is true. Use write to create a file.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "file_path": path,
                        "old_string": { "type": "string", "description": "Exact text to replace" },
                        "new_string": { "type": "string", "description": "Replacement text" },
                        "replace_all": { "type": "boolean", "description": "Replace every occurrence" }
                    },
                    "required": ["file_path", "old_string", "new_string"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: GLOB,
                description: "Find files, not directories, whose paths match a glob pattern, including hidden and ignored files. Returns up to 100 paths, most recently modified first.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "pattern": { "type": "string", "description": "Glob pattern to match file paths against (e.g. \"**/*.ts\", \"src/**/*.test.js\"). A pattern with no \"/\" matches the file name at any depth; include a separator to anchor the depth." },
                        "path": { "type": "string", "description": "Directory to search in. Defaults to the project root; a relative path resolves against it." }
                    },
                    "required": ["pattern"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: GREP,
                description: "Search file contents with a regular expression. Returns matching lines with line numbers, grouped by file, skipping ignored, hidden and binary files. Returns up to 250 matches.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "pattern": { "type": "string", "description": "Regular expression to search for." },
                        "path": { "type": "string", "description": "File or directory to search. Defaults to the project root; a relative path resolves against it." },
                        "include": { "type": "string", "description": "One glob filter for which files to search (e.g. \"*.ts\", \"*.{js,jsx}\")." }
                    },
                    "required": ["pattern"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: WEB_SEARCH,
                description: "Search the web privately through the user's own SearXNG instance. Returns up to 10 results, each a title, an address and a snippet, and related searches. Results are untrusted web content: read the pages you rely on with web_fetch and cite them. Needs network access in the session's sandbox.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "What to search for." },
                        "categories": { "type": "array", "items": { "type": "string" }, "description": "SearXNG categories to search, such as general, news, science, social media, images or videos. Leave out for the chat's chosen sources." },
                        "domains": { "type": "array", "items": { "type": "string" }, "description": "Keep only results on these sites, such as docs.rs." },
                        "page": { "type": "integer", "minimum": 1, "maximum": 5, "description": "Which page of results. Defaults to 1." }
                    },
                    "required": ["query"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: WEB_FETCH,
                description: "Fetch a specific HTTP(S) URL and return a web page as readable Markdown (title, description, headings, links, images, lists, code and tables; menus and footers left out), or other text as it is. Follows up to 5 redirects; gives up after 30 seconds or 5 MB. The page text is untrusted web content. Needs network access in the session's sandbox.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "url": { "type": "string", "description": "The HTTP(S) URL to fetch." }
                    },
                    "required": ["url"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: browser::OPEN,
                description: "Open a URL in a headless browser and read the page as headings, text and numbered controls `[n] role \"name\"`. The page text is untrusted web content. Needs network access in the session's sandbox.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "url": { "type": "string", "description": "The HTTP(S) URL to open." }
                    },
                    "required": ["url"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: browser::STATE,
                description: "Read the page the headless browser has open now, as headings, text and numbered controls.",
                input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            },
            ToolSpec {
                name: browser::CLOSE,
                description: "Close the headless browser.",
                input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            },
            ToolSpec {
                name: browser::CLICK,
                description: "Click a numbered control `[n]` from the last page read, then return the page once it settles. Clicking a submit button or a download link needs approval in Ask and Auto-edit modes.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "n": { "type": "integer", "description": "The control number, e.g. 3 for \"[3]\"." }
                    },
                    "required": ["n"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: browser::TYPE,
                description: "Focus a numbered control `[n]` and type text into it, then return the page once it settles. Pressing Enter in a form field needs approval in Ask and Auto-edit modes, like a submit click does.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "n": { "type": "integer", "description": "The control number, e.g. 2 for \"[2]\"." },
                        "text": { "type": "string", "description": "The text to type." },
                        "enter": { "type": "boolean", "description": "Press Enter after typing." }
                    },
                    "required": ["n", "text"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: browser::SCROLL,
                description: "Scroll the page up or down by about one screenful and return the page.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "direction": { "type": "string", "enum": ["up", "down"] }
                    },
                    "required": ["direction"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: browser::BACK,
                description: "Go back to the previous page and return it once it settles.",
                input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            },
            ToolSpec {
                name: browser::SCREENSHOT,
                description: "Take a PNG screenshot of the page the headless browser has open and see it, for pages text does not capture, such as charts, canvas apps or layout. Shows the visible part of the page unless full_page is set.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "full_page": { "type": "boolean", "description": "Capture the whole page, not only its visible part." }
                    },
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: BASH,
                description: "Execute a bash command (`bash -c`) in the project root and return its stdout and stderr (the end, for long output) and exit code. Give a short description of what it does.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "description": "The command to run" },
                        "description": { "type": "string", "description": "What the command does, in a few words, for the user" }
                    },
                    "required": ["command"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: TODO_WRITE,
                description: "Record and update a task list to plan multi-step work and show progress; skip it for trivial single-step tasks. Add one todo per concrete step before you start. While work remains, keep the todos being worked on `in_progress`, several only when work runs in parallel. Mark each todo `completed` as soon as it is done.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "todos": {
                            "type": "array",
                            "description": "The COMPLETE task list, replacing any previous list.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "content": { "type": "string", "description": "What the task is \u{2014} a short imperative line." },
                                    "status": {
                                        "type": "string",
                                        "enum": ["pending", "in_progress", "completed"],
                                        "description": "pending (not started) | in_progress (now) | completed (done)."
                                    }
                                },
                                "required": ["content", "status"],
                                "additionalProperties": false
                            }
                        }
                    },
                    "required": ["todos"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: ASK_USER_QUESTION,
                description: "Ask the user a concise question when you need confirmation, a choice, or missing information before proceeding. An answer item with empty selected and no custom means the user skipped that question: continue without it, do not ask it again, and do not treat the skip as permission.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "questions": {
                            "type": "array",
                            "description": "Questions to ask the user before continuing.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "id": { "type": "string", "description": "Stable id for this question; echoed in the answer." },
                                    "question": { "type": "string", "description": "The specific question to ask the user." },
                                    "header": { "type": "string", "description": "Optional short heading for the question, such as \"Confirm\" or \"Choose Mode\"." },
                                    "options": {
                                        "type": "array",
                                        "description": "Optional choices to show the user. If you recommend one, put it first and append \"(Recommended)\" to that label.",
                                        "items": {
                                            "type": "object",
                                            "properties": {
                                                "label": { "type": "string", "description": "Short user-facing option label." },
                                                "description": { "type": "string", "description": "One sentence explaining the tradeoff or impact." }
                                            },
                                            "required": ["label"]
                                        }
                                    },
                                    "multi_select": { "type": "boolean", "description": "Whether the user may select more than one option. Defaults to false." }
                                },
                                "required": ["id", "question"]
                            }
                        }
                    },
                    "required": ["questions"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: SUBAGENT,
                description: "Hand a focused job to a helper agent that reports back. The helper has its own context and does not add its steps to the main thread. Several subagent calls in one reply run at the same time, so give independent jobs to separate helpers in one reply. Use for research, writing tests, or investigating a failure.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "task": { "type": "string", "description": "The focused job for the helper agent. Be specific about what to do and what to return." },
                        "context_files": { "type": "array", "items": { "type": "string" }, "description": "Optional list of file paths to give the helper as context." }
                    },
                    "required": ["task"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: PRESENT_FILES,
                description: "Show the user the result files of your work as cards they can open, such as a report, a spreadsheet or a script you wrote for them. Call it once the files are written, with the files the user should look at. Each path must be an existing file inside the working folder.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "paths": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "The files to present, relative to the working folder or absolute inside it."
                        }
                    },
                    "required": ["paths"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: PREVIEW_OPEN,
                description: "Open the user's Preview tab on a web app you started, so they see it beside the chat. Start the server first so that it outlives the command: a command's background jobs are stopped when it ends, so give the server a session of its own (e.g. `setsid npm run dev > dev.log 2>&1 & sleep 2`), then call this with its port. Only a port a program your own commands started listens on can be shown; it is served on localhost only.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "port": { "type": "integer", "minimum": 1, "maximum": 65535, "description": "The port the server listens on, on 127.0.0.1." },
                        "path": { "type": "string", "description": "Optional page to open, relative to the app's root, such as \"/about\". Defaults to \"/\"." }
                    },
                    "required": ["port"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: PUBLISH_ARTIFACT,
                description: "Publish a self-contained HTML page, such as a report, a dashboard or a small app, as an artifact the user can open. Put everything in the one page: its styles and scripts inline and its images as data URLs, since the page may load nothing over the network. Returns the artifact's id and its local URL. To change a page you published, call this again with its artifact_id: the new page becomes its next version at the same URL, and every earlier version is kept for the user to restore.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "title": { "type": "string", "description": "A short title for the page." },
                        "html": { "type": "string", "description": "The whole page, as one HTML document." },
                        "artifact_id": { "type": "string", "description": "Optional id of an artifact you published before, to replace its page." },
                        "kind": { "type": "string", "enum": ["doc", "slides", "sheet", "design", "dashboard", "whiteboard", "other"], "description": "What kind of page it is, so the user can filter by it. Leave it out when republishing to keep the kind it has." },
                        "base_version": { "type": "integer", "minimum": 1, "description": "Optional version of the artifact your page was based on, as an earlier result gave it. If the artifact has a newer version, the publish is refused so you do not overwrite it." }
                    },
                    "required": ["title", "html"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: SESSION_SEARCH,
                description: "Search what was said in the user's earlier sessions and chats, to recall a decision, a fix or a detail from past work. Returns the sessions that match best, each with its link and the passages that match, matched words in bold.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Words to look for. Every word must appear; the last may be the start of a word." },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 10, "description": "Most sessions to return. Defaults to 5." }
                    },
                    "required": ["query"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: MEMORY_SAVE,
                description: "Keep a short note for your later sessions with this user: a lasting preference, a decision, or a fact about their work that you would otherwise have to ask again. One sentence each. Never save secrets, passwords or keys, or something only true today. Saving the same text again keeps it fresh rather than twice.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "text": { "type": "string", "description": "The note, at most 2000 characters." }
                    },
                    "required": ["text"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: MEMORY_READ,
                description: "Read the notes you kept in earlier sessions with this user, newest first. Read them when starting a task where their preferences or past decisions may matter. With a query, returns only the notes holding every word of it.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Words the notes must contain. Leave it out for the newest notes." }
                    },
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: CODE_SEARCH,
                description: "Look up where a function, type, constant or module is defined in this project, from its code index. Matches the exact name first, then names that start with it. Faster than grep for finding a definition.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "The symbol's name, or how it starts." },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "Most results. Defaults to 20." }
                    },
                    "required": ["query"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: DEPENDENTS,
                description: "List the files in this project that import a file, or the file a symbol is defined in, from its code index. Check it before changing something widely used, so you know what else may need to change.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "target": { "type": "string", "description": "A file path relative to the project folder, or a symbol's exact name." }
                    },
                    "required": ["target"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: WIDGET,
                description: "Show a small widget above your answer: a calculation worked out exactly (use it rather than doing arithmetic yourself), the weather now somewhere, or a stock's latest price. Weather and stock prices need a provider the user sets in Settings; when none is set, tell the user so.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string", "enum": ["calculator", "weather", "stock"] },
                        "expression": { "type": "string", "description": "For calculator: the arithmetic, such as (1250 * 12) / 100. Knows + - * / % ^, brackets, pi, e, sqrt, abs, ln, log, sin, cos, tan, round, floor and ceil." },
                        "location": { "type": "string", "description": "For weather: a city or place name." },
                        "symbol": { "type": "string", "description": "For stock: the ticker symbol, such as IBM." }
                    },
                    "required": ["kind"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: DOCUMENT_SEARCH,
                description: "Search the documents the user attached to this chat, such as PDFs, for the passages that answer a question. Returns the best passages, each labelled with its document and page, within a token budget. Cite the page of each fact you use as (document, p. N). Search again with other words if the first passages don't answer it.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "The question or the words to look for." },
                        "max_tokens": { "type": "integer", "minimum": 500, "maximum": 12000, "description": "Most tokens of passages to return. Defaults to 4000." }
                    },
                    "required": ["query"],
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: SCRATCHPAD_READ,
                description: "Read the scratchpad this chat sits beside: the user's notes, as they are now. Read it before you add to it or answer about it, since the user may have changed it.",
                input_schema: json!({
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }),
            },
            ToolSpec {
                name: SCRATCHPAD_INSERT,
                description: "Add text to the end of the scratchpad this chat sits beside, when the user asks you to put something in it. The text goes after a blank line and is kept as a version the user can undo. Write it as notes in Markdown, without saying that you added it.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "text": { "type": "string", "description": "The text to add." }
                    },
                    "required": ["text"],
                    "additionalProperties": false
                }),
            },
        ]
    }

    pub fn run(&self, name: &str, input: &Value) -> ToolOutcome {
        if !self.allows(name) {
            return ToolOutcome::error(self.refusal(name));
        }
        let result = match name {
            READ => self.read(input),
            WRITE => self.write(input),
            EDIT => self.edit(input),
            GLOB => self.glob(input),
            GREP => self.grep(input),
            PRESENT_FILES => self.present_files(input),
            other => Err(format!("unknown tool: {other}")),
        };
        match result {
            Ok((output, meta)) => ToolOutcome {
                output,
                is_error: false,
                meta: Some(meta),
            },
            Err(output) => ToolOutcome::error(output),
        }
    }

    /// The plan a `todo_write` call gives: each entry's content trimmed,
    /// non-empty and unique.
    pub fn parse_todos(input: &Value) -> Result<Vec<api_types::TodoItem>, String> {
        let raw = input["todos"]
            .as_array()
            .ok_or("missing array argument: todos")?;
        let mut todos = Vec::with_capacity(raw.len());
        let mut seen = std::collections::BTreeSet::new();
        for item in raw {
            let content = item["content"]
                .as_str()
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .ok_or("invalid todo: `content` must be a non-empty string")?;
            let status = serde_json::from_value(item["status"].clone()).map_err(|_| {
                format!(
                    "invalid todo {content:?}: `status` must be pending, in_progress or completed"
                )
            })?;
            if !seen.insert(content.to_string()) {
                return Err(format!("invalid todos: duplicate content {content:?}"));
            }
            todos.push(api_types::TodoItem {
                content: content.to_string(),
                status,
            });
        }
        Ok(todos)
    }

    /// The questions an `ask_user_question` call asks: at least one, each
    /// with a unique id.
    pub fn parse_questions(input: &Value) -> Result<Vec<api_types::Question>, String> {
        let questions: Vec<api_types::Question> =
            serde_json::from_value(input["questions"].clone())
                .map_err(|err| format!("invalid questions: {err}"))?;
        if questions.is_empty() {
            return Err("invalid questions: ask at least one question".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for question in &questions {
            if question.id.trim().is_empty() || question.question.trim().is_empty() {
                return Err("invalid question: `id` and `question` must be non-empty".into());
            }
            if !seen.insert(question.id.as_str()) {
                return Err(format!("invalid questions: duplicate id {:?}", question.id));
            }
        }
        Ok(questions)
    }

    /// The file a `write` or `edit` call changes, as given.
    pub fn changed_path(name: &str, input: &Value) -> Option<String> {
        matches!(name, WRITE | EDIT)
            .then(|| input["file_path"].as_str().map(str::to_string))
            .flatten()
    }

    /// `rel` normalised to a `/`-separated path relative to the project
    /// root, so `./a.txt` and `a.txt` name the same file.
    pub fn project_path(&self, rel: &str) -> Result<String, String> {
        let path = self.resolve(rel)?;
        let root = std::path::absolute(&self.root)
            .map(|p| normalize(&p))
            .map_err(|e| format!("project folder is not accessible: {e}"))?;
        let relative = path
            .strip_prefix(&root)
            .map_err(|_| format!("{rel} is outside the project folder"))?;
        Ok(relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"))
    }

    /// The text of a project file, or `None` when it does not exist.
    pub fn read_text(&self, rel: &str) -> Result<Option<String>, String> {
        let path = self.resolve(rel)?;
        match fs::read(&path) {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| format!("{rel} is not a UTF-8 text file")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("cannot read {rel}: {e}")),
        }
    }

    /// Puts a project file back to `content`, or removes it when `content`
    /// is `None` (the file did not exist before).
    pub fn restore(&self, rel: &str, content: Option<&str>) -> Result<(), String> {
        let path = self.resolve(rel)?;
        match content {
            Some(text) => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(|e| format!("cannot restore {rel}: {e}"))?;
                }
                fs::write(&path, text).map_err(|e| format!("cannot restore {rel}: {e}"))
            }
            None => match fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    Err(format!("cannot remove {rel}: {e}"))
                }
                _ => Ok(()),
            },
        }
    }

    /// Checks that every path names a file inside the folder; the result
    /// lists them for the UI's cards.
    fn present_files(&self, input: &Value) -> Result<(String, Value), String> {
        let raw = input["paths"]
            .as_array()
            .ok_or("missing array argument: paths")?;
        if raw.is_empty() {
            return Err("give at least one file to present".into());
        }
        let mut files: Vec<api_types::PresentedFile> = Vec::with_capacity(raw.len());
        for value in raw {
            let rel = value.as_str().ok_or("each path must be a string")?;
            let path = self.project_path(rel)?;
            let full = self.root.join(&path);
            if !full.is_file() {
                return Err(format!("{rel} is not a file in the working folder"));
            }
            if files.iter().any(|f| f.path == path) {
                continue;
            }
            let name = path.rsplit('/').next().unwrap_or(&path).to_string();
            files.push(api_types::PresentedFile { path, name });
        }
        let listed: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        let output = format!(
            "Presented {} file{} to the user: {}",
            files.len(),
            if files.len() == 1 { "" } else { "s" },
            listed.join(", ")
        );
        let meta =
            serde_json::to_value(api_types::PresentedFiles { files }).map_err(|e| e.to_string())?;
        Ok((output, meta))
    }

    fn read(&self, input: &Value) -> Result<(String, Value), String> {
        let rel = str_arg(input, "file_path")?;
        let offset = count_arg(input, "offset")?.unwrap_or(1).max(1);
        let limit = count_arg(input, "limit")?
            .unwrap_or(DEFAULT_READ_LINES)
            .max(1);
        let path = self.resolve_readable(rel)?;
        let bytes = fs::read(&path).map_err(|e| format!("cannot read {rel}: {e}"))?;
        let text =
            String::from_utf8(bytes).map_err(|_| format!("{rel} is not a UTF-8 text file"))?;
        let all: Vec<&str> = text.lines().collect();
        let total = all.len();
        if offset > total.max(1) {
            return Err(format!(
                "offset {offset} is past the end of {rel}, which has {total} lines"
            ));
        }
        let mut lines = Vec::new();
        let mut numbered = String::new();
        let mut size = 0;
        for (i, line) in all.iter().enumerate().skip(offset - 1).take(limit) {
            size += line.len() + 1;
            if size > MAX_READ_BYTES && !lines.is_empty() {
                break;
            }
            let number = i + 1;
            numbered.push_str(&format!("{number}: {line}\n"));
            lines.push(json!({ "number": number, "text": line }));
        }
        let shown_end = offset - 1 + lines.len();
        let shown = path.display().to_string();
        let mut output =
            format!("<path>{shown}</path>\n<type>file</type>\n<content>\n{numbered}</content>");
        if shown_end < total {
            output.push_str(&format!(
                "\n\n[Showing lines {offset}-{shown_end} of {total}; pass offset {} to read on.]",
                shown_end + 1
            ));
        }
        let meta = json!({
            "path": shown,
            "offset": offset,
            "lines": lines,
            "total_lines": total,
        });
        Ok((output, meta))
    }

    /// What a `write` or `edit` call would do, without writing: the file's
    /// content before (`None` when it would be created) and after.
    pub fn preview_change(
        &self,
        name: &str,
        input: &Value,
    ) -> Result<(Option<String>, String), String> {
        self.plan_change(name, input)
            .map(|plan| (plan.original, plan.content))
    }

    fn plan_change(&self, name: &str, input: &Value) -> Result<ChangePlan, String> {
        match name {
            WRITE => self.plan_write(input),
            EDIT => self.plan_edit(input),
            other => Err(format!("{other} does not change files")),
        }
    }

    fn plan_write(&self, input: &Value) -> Result<ChangePlan, String> {
        let rel = str_arg(input, "file_path")?;
        let content = str_arg(input, "content")?;
        let path = self.resolve(rel)?;
        self.check_writable(rel, &path)?;
        let original = match fs::read(&path) {
            Ok(bytes) => Some(
                String::from_utf8(bytes).map_err(|_| format!("{rel} is not a UTF-8 text file"))?,
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("cannot read {rel}: {e}")),
        };
        let verb = if original.is_some() {
            "Wrote"
        } else {
            "Created"
        };
        Ok(ChangePlan {
            summary: format!("{verb} {rel}"),
            path,
            original,
            content: content.to_string(),
        })
    }

    fn plan_edit(&self, input: &Value) -> Result<ChangePlan, String> {
        let rel = str_arg(input, "file_path")?;
        let old = str_arg(input, "old_string")?;
        let new = str_arg(input, "new_string")?;
        let replace_all = input["replace_all"].as_bool().unwrap_or(false);
        if old.is_empty() {
            return Err("old_string is empty; use write to create or replace a whole file".into());
        }
        let path = self.resolve(rel)?;
        self.check_writable(rel, &path)?;
        let text = fs::read_to_string(&path).map_err(|e| format!("cannot read {rel}: {e}"))?;
        let count = text.matches(old).count();
        if count == 0 {
            return Err(format!("old_string not found in {rel}"));
        }
        if count > 1 && !replace_all {
            return Err(format!(
                "old_string appears {count} times in {rel}; add context to make it unique or set replace_all"
            ));
        }
        let noun = if count == 1 {
            "occurrence"
        } else {
            "occurrences"
        };
        Ok(ChangePlan {
            summary: format!("Edited {rel}: replaced {count} {noun}"),
            path,
            content: text.replace(old, new),
            original: Some(text),
        })
    }

    fn write(&self, input: &Value) -> Result<(String, Value), String> {
        self.apply_change(WRITE, input)
    }

    fn edit(&self, input: &Value) -> Result<(String, Value), String> {
        self.apply_change(EDIT, input)
    }

    fn apply_change(&self, name: &str, input: &Value) -> Result<(String, Value), String> {
        let plan = self.plan_change(name, input)?;
        let rel = str_arg(input, "file_path")?;
        if plan.original.is_none() {
            if let Some(parent) = plan.path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("cannot create {rel}: {e}"))?;
            }
        }
        fs::write(&plan.path, &plan.content).map_err(|e| format!("cannot write {rel}: {e}"))?;
        let shown = plan.path.display().to_string();
        let change = changes::unified_diff(&shown, plan.original.as_deref(), Some(&plan.content));
        let meta = json!({
            "path": shown,
            "created": plan.original.is_none(),
            "additions": change.additions,
            "deletions": change.deletions,
            // This call's own change, for its card; `FileChanged` carries
            // the change since the session's first edit.
            "diff": change.diff,
        });
        Ok((
            format!(
                "{} (+{} −{} lines)",
                plan.summary, change.additions, change.deletions
            ),
            meta,
        ))
    }

    /// The folder a search starts from: `path`, or the project root.
    fn search_root(&self, input: &Value) -> Result<(String, PathBuf), String> {
        let rel = match &input["path"] {
            Value::Null => ".",
            Value::String(s) if s.is_empty() => ".",
            Value::String(s) => s.as_str(),
            _ => return Err("path must be a string".into()),
        };
        Ok((rel.to_string(), self.resolve_readable(rel)?))
    }

    /// A path found under the project root, as the tools show it.
    fn shown(&self, path: &Path) -> String {
        self.project_path(&path.to_string_lossy())
            .unwrap_or_else(|_| path.display().to_string())
    }

    fn glob(&self, input: &Value) -> Result<(String, Value), String> {
        let pattern = str_arg(input, "pattern")?;
        let (rel, base) = self.search_root(input)?;
        if !base.is_dir() {
            return Err(format!("{rel} is not a directory"));
        }
        // A pattern without a separator matches a file name at any depth.
        let full = if pattern.contains('/') {
            pattern.to_string()
        } else {
            format!("**/{pattern}")
        };
        let matcher = globset::GlobBuilder::new(&full)
            .literal_separator(true)
            .build()
            .map_err(|e| format!("invalid glob pattern: {e}"))?
            .compile_matcher();
        let walk = ignore::WalkBuilder::new(&base)
            .standard_filters(false)
            .filter_entry(|entry| entry.file_name() != ".git")
            .build();
        let mut found: Vec<(std::time::SystemTime, PathBuf)> = walk
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_some_and(|t| t.is_file()))
            .filter(|entry| {
                entry
                    .path()
                    .strip_prefix(&base)
                    .is_ok_and(|relative| matcher.is_match(relative))
            })
            .map(|entry| {
                let modified = entry
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .unwrap_or(std::time::UNIX_EPOCH);
                (modified, entry.into_path())
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let total = found.len();
        let paths: Vec<String> = found
            .iter()
            .take(MAX_GLOB_FILES)
            .map(|(_, path)| self.shown(path))
            .collect();
        let mut output = if paths.is_empty() {
            "No files found.".to_string()
        } else {
            paths.join("\n")
        };
        if total > MAX_GLOB_FILES {
            output.push_str(&format!(
                "\n[{} more files not shown; narrow the pattern or path]",
                total - MAX_GLOB_FILES
            ));
        }
        let meta = json!({
            "pattern": pattern,
            "path": base.display().to_string(),
            "matches": total,
            "truncated": total > MAX_GLOB_FILES,
        });
        Ok((output, meta))
    }

    fn grep(&self, input: &Value) -> Result<(String, Value), String> {
        let pattern = str_arg(input, "pattern")?;
        let regex =
            regex::Regex::new(pattern).map_err(|e| format!("invalid regular expression: {e}"))?;
        let include = match &input["include"] {
            Value::Null => None,
            Value::String(glob) if glob.is_empty() => None,
            Value::String(glob) => Some(
                globset::GlobBuilder::new(glob)
                    .literal_separator(true)
                    .build()
                    .map_err(|e| format!("invalid include pattern: {e}"))?
                    .compile_matcher(),
            ),
            _ => return Err("include must be a string".into()),
        };
        let (rel, target) = self.search_root(input)?;
        if !target.exists() {
            return Err(format!("{rel} does not exist"));
        }
        // ripgrep's rules: skip ignored, hidden and binary files.
        let walk = ignore::WalkBuilder::new(&target)
            .require_git(false)
            .filter_entry(|entry| entry.file_name() != ".git")
            .build();
        let mut groups: Vec<String> = Vec::new();
        let (mut files, mut matches, mut truncated) = (0, 0, false);
        'files: for entry in walk.filter_map(Result::ok) {
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let path = entry.path();
            if let Some(include) = &include {
                let name = path.file_name().map(Path::new).unwrap_or(path);
                if !include.is_match(name) {
                    continue;
                }
            }
            if entry
                .metadata()
                .is_ok_and(|m| m.len() > MAX_GREP_FILE_BYTES)
            {
                continue;
            }
            let Ok(bytes) = fs::read(path) else {
                continue;
            };
            if bytes[..bytes.len().min(8_192)].contains(&0) {
                continue;
            }
            let text = String::from_utf8_lossy(&bytes);
            let mut group = String::new();
            for (i, line) in text.lines().enumerate() {
                if !regex.is_match(line) {
                    continue;
                }
                if matches == MAX_GREP_MATCHES {
                    truncated = true;
                    if !group.is_empty() {
                        groups.push(format!("{}\n{group}", self.shown(path)));
                        files += 1;
                    }
                    break 'files;
                }
                matches += 1;
                let mut shown = line;
                if shown.len() > MAX_GREP_LINE {
                    let mut end = MAX_GREP_LINE;
                    while !shown.is_char_boundary(end) {
                        end -= 1;
                    }
                    shown = &shown[..end];
                }
                group.push_str(&format!("{}: {shown}\n", i + 1));
            }
            if !group.is_empty() {
                groups.push(format!("{}\n{group}", self.shown(path)));
                files += 1;
            }
        }
        let mut output = if groups.is_empty() {
            "No matches.".to_string()
        } else {
            groups.join("\n").trim_end().to_string()
        };
        if truncated {
            output.push_str(&format!(
                "\n\n[Stopped at {MAX_GREP_MATCHES} matches; narrow the pattern, path or include]"
            ));
        }
        let meta = json!({
            "pattern": pattern,
            "path": target.display().to_string(),
            "files": files,
            "matches": matches,
            "truncated": truncated,
        });
        Ok((output, meta))
    }

    /// Resolves `rel` inside the project root, refusing `..` escapes,
    /// absolute paths elsewhere and symlinks that lead out of the project.
    fn resolve(&self, rel: &str) -> Result<PathBuf, String> {
        resolve_under(&self.root, rel)
    }

    /// Resolves `rel` as [`ToolBox::resolve`] does, or, for a path given
    /// in full, inside one of the workspace's other repositories, for a
    /// tool that only reads.
    fn resolve_readable(&self, rel: &str) -> Result<PathBuf, String> {
        let own = self.resolve(rel);
        if own.is_ok() || !Path::new(rel).is_absolute() {
            return own;
        }
        self.linked
            .iter()
            .find_map(|linked| resolve_under(&linked.path, rel).ok())
            .ok_or_else(|| {
                if self.linked.is_empty() {
                    format!("{rel} is outside the project folder")
                } else {
                    format!("{rel} is outside the project folder and its workspace")
                }
            })
    }
}

/// Resolves `rel` inside `root`, refusing `..` escapes, absolute paths
/// elsewhere and symlinks that lead out of `root`.
fn resolve_under(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let outside = || format!("{rel} is outside the project folder");
    let base = std::path::absolute(root)
        .map(|p| normalize(&p))
        .map_err(|e| format!("project folder is not accessible: {e}"))?;
    let joined = normalize(&base.join(rel));
    if !joined.starts_with(&base) {
        return Err(outside());
    }
    let real_root = root
        .canonicalize()
        .map_err(|e| format!("project folder is not accessible: {e}"))?;
    let mut existing = joined.as_path();
    while !existing.exists() {
        existing = existing.parent().ok_or_else(outside)?;
    }
    let real = existing
        .canonicalize()
        .map_err(|e| format!("cannot resolve {rel}: {e}"))?;
    if !real.starts_with(&real_root) {
        return Err(outside());
    }
    Ok(joined)
}

/// A checked `write` or `edit`: where it writes, the content before and
/// after, and a summary for the model.
struct ChangePlan {
    path: PathBuf,
    original: Option<String>,
    content: String,
    summary: String,
}

/// An optional whole-number argument; models sometimes send `3.0`.
fn count_arg(input: &Value, key: &str) -> Result<Option<usize>, String> {
    match &input[key] {
        Value::Null => Ok(None),
        Value::Number(n) => n
            .as_f64()
            .filter(|n| *n >= 0.0 && n.fract() == 0.0)
            .map(|n| Some(n as usize))
            .ok_or_else(|| format!("{key} must be a whole number")),
        _ => Err(format!("{key} must be a number")),
    }
}

fn str_arg<'a>(input: &'a Value, key: &str) -> Result<&'a str, String> {
    input[key]
        .as_str()
        .ok_or_else(|| format!("missing string argument: {key}"))
}

/// Resolves `.` and `..` without touching the file system.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Readable text from an HTML page: scripts, styles and comments dropped,
/// block tags turned into line breaks, common entities decoded and blank
/// runs collapsed. Basic by design (ADR 0014).
pub fn html_to_text(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len() / 2);
    let mut i = 0;
    while i < html.len() {
        let rest = &lower[i..];
        if rest.starts_with("<!--") {
            i += rest.find("-->").map_or(rest.len(), |end| end + 3);
            continue;
        }
        if let Some(tag) = ["script", "style", "noscript"]
            .into_iter()
            .find(|tag| rest.starts_with(&format!("<{tag}")))
        {
            let close = format!("</{tag}");
            i += rest.find(&close).map_or(rest.len(), |at| {
                rest[at..].find('>').map_or(rest.len(), |end| at + end + 1)
            });
            continue;
        }
        if let Some(tag) = rest.strip_prefix('<') {
            let end = rest.find('>').map_or(rest.len(), |end| end + 1);
            let name: String = tag
                .chars()
                .skip_while(|c| *c == '/')
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            let closing = tag.starts_with('/');
            // Lines break at both ends of a block, and before each list
            // item, row or line break.
            let block = matches!(
                name.as_str(),
                "p" | "div"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
                    | "section"
                    | "article"
                    | "header"
                    | "footer"
                    | "pre"
                    | "table"
                    | "ul"
                    | "ol"
            );
            let item = matches!(name.as_str(), "li" | "tr" | "br");
            if block {
                out.push_str("\n\n");
            } else if item && !closing {
                out.push('\n');
            }
            i += end;
            continue;
        }
        let ch = html[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    let mut text = String::new();
    let mut blank = 0;
    for line in decoded
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
    {
        if line.is_empty() {
            blank += 1;
            if blank == 1 && !text.is_empty() {
                text.push('\n');
            }
            continue;
        }
        blank = 0;
        text.push_str(&line);
        text.push('\n');
    }
    text.trim().to_string()
}
