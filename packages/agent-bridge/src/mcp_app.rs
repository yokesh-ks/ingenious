//! The MCP Apps view (#658): a `ui://` resource an MCP host shows beside a
//! tool call, rendering the call and its result with agent-ui's
//! [`agent_ui::ToolCard`]. It speaks the MCP Apps extension's JSON-RPC over
//! `postMessage`: it asks `ui/initialize`, says
//! `ui/notifications/initialized`, then reads `ui/notifications/tool-input`,
//! `ui/notifications/tool-result`, `ui/notifications/tool-cancelled` and
//! `ui/notifications/host-context-changed`. Anything else is ignored.

use agent_ui::i18n::t;
use dioxus::prelude::*;
use serde_json::{Value, json};

/// The id of the view's `ui/initialize` request.
pub const INITIALIZE_ID: u64 = 1;

/// What the view knows of its tool call.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct McpApp {
    /// The tool's name, from the host's context.
    pub tool: Option<String>,
    pub args: Option<Value>,
    /// The result's text and whether it is an error.
    pub result: Option<(String, bool)>,
    pub cancelled: bool,
    /// `light` or `dark`, as the host asks.
    pub theme: Option<String>,
    pub initialized: bool,
}

impl McpApp {
    /// The request the view sends first.
    pub fn initialize() -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": INITIALIZE_ID,
            "method": "ui/initialize",
            "params": {
                "appInfo": { "name": "ingenious-agent-bridge", "version": env!("CARGO_PKG_VERSION") },
                "appCapabilities": {},
            },
        })
    }

    /// Takes one message from the host; returns what to send back, if
    /// anything.
    pub fn handle(&mut self, message: &Value) -> Option<Value> {
        if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return None;
        }
        if message.get("id").and_then(Value::as_u64) == Some(INITIALIZE_ID)
            && message.get("method").is_none()
        {
            let context = &message["result"]["hostContext"];
            self.context(context);
            if let Some(name) = context["toolInfo"]["tool"]["name"].as_str() {
                self.tool = Some(name.to_string());
            }
            self.initialized = true;
            return Some(json!({ "jsonrpc": "2.0", "method": "ui/notifications/initialized" }));
        }
        let params = &message["params"];
        match message.get("method").and_then(Value::as_str)? {
            "ui/notifications/tool-input" => {
                self.args = Some(params["arguments"].clone()).filter(|a| !a.is_null());
            }
            "ui/notifications/tool-result" => {
                self.result = Some(result_text(params));
                self.cancelled = false;
            }
            "ui/notifications/tool-cancelled" => self.cancelled = true,
            "ui/notifications/host-context-changed" => self.context(params),
            _ => {}
        }
        None
    }

    fn context(&mut self, context: &Value) {
        if let Some(theme) = context["theme"].as_str() {
            self.theme = Some(theme.to_string());
        }
    }
}

/// A `CallToolResult`'s text: its text blocks, or its structured content
/// when it has no text, with `isError`.
pub fn result_text(result: &Value) -> (String, bool) {
    let error = result["isError"].as_bool().unwrap_or(false);
    let text: Vec<&str> = result["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect();
    let text = if text.is_empty() {
        match &result["structuredContent"] {
            Value::Null => String::new(),
            value => serde_json::to_string_pretty(value).unwrap_or_default(),
        }
    } else {
        text.join("\n")
    };
    (text, error)
}

/// The view: the tool call as a card, open.
#[component]
pub fn McpAppView(app: McpApp) -> Element {
    if app.tool.is_none() && app.args.is_none() && app.result.is_none() {
        return rsx! {
            p { role: "status", class: "text-xs text-muted-foreground", {t("agentUi.mcp.waiting")} }
        };
    }
    let name = app.tool.clone().unwrap_or_else(|| t("agentUi.mcp.tool"));
    let result = if app.cancelled {
        Some((t("agentUi.mcp.cancelled"), true))
    } else {
        app.result.clone()
    };
    rsx! {
        div { "data-slot": "mcp-app", "data-theme": app.theme.clone(),
            agent_ui::ToolCard { name, args: app.args.clone().unwrap_or_default(), result, open: true }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_initializes_then_reads_the_call_and_its_result() {
        let mut app = McpApp::default();
        assert_eq!(McpApp::initialize()["method"], "ui/initialize");
        let reply = app.handle(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": { "hostContext": { "theme": "dark", "toolInfo": { "tool": { "name": "search" } } } },
        }));
        assert_eq!(reply.unwrap()["method"], "ui/notifications/initialized");
        assert_eq!(app.tool.as_deref(), Some("search"));
        assert_eq!(app.theme.as_deref(), Some("dark"));

        app.handle(&json!({
            "jsonrpc": "2.0",
            "method": "ui/notifications/tool-input",
            "params": { "arguments": { "q": "dioxus" } },
        }));
        app.handle(&json!({
            "jsonrpc": "2.0",
            "method": "ui/notifications/tool-result",
            "params": { "content": [{ "type": "text", "text": "3 results" }] },
        }));
        assert_eq!(app.args, Some(json!({ "q": "dioxus" })));
        assert_eq!(app.result, Some(("3 results".into(), false)));
        assert!(
            app.handle(&json!({ "method": "ui/notifications/tool-result" }))
                .is_none()
        );
    }

    #[test]
    fn structured_results_errors_and_cancels_read_too() {
        assert_eq!(
            result_text(&json!({ "structuredContent": { "n": 1 }, "isError": true })),
            ("{\n  \"n\": 1\n}".into(), true)
        );
        let mut app = McpApp::default();
        app.handle(&json!({ "jsonrpc": "2.0", "method": "ui/notifications/tool-cancelled" }));
        assert!(app.cancelled);
    }

    fn render(app: McpApp) -> String {
        let mut dom = VirtualDom::new_with_props(|app: McpApp| rsx! { McpAppView { app } }, app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_view_renders_the_tool_result() {
        let waiting = render(McpApp::default());
        assert!(waiting.contains(r#"role="status""#), "{waiting}");
        let html = render(McpApp {
            tool: Some("search".into()),
            args: Some(json!({ "q": "dioxus" })),
            result: Some(("3 results".into(), false)),
            ..McpApp::default()
        });
        assert!(
            html.contains("mcp-app") && html.contains("search"),
            "{html}"
        );
        assert!(
            html.contains("3 results") && html.contains(" open"),
            "{html}"
        );
    }
}
