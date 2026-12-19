//! Extensions in Settings (PRD §6.1 MCP tools, §6.2 Plugin architecture;
//! ADRs 0019 and 0020): the MCP servers the user adds, with the sign-in each
//! needs, and the plugins found in the plugins folder, each with the tools
//! it adds. A server's settings are saved as JSON; its sign-in values are
//! stored encrypted like provider keys (ADR 0008) and never sent back.

use std::sync::Arc;

use agent::extensions::{mcp::Transport, McpServerConfig, PluginStatus, Status};
use api_types::{
    ExtensionState, McpSecret, McpSecretInput, McpServer, McpTransport, Plugin, PluginList,
    PluginProvider, ReloadedExtensions, SaveMcpServerRequest,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use services::secrets::hint;

use crate::{projects::ApiFailure, state::AppState};

/// The settings entry that lists the MCP servers.
const MCP_SERVERS: &str = "mcp-servers";

/// An MCP server as it is saved: everything but its sign-in values.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedMcpServer {
    id: String,
    name: String,
    transport: McpTransport,
    /// The names of its sign-in values, each stored encrypted.
    #[serde(default)]
    secrets: Vec<String>,
}

/// Changes to the saved list one at a time, so two saves cannot lose one.
static SAVING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/settings/mcp-servers", get(list_mcp).post(add_mcp))
        .route(
            "/settings/mcp-servers/{id}",
            put(update_mcp).delete(remove_mcp),
        )
        .route("/settings/plugins", get(list_plugins))
        .route("/settings/extensions/reload", post(reload))
}

/// Loads the plugins and starts every saved MCP server, without waiting
/// for the servers.
pub async fn load(state: &AppState) {
    load_plugins(state).await;
    for saved in saved_servers(&state.db).await {
        let config = config(state, &saved).await;
        state.agent.extensions().start_mcp(config);
    }
}

/// Loads the plugins folder's plugins and the plugins installed as
/// packages that may load (#525): switched on, every permission granted,
/// and passing an integrity check against what was installed.
pub async fn load_plugins(state: &AppState) -> Vec<PluginStatus> {
    let dir = services::packages::installed_dir();
    let packages = crate::plugin_catalogue::loadable_plugins(&state.db, &dir).await;
    state.agent.extensions().set_package_plugins(packages);
    state.agent.load_plugins().await
}

fn describe_plugin(plugin: PluginStatus) -> Plugin {
    Plugin {
        id: plugin.id,
        name: plugin.name,
        description: plugin.description,
        path: plugin.dir.to_string_lossy().into_owned(),
        state: plugin.status.state,
        error: plugin.status.error,
        tools: plugin.status.tools,
        providers: plugin
            .providers
            .into_iter()
            .map(|p| PluginProvider {
                id: p.id,
                name: p.name,
                models: p.models,
            })
            .collect(),
        permissions: plugin.permissions,
        package: plugin
            .package
            .map(|(id, version)| format!("{id}@{version}")),
        hooks: u32::try_from(plugin.hooks).unwrap_or(u32::MAX),
    }
}

fn plugin_list(state: &AppState, plugins: Vec<PluginStatus>) -> PluginList {
    PluginList {
        folder: state
            .agent
            .extensions()
            .plugin_folder()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default(),
        plugins: plugins.into_iter().map(describe_plugin).collect(),
    }
}

/// Reloads every saved MCP server and every plugin without restarting the
/// server, so a changed one is used from the next request. One that fails
/// keeps its earlier version in use and says why.
async fn reload(State(state): State<Arc<AppState>>) -> Json<ReloadedExtensions> {
    let plugins = load_plugins(&state).await;
    // Held throughout, so a server removed meanwhile is not started again.
    let _saving = SAVING.lock().await;
    let saved = saved_servers(&state.db).await;
    // Every server restarts at once; each reply waits for all of them.
    let mut starts = Vec::new();
    for server in &saved {
        let config = config(&state, server).await;
        let extensions = state.agent.extensions().clone();
        starts.push(tokio::spawn(
            async move { extensions.connect_mcp(config).await },
        ));
    }
    let mut mcp_servers = Vec::new();
    for (server, start) in saved.iter().zip(starts) {
        let status = start.await.ok();
        mcp_servers.push(describe(&state, server, status).await);
    }
    Json(ReloadedExtensions {
        mcp_servers,
        plugins: plugin_list(&state, plugins),
    })
}

/// The plugins found in the plugins folder, loaded or not.
async fn list_plugins(State(state): State<Arc<AppState>>) -> Json<PluginList> {
    let plugins = state.agent.extensions().plugin_statuses();
    Json(plugin_list(&state, plugins))
}

fn secret_name(server: &str, name: &str) -> String {
    format!("mcp-secret:{server}:{name}")
}

async fn saved_servers(pool: &sqlx::SqlitePool) -> Vec<SavedMcpServer> {
    match db::get_setting(pool, MCP_SERVERS).await {
        Ok(Some(json)) => serde_json::from_str(&json).unwrap_or_else(|err| {
            tracing::warn!(%err, "ignoring the saved MCP servers");
            Vec::new()
        }),
        Ok(None) => Vec::new(),
        Err(err) => {
            tracing::warn!(%err, "cannot read the saved MCP servers");
            Vec::new()
        }
    }
}

async fn save_servers(
    pool: &sqlx::SqlitePool,
    servers: &[SavedMcpServer],
) -> Result<(), ApiFailure> {
    let json = serde_json::to_string(servers).map_err(|e| ApiFailure::internal(e.to_string()))?;
    db::set_setting(pool, MCP_SERVERS, &json)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))
}

/// The server as the agent starts it, its sign-in values read back. A
/// value that cannot be read is left out, so the server reports why.
async fn config(state: &AppState, saved: &SavedMcpServer) -> McpServerConfig {
    let mut values = Vec::new();
    for name in &saved.secrets {
        let value = match &state.settings.secrets {
            Some(store) => store.get(&secret_name(&saved.id, name)).await,
            None => Ok(None),
        };
        match value {
            Ok(Some(value)) => values.push((name.clone(), value)),
            Ok(None) => {}
            Err(err) => tracing::warn!(%err, server = %saved.id, "cannot read a sign-in value"),
        }
    }
    let transport = match &saved.transport {
        McpTransport::Stdio { command, args } => Transport::Stdio {
            command: command.clone(),
            args: args.clone(),
            env: values,
        },
        McpTransport::Http { url } => Transport::Http {
            url: url.clone(),
            headers: values,
        },
    };
    McpServerConfig {
        id: saved.id.clone(),
        name: saved.name.clone(),
        transport,
    }
}

/// `saved` as Settings shows it, with `status` or, when it has none yet,
/// as not started.
async fn describe(state: &AppState, saved: &SavedMcpServer, status: Option<Status>) -> McpServer {
    let mut secrets = Vec::new();
    for name in &saved.secrets {
        let value = match &state.settings.secrets {
            Some(store) => store
                .get(&secret_name(&saved.id, name))
                .await
                .ok()
                .flatten(),
            None => None,
        };
        secrets.push(McpSecret {
            name: name.clone(),
            hint: value.as_deref().map(hint).unwrap_or_default(),
        });
    }
    let status = status.unwrap_or(Status {
        state: ExtensionState::Failed,
        error: Some("not started".into()),
        tools: Vec::new(),
    });
    McpServer {
        id: saved.id.clone(),
        name: saved.name.clone(),
        transport: saved.transport.clone(),
        secrets,
        state: status.state,
        error: status.error,
        tools: status.tools,
    }
}

async fn list_mcp(State(state): State<Arc<AppState>>) -> Json<Vec<McpServer>> {
    let mut out = Vec::new();
    for saved in saved_servers(&state.db).await {
        let status = state.agent.extensions().mcp_status(&saved.id);
        out.push(describe(&state, &saved, status).await);
    }
    Json(out)
}

fn bad(message: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, message)
}

/// The request with blanks trimmed, or why it cannot be saved.
fn check(request: SaveMcpServerRequest) -> Result<SaveMcpServerRequest, ApiFailure> {
    let name = request.name.trim().to_string();
    if name.is_empty() {
        return Err(bad("give the server a name"));
    }
    let transport = match request.transport {
        McpTransport::Stdio { command, args } => {
            let command = command.trim().to_string();
            if command.is_empty() {
                return Err(bad("give the command that starts the server"));
            }
            McpTransport::Stdio { command, args }
        }
        McpTransport::Http { url } => McpTransport::Http {
            url: check_url(&url).map_err(bad)?,
        },
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut secrets = Vec::new();
    for secret in request.secrets {
        let name = secret.name.trim().to_string();
        let valid = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !valid {
            return Err(bad(format!(
                "{name:?} is not a valid name for a sign-in value: use letters, digits, - and _"
            )));
        }
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err(bad(format!("{name} is given twice")));
        }
        secrets.push(McpSecretInput {
            name,
            value: secret.value,
        });
    }
    Ok(SaveMcpServerRequest {
        name,
        transport,
        secrets,
    })
}

/// A remote server's URL. Sign-in headers must not cross the network in the
/// clear, so plain HTTP is only for this machine.
fn check_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    let parsed = reqwest::Url::parse(trimmed).map_err(|_| format!("not a valid URL: {trimmed}"))?;
    let local = matches!(parsed.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    match parsed.scheme() {
        "https" => Ok(trimmed.to_string()),
        "http" if local => Ok(trimmed.to_string()),
        "http" => Err("use https:// so the sign-in is not sent in the clear".into()),
        _ => Err(format!("not an http or https URL: {trimmed}")),
    }
}

/// A short id from `name`, unlike any in `taken`; it names the server's
/// tools.
fn new_id(name: &str, taken: &[SavedMcpServer]) -> String {
    let mut base: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    base.truncate(24);
    if base.is_empty() {
        base = "server".into();
    }
    let free = |id: &str| !taken.iter().any(|s| s.id == id);
    if free(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| free(id))
        .expect("some number is free")
}

/// Stores the values `secrets` gives for server `id`, keeps the ones they
/// leave unchanged and removes saved ones they no longer list. Returns
/// the names saved.
async fn store_secrets(
    state: &AppState,
    id: &str,
    secrets: &[McpSecretInput],
    before: &[String],
) -> Result<Vec<String>, ApiFailure> {
    let needs_store = secrets.iter().any(|s| s.value.is_some()) || !before.is_empty();
    let store = match &state.settings.secrets {
        Some(store) => Some(store),
        None if needs_store => {
            return Err(ApiFailure::internal("sign-in values cannot be stored here"))
        }
        None => None,
    };
    for secret in secrets {
        if secret.value.is_none() && !before.contains(&secret.name) {
            return Err(bad(format!("give a value for {}", secret.name)));
        }
    }
    let Some(store) = store else {
        return Ok(Vec::new());
    };
    for secret in secrets {
        if let Some(value) = &secret.value {
            store
                .set(&secret_name(id, &secret.name), value)
                .await
                .map_err(ApiFailure::internal)?;
        }
    }
    for name in before {
        if !secrets.iter().any(|s| &s.name == name) {
            store
                .remove(&secret_name(id, name))
                .await
                .map_err(ApiFailure::internal)?;
        }
    }
    Ok(secrets.iter().map(|s| s.name.clone()).collect())
}

/// Adds an MCP server and starts it; the reply says whether it started and
/// lists its tools.
async fn add_mcp(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SaveMcpServerRequest>,
) -> Result<(StatusCode, Json<McpServer>), ApiFailure> {
    let request = check(request)?;
    let saved = {
        let _saving = SAVING.lock().await;
        let mut servers = saved_servers(&state.db).await;
        let id = new_id(&request.name, &servers);
        let secrets = store_secrets(&state, &id, &request.secrets, &[]).await?;
        let saved = SavedMcpServer {
            id,
            name: request.name,
            transport: request.transport,
            secrets,
        };
        servers.push(saved.clone());
        save_servers(&state.db, &servers).await?;
        saved
    };
    let status = state
        .agent
        .extensions()
        .connect_mcp(config(&state, &saved).await)
        .await;
    Ok((
        StatusCode::CREATED,
        Json(describe(&state, &saved, Some(status)).await),
    ))
}

/// Changes an MCP server and restarts it. If the changed server fails to
/// start, the earlier connection stays in use and the reply says why.
async fn update_mcp(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<SaveMcpServerRequest>,
) -> Result<Json<McpServer>, ApiFailure> {
    let request = check(request)?;
    let saved = {
        let _saving = SAVING.lock().await;
        let mut servers = saved_servers(&state.db).await;
        let slot = servers.iter_mut().find(|s| s.id == id).ok_or_else(|| {
            ApiFailure::new(StatusCode::NOT_FOUND, format!("no MCP server {id}"))
                .code("mcp_server_not_found")
                .param("id", id.to_string())
        })?;
        slot.secrets = store_secrets(&state, &id, &request.secrets, &slot.secrets).await?;
        slot.name = request.name;
        slot.transport = request.transport;
        let saved = slot.clone();
        save_servers(&state.db, &servers).await?;
        saved
    };
    let status = state
        .agent
        .extensions()
        .connect_mcp(config(&state, &saved).await)
        .await;
    Ok(Json(describe(&state, &saved, Some(status)).await))
}

/// Removes an MCP server, stopping it and forgetting its sign-in.
async fn remove_mcp(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    let _saving = SAVING.lock().await;
    let mut servers = saved_servers(&state.db).await;
    let Some(at) = servers.iter().position(|s| s.id == id) else {
        return Err(
            ApiFailure::new(StatusCode::NOT_FOUND, format!("no MCP server {id}"))
                .code("mcp_server_not_found")
                .param("id", id.to_string()),
        );
    };
    let removed = servers.remove(at);
    save_servers(&state.db, &servers).await?;
    store_secrets(&state, &id, &[], &removed.secrets).await?;
    state.agent.extensions().remove_mcp(&id);
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use agent::{model::ModelClient, Agent};
    use axum::Router;
    use serde_json::{json, Value};
    use services::{secrets::SecretStore, EventService};

    use super::*;

    pub(crate) struct NoModel;
    impl ModelClient for NoModel {
        fn stream(
            &self,
            _: agent::model::ModelRequest,
        ) -> tokio::sync::mpsc::Receiver<Result<agent::model::ModelEvent, agent::model::ModelError>>
        {
            tokio::sync::mpsc::channel(1).1
        }
    }

    pub(crate) fn fake_server() -> String {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../crates/agent/tests/fixtures/fake_mcp.py"
        )
        .to_string()
    }

    pub(crate) fn folder() -> std::path::PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ig-extensions-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A server with a secret store in `dir`, its database there too, so
    /// a second start finds what the first saved.
    pub(crate) async fn start_in(dir: &std::path::Path) -> (String, Arc<AppState>) {
        let pool = db::connect(dir.join("ingenious.db").to_str().unwrap())
            .await
            .unwrap();
        let settings = crate::settings::Settings {
            secrets: Some(SecretStore::open(pool.clone(), &dir.join("secret.key")).unwrap()),
            ..Default::default()
        };
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool,
            agent: Agent::new(Arc::new(NoModel), events.clone()),
            events,
            terminals: Default::default(),
            settings,
        });
        load(&state).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api"), state)
    }

    fn fake(name: &str, token: Option<&str>) -> Value {
        json!({
            "name": name,
            "transport": { "type": "stdio", "command": "python3", "args": [fake_server()] },
            "secrets": token.map_or(json!([]), |t| json!([{ "name": "FAKE_TOKEN", "value": t }])),
        })
    }

    #[tokio::test]
    async fn an_added_server_starts_and_lists_its_tools_with_its_sign_in_hidden() {
        let dir = folder();
        let (api, state) = start_in(&dir).await;
        let http = reqwest::Client::new();
        let response = http
            .post(format!("{api}/settings/mcp-servers"))
            .json(&fake("Fake Docs", Some("sk-1234567890")))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 201);
        let added: Value = response.json().await.unwrap();
        assert_eq!(added["id"], "fake-docs");
        assert_eq!(added["state"], "ready", "{added}");
        assert_eq!(added["tools"][0]["name"], "echo");
        assert_eq!(added["tools"][0]["offered_as"], "mcp__fake-docs__echo");
        assert_eq!(added["secrets"][0]["name"], "FAKE_TOKEN");
        assert!(!added.to_string().contains("sk-1234567890"), "{added}");

        // The agent's tools include the server's, and the token reached it.
        let tools = state.agent.extensions().tools();
        let tool = tools.get("mcp__fake-docs__echo").unwrap();
        let agent::extensions::ToolSource::Mcp { client, .. } = &tool.source else {
            panic!("an MCP tool");
        };
        let (_stop, stopped) = tokio::sync::watch::channel(false);
        let outcome = client
            .call_tool("echo", json!({ "text": "x" }), stopped)
            .await;
        assert_eq!(outcome.output, "echo: x token=sk-1234567890");

        let listed: Vec<Value> = http
            .get(format!("{api}/settings/mcp-servers"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0]["state"], "ready");
    }

    #[tokio::test]
    async fn a_server_that_fails_to_start_is_reported() {
        let (api, state) = start_in(&folder()).await;
        let added: Value = reqwest::Client::new()
            .post(format!("{api}/settings/mcp-servers"))
            .json(&json!({
                "name": "broken",
                "transport": { "type": "stdio", "command": "no-such-mcp-server" },
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(added["state"], "failed");
        assert!(
            added["error"].as_str().unwrap().contains("cannot start"),
            "{added}"
        );
        assert!(state.agent.extensions().tools().is_empty());
    }

    #[tokio::test]
    async fn a_saved_server_starts_again_with_the_server() {
        let dir = folder();
        let (api, _) = start_in(&dir).await;
        reqwest::Client::new()
            .post(format!("{api}/settings/mcp-servers"))
            .json(&fake("docs", Some("tok")))
            .send()
            .await
            .unwrap();

        let (_, restarted) = start_in(&dir).await;
        restarted.agent.extensions().started().await;
        let status = restarted.agent.extensions().mcp_status("docs").unwrap();
        assert_eq!(status.state, ExtensionState::Ready, "{:?}", status.error);
        assert!(restarted
            .agent
            .extensions()
            .tools()
            .get("mcp__docs__echo")
            .is_some());
    }

    #[tokio::test]
    async fn a_change_keeps_or_replaces_sign_in_values_and_a_removal_stops_the_server() {
        let (api, state) = start_in(&folder()).await;
        let http = reqwest::Client::new();
        http.post(format!("{api}/settings/mcp-servers"))
            .json(&fake("docs", Some("first")))
            .send()
            .await
            .unwrap();
        // Unchanged: the saved token is kept.
        let kept: Value = http
            .put(format!("{api}/settings/mcp-servers/docs"))
            .json(&json!({
                "name": "Docs",
                "transport": { "type": "stdio", "command": "python3", "args": [fake_server()] },
                "secrets": [{ "name": "FAKE_TOKEN", "value": null }],
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(kept["name"], "Docs");
        assert_eq!(kept["secrets"].as_array().unwrap().len(), 1);
        // Left out: the token is removed.
        let removed: Value = http
            .put(format!("{api}/settings/mcp-servers/docs"))
            .json(&fake("Docs", None))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(removed["secrets"], json!([]));

        let gone = http
            .delete(format!("{api}/settings/mcp-servers/docs"))
            .send()
            .await
            .unwrap();
        assert_eq!(gone.status(), 204);
        assert!(state.agent.extensions().tools().is_empty());
        let listed: Vec<Value> = http
            .get(format!("{api}/settings/mcp-servers"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(listed.is_empty());
    }

    #[tokio::test]
    async fn a_server_needs_a_name_a_command_and_a_safe_url() {
        let (api, _) = start_in(&folder()).await;
        let http = reqwest::Client::new();
        for (body, says) in [
            (
                json!({ "name": " ", "transport": { "type": "stdio", "command": "x" } }),
                "name",
            ),
            (
                json!({ "name": "a", "transport": { "type": "stdio", "command": " " } }),
                "command",
            ),
            (
                json!({ "name": "a", "transport": { "type": "http", "url": "http://example.com/mcp" } }),
                "https",
            ),
            (
                json!({
                    "name": "a",
                    "transport": { "type": "stdio", "command": "x" },
                    "secrets": [{ "name": "A B", "value": "v" }],
                }),
                "valid name",
            ),
        ] {
            let response = http
                .post(format!("{api}/settings/mcp-servers"))
                .json(&body)
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), 400);
            let error: Value = response.json().await.unwrap();
            assert!(error["error"].as_str().unwrap().contains(says), "{error}");
        }
    }

    pub(crate) fn write_plugin(plugins: &std::path::Path, id: &str, manifest: &str) {
        let dir = plugins.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plugin.json"), manifest).unwrap();
    }

    pub(crate) const NOTES: &str = r#"{
        "name": "Notes",
        "description": "Note helpers",
        "tools": [{ "name": "add", "description": "Add a note", "command": ["./add.sh"] }]
    }"#;

    #[tokio::test]
    async fn a_plugin_s_model_provider_is_listed_and_joins_the_model_catalogue() {
        let dir = folder();
        let plugins = dir.join("plugins");
        write_plugin(
            &plugins,
            "local",
            r#"{
                "name": "Local",
                "providers": [{
                    "id": "echo",
                    "name": "Echo models",
                    "command": ["./serve.sh"],
                    "models": [{ "id": "small", "name": "Small" }]
                }]
            }"#,
        );
        let (api, state) = start_in(&dir).await;
        state.agent.extensions().set_plugin_folder(plugins);
        state.agent.load_plugins().await;

        let list: Value = reqwest::get(format!("{api}/settings/plugins"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(
            list["plugins"][0]["providers"],
            json!([{ "id": "plugin__local__echo", "name": "Echo models", "models": ["Small"] }])
        );
        let app = Router::new()
            .nest("/api", crate::projects::router())
            .with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let catalog: Value = reqwest::get(format!("http://{addr}/api/models"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let echo = catalog["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "plugin__local__echo")
            .expect("the plugin's provider in the catalogue");
        assert_eq!(echo["name"], "Echo models");
        assert_eq!(echo["models"][0]["id"], "small");
        assert_eq!(echo["models"][0]["name"], "Small");
    }

    /// Writes an executable `server.sh` that runs `body`.
    fn write_script(dir: &std::path::Path, body: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("server.sh");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[tokio::test]
    async fn a_reload_picks_up_changed_servers_and_plugins_and_keeps_those_that_fail() {
        let dir = folder();
        let (api, state) = start_in(&dir).await;
        let plugins = dir.join("plugins");
        state.agent.extensions().set_plugin_folder(plugins.clone());
        write_plugin(&plugins, "notes", NOTES);
        let script = write_script(&dir, &format!("exec python3 '{}'", fake_server()));
        let http = reqwest::Client::new();
        http.post(format!("{api}/settings/mcp-servers"))
            .json(&json!({ "name": "docs", "transport": { "type": "stdio", "command": script } }))
            .send()
            .await
            .unwrap();
        let reload = || async {
            let response = http
                .post(format!("{api}/settings/extensions/reload"))
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), 200);
            response.json::<Value>().await.unwrap()
        };
        let tools = |state: &AppState| {
            let tools = state.agent.extensions().tools();
            let mut names: Vec<_> = tools.specs().map(|t| t.name).collect();
            names.sort();
            names
        };

        // Changed on disk: the server now lists another tool, and the
        // plugin is new to the agent.
        write_script(
            &dir,
            &format!("FAKE_EXTRA_TOOL=lookup exec python3 '{}'", fake_server()),
        );
        let reloaded = reload().await;
        assert_eq!(reloaded["mcp_servers"][0]["state"], "ready");
        assert_eq!(reloaded["mcp_servers"][0]["tools"][1]["name"], "lookup");
        assert_eq!(reloaded["plugins"]["plugins"][0]["state"], "ready");
        assert_eq!(
            tools(&state),
            ["mcp__docs__echo", "mcp__docs__lookup", "plugin__notes__add"]
        );

        // Broken on disk: both are reported, and both stay in use.
        write_script(&dir, "echo 'the server is broken' >&2; exit 1");
        write_plugin(&plugins, "notes", "{ not json");
        let reloaded = reload().await;
        let server = &reloaded["mcp_servers"][0];
        assert_eq!(server["state"], "ready");
        assert!(
            server["error"]
                .as_str()
                .unwrap()
                .contains("the server is broken"),
            "{server}"
        );
        let plugin = &reloaded["plugins"]["plugins"][0];
        assert_eq!(plugin["state"], "ready");
        assert!(plugin["error"]
            .as_str()
            .unwrap()
            .contains("plugin.json is not valid"));
        assert_eq!(
            tools(&state),
            ["mcp__docs__echo", "mcp__docs__lookup", "plugin__notes__add"]
        );
    }

    #[tokio::test]
    async fn settings_list_the_plugins_found_and_why_one_did_not_load() {
        let dir = folder();
        let (api, state) = start_in(&dir).await;
        let plugins = dir.join("plugins");
        write_plugin(&plugins, "notes", NOTES);
        write_plugin(&plugins, "broken", "{ not json");
        state.agent.extensions().set_plugin_folder(plugins.clone());
        state.agent.extensions().load_plugins().await;

        let list: Value = reqwest::get(format!("{api}/settings/plugins"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(list["folder"], plugins.to_string_lossy().as_ref());
        let found = list["plugins"].as_array().unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0]["id"], "broken");
        assert_eq!(found[0]["state"], "failed");
        assert!(found[0]["error"]
            .as_str()
            .unwrap()
            .contains("plugin.json is not valid"));
        assert_eq!(found[1]["name"], "Notes");
        assert_eq!(found[1]["state"], "ready");
        assert_eq!(found[1]["tools"][0]["offered_as"], "plugin__notes__add");
    }

    #[test]
    fn ids_come_from_names_and_do_not_repeat() {
        let taken = vec![SavedMcpServer {
            id: "docs".into(),
            name: "Docs".into(),
            transport: McpTransport::Http {
                url: "https://x".into(),
            },
            secrets: Vec::new(),
        }];
        assert_eq!(new_id("Docs", &taken), "docs-2");
        assert_eq!(new_id("My  GitHub!", &[]), "my-github");
        assert_eq!(new_id("???", &[]), "server");
    }
}
