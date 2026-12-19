//! Extensions (PRD §6.1 MCP tools, §6.2 Plugin architecture; ADRs 0019 and
//! 0020): tools that come from outside Ingenious's core. The agent offers
//! them beside its built-in tools, in every request that may use tools,
//! under the same approval rules. Plugins can also add model providers,
//! registered beside the built-in ones.
//!
//! Plugins are loaded from the plugins folder; one that fails to load adds
//! nothing, and the agent keeps working with the rest. Each MCP server the
//! user configures is connected here and keeps its connection until it is
//! changed, removed or reloaded. A server that fails
//! to start contributes no tools, and a session works without it; one that
//! fails on a reload keeps its earlier connection in use.

pub mod mcp;
pub mod plugins;
pub mod provider;
pub mod rpc;

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};

use api_types::{ExtensionState, ExtensionToolInfo};

use crate::providers::Providers;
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
    /// Tool `tool` of the plugin in `dir`, run as `command` in the
    /// session's sandbox.
    Plugin {
        dir: PathBuf,
        tool: String,
        command: Vec<String>,
    },
    /// Tool `tool` of the program connected over the RPC tool bridge.
    Rpc {
        bridge: Arc<rpc::RpcBridge>,
        tool: String,
    },
}

impl ToolSource {
    /// The extension's own name for the tool.
    pub fn tool(&self) -> &str {
        match self {
            ToolSource::Mcp { tool, .. }
            | ToolSource::Plugin { tool, .. }
            | ToolSource::Rpc { tool, .. } => tool,
        }
    }
}

/// A tool an extension adds, under the name the model sees.
#[derive(Clone)]
pub struct ExtensionTool {
    pub spec: ToolSpec,
    pub source: ToolSource,
    /// The toolset it belongs to, such as `mcp:github` (#526).
    pub toolset: &'static str,
    /// Asked about before every call in every approval mode (#583).
    pub always_ask: bool,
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

/// A plugin as Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginStatus {
    pub id: String,
    pub name: String,
    pub description: String,
    pub dir: PathBuf,
    pub status: Status,
    pub providers: Vec<PluginProviderInfo>,
    /// What its package manifest says it may do (#525).
    pub permissions: Vec<String>,
    /// Its package id and version, when it was installed as a package or
    /// carries a package manifest.
    pub package: Option<(String, String)>,
    /// How many hooks it runs.
    pub hooks: usize,
}

/// A model provider a plugin adds, as Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginProviderInfo {
    /// The id it is registered under.
    pub id: String,
    pub name: String,
    /// Its models' names.
    pub models: Vec<String>,
}

struct PluginEntry {
    dir: PathBuf,
    /// The plugin in use, if one loaded.
    plugin: Option<plugins::Plugin>,
    error: Option<String>,
    tools: Vec<ExtensionTool>,
}

#[derive(Default)]
struct PluginState {
    folder: Option<PathBuf>,
    /// The plugins installed as packages that may load (#525): package id,
    /// folder, and why one may not, such as a failed integrity check.
    packages: Vec<(String, PathBuf, Option<String>)>,
    entries: BTreeMap<String, PluginEntry>,
    /// Where plugins' model providers are registered, once set.
    registry: Option<Providers>,
    /// The ids of the providers plugins registered there.
    registered: BTreeSet<String>,
}

/// The extensions the agent has, shared by every clone.
#[derive(Clone, Default)]
pub struct Extensions {
    mcp: Arc<Mutex<BTreeMap<String, McpEntry>>>,
    plugins: Arc<Mutex<PluginState>>,
    /// The programs connected over the RPC tool bridge, by bridge name.
    rpc: Arc<Mutex<BTreeMap<String, RpcEntry>>>,
}

struct RpcEntry {
    bridge: Arc<rpc::RpcBridge>,
    tools: Vec<ExtensionTool>,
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

    /// The tools every extension adds now: MCP servers' first, then
    /// plugins'. A name two extensions share goes to the first.
    pub fn tools(&self) -> ExtensionTools {
        let mut seen = HashSet::new();
        let mut tools: Vec<ExtensionTool> = {
            let all = self.mcp.lock().unwrap();
            all.values().flat_map(|e| e.tools.clone()).collect()
        };
        {
            let state = self.plugins.lock().unwrap();
            tools.extend(state.entries.values().flat_map(|e| e.tools.clone()));
        }
        {
            let bridges = self.rpc.lock().unwrap();
            tools.extend(bridges.values().flat_map(|e| e.tools.clone()));
        }
        tools.retain(|t| seen.insert(t.spec.name));
        ExtensionTools(Arc::new(tools))
    }

    /// Registers the tools a program offers over the RPC tool bridge,
    /// replacing any it or another program registered under the same
    /// bridge name. Returns the names the model sees.
    pub fn register_rpc(
        &self,
        bridge: Arc<rpc::RpcBridge>,
        defs: Vec<rpc::RpcToolDef>,
    ) -> Vec<String> {
        let toolset = intern(&crate::toolsets::rpc(bridge.name()));
        let tools: Vec<ExtensionTool> = defs
            .into_iter()
            .map(|def| ExtensionTool {
                spec: ToolSpec {
                    name: intern(&tool_name(rpc::PREFIX, bridge.name(), &def.name)),
                    description: intern(&def.description),
                    input_schema: def.input_schema,
                },
                always_ask: def.always_ask,
                source: ToolSource::Rpc {
                    bridge: bridge.clone(),
                    tool: def.name,
                },
                toolset,
            })
            .collect();
        let names = tools.iter().map(|t| t.spec.name.to_string()).collect();
        let replaced = self.rpc.lock().unwrap().insert(
            bridge.name().to_string(),
            RpcEntry {
                bridge: bridge.clone(),
                tools,
            },
        );
        if let Some(old) = replaced.filter(|old| !Arc::ptr_eq(&old.bridge, &bridge)) {
            old.bridge.close();
        }
        names
    }

    /// Drops the tools `bridge` registered, unless another program has
    /// since registered under its name.
    pub fn remove_rpc(&self, bridge: &Arc<rpc::RpcBridge>) {
        let mut bridges = self.rpc.lock().unwrap();
        if bridges
            .get(bridge.name())
            .is_some_and(|entry| Arc::ptr_eq(&entry.bridge, bridge))
        {
            bridges.remove(bridge.name());
        }
        bridge.close();
    }

    /// The names of the bridges connected now.
    pub fn rpc_bridges(&self) -> Vec<String> {
        self.rpc.lock().unwrap().keys().cloned().collect()
    }

    /// Loads plugins from `folder` from now on.
    pub fn set_plugin_folder(&self, folder: PathBuf) {
        self.plugins.lock().unwrap().folder = Some(folder);
    }

    /// Registers plugins' model providers in `providers` from now on.
    pub fn use_providers(&self, providers: Providers) {
        self.plugins.lock().unwrap().registry = Some(providers);
    }

    /// The ids of the model providers plugins registered.
    pub fn plugin_provider_ids(&self) -> Vec<String> {
        let state = self.plugins.lock().unwrap();
        state.registered.iter().cloned().collect()
    }

    /// Loads these plugins installed as packages too, from the next
    /// [`Extensions::load_plugins`] (#525): each package's id, folder and
    /// why it may not load.
    pub fn set_package_plugins(&self, packages: Vec<(String, PathBuf, Option<String>)>) {
        self.plugins.lock().unwrap().packages = packages;
    }

    /// The hooks of every loaded plugin, in plugin order, bounded by each
    /// plugin's permissions (#525).
    pub fn plugin_hooks(&self) -> Vec<crate::hooks::Hook> {
        let state = self.plugins.lock().unwrap();
        state
            .entries
            .values()
            .filter_map(|entry| entry.plugin.as_ref())
            .flat_map(plugins::Plugin::runner_hooks)
            .collect()
    }

    /// The folder plugins are loaded from, once set.
    pub fn plugin_folder(&self) -> Option<PathBuf> {
        self.plugins.lock().unwrap().folder.clone()
    }

    /// Loads every plugin in the plugins folder again: a new or changed
    /// plugin is used from the next request, and one whose folder is gone
    /// is dropped. A plugin that fails to load adds no tools; one that
    /// loaded before keeps its earlier version in use, with the reason.
    pub async fn load_plugins(&self) -> Vec<PluginStatus> {
        let (folder, packages) = {
            let state = self.plugins.lock().unwrap();
            (state.folder.clone(), state.packages.clone())
        };
        if folder.is_none() && packages.is_empty() {
            return Vec::new();
        }
        let found = tokio::task::spawn_blocking(move || {
            let mut found = folder
                .map(|folder| plugins::load_folder(&folder))
                .unwrap_or_default();
            // A package plugin never replaces one copied in by hand.
            for package in plugins::load_packages(&packages) {
                if !found.iter().any(|f| f.id == package.id) {
                    found.push(package);
                }
            }
            found
        })
        .await
        .unwrap_or_default();
        {
            let mut state = self.plugins.lock().unwrap();
            let mut before = std::mem::take(&mut state.entries);
            state.entries = found
                .into_iter()
                .map(|found| {
                    let earlier = before
                        .remove(&found.id)
                        .and_then(|e| e.plugin)
                        .filter(|_| !found.refused);
                    let entry = match (found.loaded, earlier) {
                        (Ok(plugin), _) => PluginEntry {
                            dir: found.dir,
                            tools: plugin_tools(&plugin),
                            plugin: Some(plugin),
                            error: None,
                        },
                        (Err(err), Some(earlier)) => PluginEntry {
                            dir: found.dir,
                            tools: plugin_tools(&earlier),
                            plugin: Some(earlier),
                            error: Some(err),
                        },
                        (Err(err), None) => PluginEntry {
                            dir: found.dir,
                            plugin: None,
                            error: Some(err),
                            tools: Vec::new(),
                        },
                    };
                    (found.id, entry)
                })
                .collect();
            state.sync_providers();
        }
        self.plugin_statuses()
    }

    /// Every plugin found, loaded or not, by folder name.
    pub fn plugin_statuses(&self) -> Vec<PluginStatus> {
        let state = self.plugins.lock().unwrap();
        state
            .entries
            .iter()
            .map(|(id, entry)| PluginStatus {
                id: id.clone(),
                name: entry
                    .plugin
                    .as_ref()
                    .map_or_else(|| id.clone(), |p| p.name.clone()),
                description: entry
                    .plugin
                    .as_ref()
                    .map(|p| p.description.clone())
                    .unwrap_or_default(),
                dir: entry.dir.clone(),
                status: Status {
                    state: if entry.plugin.is_some() {
                        ExtensionState::Ready
                    } else {
                        ExtensionState::Failed
                    },
                    error: entry.error.clone(),
                    tools: tool_infos(&entry.tools),
                },
                providers: entry
                    .plugin
                    .as_ref()
                    .map(|plugin| {
                        plugin
                            .providers
                            .iter()
                            .map(|p| PluginProviderInfo {
                                id: provider::provider_id(&plugin.id, &p.id),
                                name: p.name.clone(),
                                models: p
                                    .models
                                    .iter()
                                    .map(|m| m.name.clone().unwrap_or_else(|| m.id.clone()))
                                    .collect(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                permissions: entry
                    .plugin
                    .as_ref()
                    .map(|p| p.permissions.clone())
                    .unwrap_or_default(),
                package: entry.plugin.as_ref().and_then(|p| p.package.clone()),
                hooks: entry.plugin.as_ref().map_or(0, |p| p.hooks.len()),
            })
            .collect()
    }
}

impl PluginState {
    /// Registers the model providers of the plugins in use, and forgets
    /// those of plugins no longer in use. Sessions already open keep their
    /// client until [`crate::Agent::refresh_provider`].
    fn sync_providers(&mut self) {
        let Some(registry) = &self.registry else {
            return;
        };
        let mut now = BTreeSet::new();
        for plugin in self.entries.values().filter_map(|e| e.plugin.as_ref()) {
            for spec in &plugin.providers {
                let adapter = provider::PluginModelProvider::new(plugin, spec);
                now.insert(crate::providers::ModelProvider::id(&adapter).to_string());
                registry.add(Arc::new(adapter));
            }
        }
        for gone in self.registered.difference(&now) {
            registry.remove(gone);
        }
        self.registered = now;
    }
}

fn status(entry: &McpEntry) -> Status {
    Status {
        state: entry.state,
        error: entry.error.clone(),
        tools: tool_infos(&entry.tools),
    }
}

fn tool_infos(tools: &[ExtensionTool]) -> Vec<ExtensionToolInfo> {
    tools
        .iter()
        .map(|tool| ExtensionToolInfo {
            name: tool.source.tool().to_string(),
            offered_as: tool.spec.name.to_string(),
            description: tool.spec.description.to_string(),
        })
        .collect()
}

/// The tools `plugin` declares, named for the model.
fn plugin_tools(plugin: &plugins::Plugin) -> Vec<ExtensionTool> {
    plugin
        .tools
        .iter()
        .map(|tool| ExtensionTool {
            spec: ToolSpec {
                name: intern(&tool_name(plugins::PREFIX, &plugin.id, &tool.name)),
                description: intern(&tool.description),
                input_schema: tool.input_schema.clone(),
            },
            source: ToolSource::Plugin {
                dir: plugin.dir.clone(),
                tool: tool.name.clone(),
                command: tool.command.clone(),
            },
            toolset: intern(&crate::toolsets::plugin(&plugin.id)),
            always_ask: false,
        })
        .collect()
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
            toolset: intern(&crate::toolsets::mcp(server)),
            always_ask: false,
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
