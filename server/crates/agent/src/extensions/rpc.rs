//! The RPC tool bridge (PRD 2.0 §9 Tools, #526): a program on this machine
//! connects over JSON-RPC 2.0, registers the tools it offers, and answers
//! each call the agent makes to them. The tools join the registry as the
//! toolset `rpc:<bridge>` for as long as the program stays connected, and
//! run under the same approval rules as every other tool that acts.
//!
//! The program sends `register` with `{"name": ..., "tools": [{"name",
//! "description", "input_schema"}]}`; Ingenious sends it `call` with
//! `{"tool": ..., "arguments": ...}` and takes a result of `{"output":
//! ..., "is_error": ...}` (or a bare string), or a JSON-RPC error.

use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::Duration,
};

use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot, watch};

use crate::tools::ToolOutcome;

/// The prefix of every tool an RPC bridge adds.
pub const PREFIX: &str = "rpc__";
/// How long a call may take before it is given up.
const CALL_TIMEOUT: Duration = Duration::from_secs(300);
/// The most tools one bridge can register.
pub const MAX_TOOLS: usize = 100;
/// The longest bridge name.
const MAX_NAME: usize = 32;

/// A tool a bridge offers, as it registered it.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcToolDef {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    /// Asked about before every call, in every approval mode, and never
    /// always allowed (#583): set by a program whose tool acts for the
    /// user, such as a click in their own browser.
    pub always_ask: bool,
}

/// One connected program, and the calls it has yet to answer.
pub struct RpcBridge {
    name: String,
    outgoing: mpsc::UnboundedSender<String>,
    pending: Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>,
    next: AtomicU64,
}

impl RpcBridge {
    /// A bridge named `name` whose messages to the program go out on
    /// `outgoing`.
    pub fn new(name: &str, outgoing: mpsc::UnboundedSender<String>) -> Self {
        Self {
            name: name.to_string(),
            outgoing,
            pending: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Calls the program's tool `tool`, waiting for its answer, the user
    /// stopping the turn, or the time limit.
    pub async fn call_tool(
        &self,
        tool: &str,
        arguments: Value,
        mut cancelled: watch::Receiver<bool>,
    ) -> ToolOutcome {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        let message = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "call",
            "params": { "tool": tool, "arguments": arguments },
        });
        if self.outgoing.send(message.to_string()).is_err() {
            self.pending.lock().unwrap().remove(&id);
            return ToolOutcome::error(format!("The {} tool bridge has disconnected.", self.name));
        }
        let answer = tokio::select! {
            answer = tokio::time::timeout(CALL_TIMEOUT, rx) => Some(answer),
            _ = cancelled.wait_for(|stop| *stop) => None,
        };
        self.pending.lock().unwrap().remove(&id);
        match answer {
            Some(Ok(Ok(Ok(result)))) => outcome(&result),
            Some(Ok(Ok(Err(message)))) => ToolOutcome::error(format!(
                "The {} tool bridge could not run {tool}: {message}",
                self.name
            )),
            Some(Ok(Err(_))) => ToolOutcome::error(format!(
                "The {} tool bridge disconnected before {tool} finished.",
                self.name
            )),
            Some(Err(_)) => ToolOutcome::error(format!(
                "The {} tool bridge did not answer {tool} in time.",
                self.name
            )),
            None => ToolOutcome::error("Stopped by the user before the tool finished."),
        }
    }

    /// Takes the program's answer to one of our calls; false when it is
    /// not an answer to a call still waiting.
    pub fn answer(&self, message: &Value) -> bool {
        let Some(id) = message["id"].as_u64() else {
            return false;
        };
        let Some(waiting) = self.pending.lock().unwrap().remove(&id) else {
            return false;
        };
        let answer = match (message.get("result"), message.get("error")) {
            (_, Some(error)) => Err(error["message"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| error.to_string())),
            (Some(result), None) => Ok(result.clone()),
            (None, None) => Err("the answer held no result".into()),
        };
        let _ = waiting.send(answer);
        true
    }

    /// Fails every call still waiting, once the program is gone.
    pub fn close(&self) {
        self.pending.lock().unwrap().clear();
    }
}

/// A call's result as a tool outcome.
fn outcome(result: &Value) -> ToolOutcome {
    if let Some(text) = result.as_str() {
        return ToolOutcome {
            output: text.to_string(),
            is_error: false,
            meta: None,
        };
    }
    let output = match &result["output"] {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    ToolOutcome {
        output,
        is_error: result["is_error"].as_bool().unwrap_or(false),
        meta: None,
    }
}

/// Whether `name` can name a bridge: 1 to 32 lowercase letters, digits,
/// `-` or `_`.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// The bridge's name and tools from a `register` call's params.
pub fn parse_register(params: &Value) -> Result<(String, Vec<RpcToolDef>), String> {
    let name = params["name"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    if !valid_name(&name) {
        return Err("name the bridge with 1 to 32 lowercase letters, digits, - or _".to_string());
    }
    let listed = params["tools"]
        .as_array()
        .ok_or_else(|| "list the bridge's tools in \"tools\"".to_string())?;
    if listed.len() > MAX_TOOLS {
        return Err(format!("a bridge can register at most {MAX_TOOLS} tools"));
    }
    let mut tools: Vec<RpcToolDef> = Vec::new();
    for tool in listed {
        let tool_name = tool["name"].as_str().unwrap_or_default().trim().to_string();
        if tool_name.is_empty() {
            return Err("every tool needs a name".to_string());
        }
        if tools.iter().any(|t| t.name == tool_name) {
            return Err(format!("the tool {tool_name:?} is listed twice"));
        }
        let input_schema = match &tool["input_schema"] {
            Value::Null => json!({ "type": "object", "properties": {} }),
            Value::Object(schema)
                if schema.get("type").and_then(Value::as_str) == Some("object") =>
            {
                Value::Object(schema.clone())
            }
            _ => {
                return Err(format!(
                    "the input_schema of {tool_name:?} must be a JSON Schema object"
                ))
            }
        };
        tools.push(RpcToolDef {
            description: tool["description"].as_str().unwrap_or_default().to_string(),
            name: tool_name,
            input_schema,
            always_ask: tool["always_ask"].as_bool().unwrap_or(false),
        });
    }
    Ok((name, tools))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registration_is_checked() {
        let ok = parse_register(&json!({
            "name": "local-tools",
            "tools": [{"name": "weather", "description": "Today's weather",
                       "input_schema": {"type": "object", "properties": {"city": {"type": "string"}}}},
                      {"name": "ping"}]
        }))
        .unwrap();
        assert_eq!(ok.0, "local-tools");
        assert_eq!(ok.1.len(), 2);
        assert_eq!(ok.1[1].input_schema["type"], "object");
        assert!(!ok.1[0].always_ask);
        let strict =
            parse_register(&json!({"name": "b", "tools": [{"name": "click", "always_ask": true}]}));
        assert!(strict.unwrap().1[0].always_ask);
        for bad in [
            json!({"name": "Bad Name", "tools": []}),
            json!({"name": "ok"}),
            json!({"name": "ok", "tools": [{"name": ""}]}),
            json!({"name": "ok", "tools": [{"name": "a"}, {"name": "a"}]}),
            json!({"name": "ok", "tools": [{"name": "a", "input_schema": {"type": "string"}}]}),
        ] {
            assert!(parse_register(&bad).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn a_call_goes_out_and_its_answer_comes_back() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let bridge = std::sync::Arc::new(RpcBridge::new("local", tx));
        let (_stop, cancelled) = watch::channel(false);
        let calling = {
            let bridge = bridge.clone();
            tokio::spawn(async move {
                bridge
                    .call_tool("weather", json!({"city": "Chennai"}), cancelled)
                    .await
            })
        };
        let sent: Value = serde_json::from_str(&rx.recv().await.unwrap()).unwrap();
        assert_eq!(sent["method"], "call");
        assert_eq!(sent["params"]["tool"], "weather");
        assert_eq!(sent["params"]["arguments"]["city"], "Chennai");
        assert!(bridge
            .answer(&json!({"jsonrpc": "2.0", "id": sent["id"], "result": {"output": "Sunny"}})));
        let outcome = calling.await.unwrap();
        assert_eq!(outcome.output, "Sunny");
        assert!(!outcome.is_error);
        // An answer to nothing is ignored.
        assert!(!bridge.answer(&json!({"id": 999, "result": "x"})));

        // An error, and a bridge that goes away, become tool errors.
        let (_stop, cancelled) = watch::channel(false);
        let failing = {
            let bridge = bridge.clone();
            tokio::spawn(async move { bridge.call_tool("weather", json!({}), cancelled).await })
        };
        let sent: Value = serde_json::from_str(&rx.recv().await.unwrap()).unwrap();
        bridge.answer(&json!({"id": sent["id"], "error": {"code": -1, "message": "no city"}}));
        let outcome = failing.await.unwrap();
        assert!(
            outcome.is_error && outcome.output.contains("no city"),
            "{}",
            outcome.output
        );

        let (_stop, cancelled) = watch::channel(false);
        let dropped = {
            let bridge = bridge.clone();
            tokio::spawn(async move { bridge.call_tool("weather", json!({}), cancelled).await })
        };
        rx.recv().await.unwrap();
        bridge.close();
        let outcome = dropped.await.unwrap();
        assert!(outcome.is_error && outcome.output.contains("disconnected"));
    }
}
