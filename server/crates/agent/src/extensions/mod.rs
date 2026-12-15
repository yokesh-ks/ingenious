//! Extensions (PRD §6.1 MCP tools; ADR 0019): tools that come from outside
//! Ingenious's core. The agent offers them beside its built-in tools, in
//! every request that may use tools, under the same approval rules.
//!
//! Each MCP server the user configures is connected here and keeps its
//! connection until it is changed, removed or reloaded. A server that fails
//! to start contributes no tools, and a session works without it; one that
//! fails on a reload keeps its earlier connection in use.

pub mod mcp;

use std::{
    collections::{BTreeMap, HashSet},
    sync::{Arc, Mutex, OnceLock},
};

use api_types::{ExtensionState, ExtensionToolInfo};

use crate::tools::ToolSpec;

/// The prefix of every tool an MCP server adds.
pub const MCP_PREFIX: &str = "mcp__";
/// The longest tool name model APIs accept.
const MAX_TOOL_NAME: usize = 64;

/// How a tool an extension adds is run.
#[derive(Clone)]
pub enum ToolSource {
    /// Tool `tool` of the MCP server `client` is connected to.
    Mcp {
        client: Arc<mcp::McpClient>,
        tool: String,
    },
}

/// A tool an extension adds, under the name the model sees.
#[derive(Clone)]
pub struct ExtensionTool {
    pub spec: ToolSpec,
    pub source: ToolSource,
}

/// The tools extensions add, as one model request sees them.
#[derive(Clone, Default)]
pub struct ExtensionTools(Arc<Vec<ExtensionTool>>);

impl std::fmt::Debug for ExtensionTools {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|t| t.spec.name))
            .finish()
    }
}

impl ExtensionTools {
    pub fn specs(&self) -> impl Iterator<Item = ToolSpec> + '_ {
        self.0.iter().map(|tool| tool.spec.clone())
    }

    pub fn get(&self, name: &str) -> Option<&ExtensionTool> {
        self.0.iter().find(|tool| tool.spec.name == name)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// An MCP server as the user configured it, its sign-in filled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerConfig {
    /// Stable and short; it names the server's tools (`mcp__<id>__<tool>`).
    pub id: String,
    pub name: String,
    pub transport: mcp::Transport,
}

/// Where an extension stands now, for Settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub state: ExtensionState,
    /// Why it failed. Beside [`ExtensionState::Ready`], why the last start
    /// failed while the earlier one stays in use.
    pub error: Option<String>,
    pub tools: Vec<ExtensionToolInfo>,
}

struct McpEntry {
    config: McpServerConfig,
    state: ExtensionState,
    error: Option<String>,
    tools: Vec<ExtensionTool>,
    /// Counts starts, so a start that finishes after a newer one, or after
    /// the server was removed, changes nothing.
    generation: u64,
}

/// The extensions the agent has, shared by every clone.
#[derive(Clone, Default)]
pub struct Extensions {
    mcp: Arc<Mutex<BTreeMap<String, McpEntry>>>,
}

impl Extensions {
    /// Starts (or restarts) the MCP server `config` describes and waits
    /// until it is connected or has failed. Its earlier connection serves
    /// until the new one is ready, and stays in use if the new one fails.
    pub async fn connect_mcp(&self, config: McpServerConfig) -> Status {
        let generation = self.begin(&config);
        self.finish(config, generation).await
    }

    /// Like [`Extensions::connect_mcp`], without waiting: the status says
    /// the server is starting, so Settings can list it at once.
    pub fn start_mcp(&self, config: McpServerConfig) -> Status {
        let generation = self.begin(&config);
        let status = self.mcp_status(&config.id).expect("just registered");
        let this = self.clone();
        tokio::spawn(async move { this.finish(config, generation).await });
        status
    }

    /// Records that `config` is starting and returns the number of this
    /// start.
    fn begin(&self, config: &McpServerConfig) -> u64 {
        let mut all = self.mcp.lock().unwrap();
        let entry = all.entry(config.id.clone()).or_insert_with(|| McpEntry {
            config: config.clone(),
            state: ExtensionState::Starting,
            error: None,
            tools: Vec::new(),
            generation: 0,
        });
        entry.config = config.clone();
        entry.generation += 1;
        if entry.tools.is_empty() {
            entry.state = ExtensionState::Starting;
            entry.error = None;
        }
        entry.generation
    }

    async fn finish(&self, config: McpServerConfig, generation: u64) -> Status {
        let connected = mcp::McpClient::connect(&config.transport).await;
        let mut all = self.mcp.lock().unwrap();
        let Some(entry) = all
            .get_mut(&config.id)
            .filter(|e| e.generation == generation)
        else {
            return Status {
                state: ExtensionState::Failed,
                error: Some("the server was changed or removed while it started".into()),
                tools: Vec::new(),
            };
        };
        match connected {
            Ok(client) => {
                entry.tools = mcp_tools(&config.id, Arc::new(client));
                entry.state = ExtensionState::Ready;
                entry.error = None;
            }
            Err(err) => {
                // A server that worked before keeps working.
                entry.state = if entry.tools.is_empty() {
                    ExtensionState::Failed
                } else {
                    ExtensionState::Ready
                };
                entry.error = Some(err);
            }
        }
        status(entry)
    }

    /// Waits until no MCP server is still starting, so a run that cannot
    /// wait for the next request, such as `ingenious exec`, sees every
    /// server that connects. Each start gives up within a bounded time.
    pub async fn started(&self) {
        loop {
            let starting = {
                let all = self.mcp.lock().unwrap();
                all.values().any(|e| e.state == ExtensionState::Starting)
            };
            if !starting {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }

    /// Disconnects the MCP server `id`, stopping a local one.
    pub fn remove_mcp(&self, id: &str) {
        self.mcp.lock().unwrap().remove(id);
    }

    pub fn mcp_status(&self, id: &str) -> Option<Status> {
        self.mcp.lock().unwrap().get(id).map(status)
    }

    /// The MCP servers configured, by id.
    pub fn mcp_configs(&self) -> Vec<McpServerConfig> {
        let all = self.mcp.lock().unwrap();
        all.values().map(|e| e.config.clone()).collect()
    }

    /// The tools every extension adds now. A name two extensions share
    /// goes to the first.
    pub fn tools(&self) -> ExtensionTools {
        let mut seen = HashSet::new();
        let all = self.mcp.lock().unwrap();
        let tools = all
            .values()
            .flat_map(|e| e.tools.iter())
            .filter(|t| seen.insert(t.spec.name))
            .cloned()
            .collect();
        ExtensionTools(Arc::new(tools))
    }
}

fn status(entry: &McpEntry) -> Status {
    Status {
        state: entry.state,
        error: entry.error.clone(),
        tools: entry
            .tools
            .iter()
            .map(|tool| ExtensionToolInfo {
                name: match &tool.source {
                    ToolSource::Mcp { tool, .. } => tool.clone(),
                },
                offered_as: tool.spec.name.to_string(),
                description: tool.spec.description.to_string(),
            })
            .collect(),
    }
}

/// The tools `client`'s server lists, named for the model.
fn mcp_tools(server: &str, client: Arc<mcp::McpClient>) -> Vec<ExtensionTool> {
    client
        .tools()
        .iter()
        .map(|tool| ExtensionTool {
            spec: ToolSpec {
                name: intern(&tool_name(MCP_PREFIX, server, &tool.name)),
                description: intern(&tool.description),
                input_schema: tool.input_schema.clone(),
            },
            source: ToolSource::Mcp {
                client: client.clone(),
                tool: tool.name.clone(),
            },
        })
        .collect()
}

/// `<prefix><owner>__<tool>`, with characters model APIs refuse in a tool
/// name replaced and cut to the length they accept.
pub fn tool_name(prefix: &str, owner: &str, tool: &str) -> String {
    let clean = |text: &str| -> String {
        text.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    let mut name = format!("{prefix}{}__{}", clean(owner), clean(tool));
    name.truncate(MAX_TOOL_NAME);
    name
}

/// `text` for as long as the process runs. A [`ToolSpec`] holds static
/// text because the built-in tools are constants; each distinct name or
/// description an extension brings is kept once, however often it reloads.
fn intern(text: &str) -> &'static str {
    static SEEN: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut seen = SEEN.get_or_init(Default::default).lock().unwrap();
    if let Some(found) = seen.get(text) {
        return found;
    }
    let kept: &'static str = Box::leak(text.to_owned().into_boxed_str());
    seen.insert(kept);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_name_is_namespaced_cleaned_and_cut_to_fit() {
        assert_eq!(
            tool_name(MCP_PREFIX, "docs", "search.pages"),
            "mcp__docs__search_pages"
        );
        assert_eq!(tool_name(MCP_PREFIX, "a", &"x".repeat(100)).len(), 64);
    }

    #[test]
    fn interned_text_is_kept_once() {
        let a = intern(&String::from("a description"));
        let b = intern(&String::from("a description"));
        assert!(std::ptr::eq(a, b));
    }
}
