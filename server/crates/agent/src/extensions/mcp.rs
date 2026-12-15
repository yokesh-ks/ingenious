//! A Model Context Protocol client (PRD §6.1 MCP tools; ADR 0019): JSON-RPC
//! 2.0 over a server process's standard input and output, one message a
//! line, or over Streamable HTTP. It does what the agent needs and no more:
//! the handshake, listing the server's tools and calling one.

use std::{
    collections::{HashMap, VecDeque},
    process::Stdio,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use serde_json::{json, Value};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, Command},
    sync::{oneshot, watch},
};

use crate::tools::ToolOutcome;

/// The protocol revision Ingenious speaks; servers answer with the one they
/// use, and the calls made here are the same in every revision since.
pub const PROTOCOL_VERSION: &str = "2025-06-18";
/// How long a server gets to answer the handshake or list its tools.
const SETUP_TIMEOUT: Duration = Duration::from_secs(30);
/// Lines of a server's error output kept to explain why it failed.
const STDERR_LINES: usize = 20;
/// How long to wait for a stopped server's last error output.
const STDERR_GRACE: Duration = Duration::from_millis(500);
/// Pages of tools read from one server, so a server that keeps paging
/// cannot hold the connection forever.
const MAX_TOOL_PAGES: usize = 20;
/// Most characters of a tool result sent back to the model.
const MAX_RESULT_CHARS: usize = 100_000;

/// How to reach a server, with its sign-in already filled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transport {
    /// A local program, started with `args` and these extra environment
    /// variables (such as an access token).
    Stdio {
        command: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
    },
    /// A remote server's endpoint, sent these headers (such as
    /// `Authorization`) with every request.
    Http {
        url: String,
        headers: Vec<(String, String)>,
    },
}

/// A tool a server lists.
#[derive(Debug, Clone, PartialEq)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// A connection to one MCP server. Dropping the last handle stops a local
/// server.
pub struct McpClient {
    conn: Conn,
    tools: Vec<McpTool>,
}

impl std::fmt::Debug for McpClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpClient")
            .field("tools", &self.tools.len())
            .finish()
    }
}

enum Conn {
    Stdio(StdioConn),
    Http(HttpConn),
}

impl McpClient {
    /// Starts or reaches the server, completes the handshake and reads its
    /// tools. The error says why the server could not be used.
    pub async fn connect(transport: &Transport) -> Result<Self, String> {
        let conn = match transport {
            Transport::Stdio { command, args, env } => {
                Conn::Stdio(StdioConn::spawn(command, args, env)?)
            }
            Transport::Http { url, headers } => Conn::Http(HttpConn::new(url, headers)?),
        };
        let mut client = Self {
            conn,
            tools: Vec::new(),
        };
        let setup = async {
            client
                .request(
                    "initialize",
                    json!({
                        "protocolVersion": PROTOCOL_VERSION,
                        "capabilities": {},
                        "clientInfo": { "name": "ingenious", "version": env!("CARGO_PKG_VERSION") }
                    }),
                )
                .await?;
            client
                .notify("notifications/initialized", json!({}))
                .await?;
            client.tools = client.list_tools().await?;
            Ok::<_, String>(())
        };
        let result = match tokio::time::timeout(SETUP_TIMEOUT, setup).await {
            Ok(result) => result,
            Err(_) => Err(format!(
                "the server did not answer within {} seconds",
                SETUP_TIMEOUT.as_secs()
            )),
        };
        match result {
            Ok(()) => Ok(client),
            Err(err) => Err(client.explain(err).await),
        }
    }

    /// The tools the server listed when it connected.
    pub fn tools(&self) -> &[McpTool] {
        &self.tools
    }

    /// Calls tool `name` with `arguments`. Stopping the turn cancels the
    /// call.
    pub async fn call_tool(
        &self,
        name: &str,
        arguments: Value,
        mut cancelled: watch::Receiver<bool>,
    ) -> ToolOutcome {
        let params = json!({ "name": name, "arguments": arguments });
        let (id, call) = self.start_request("tools/call", params);
        let result = tokio::select! {
            result = call => Some(result),
            _ = cancelled.wait_for(|stop| *stop) => None,
        };
        match result {
            Some(Ok(result)) => tool_outcome(&result),
            Some(Err(err)) => {
                ToolOutcome::error(format!("The MCP server could not run {name}: {err}"))
            }
            None => {
                let _ = self
                    .notify(
                        "notifications/cancelled",
                        json!({ "requestId": id, "reason": "The user stopped the turn." }),
                    )
                    .await;
                ToolOutcome::error("Stopped by the user before the tool finished.")
            }
        }
    }

    async fn list_tools(&self) -> Result<Vec<McpTool>, String> {
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..MAX_TOOL_PAGES {
            let params = match &cursor {
                Some(cursor) => json!({ "cursor": cursor }),
                None => json!({}),
            };
            let page = self.request("tools/list", params).await?;
            for tool in page["tools"].as_array().into_iter().flatten() {
                let Some(name) = tool["name"].as_str() else {
                    continue;
                };
                let schema = match &tool["inputSchema"] {
                    Value::Object(schema) => Value::Object(schema.clone()),
                    _ => json!({ "type": "object" }),
                };
                tools.push(McpTool {
                    name: name.to_string(),
                    description: tool["description"]
                        .as_str()
                        .or(tool["title"].as_str())
                        .unwrap_or(name)
                        .to_string(),
                    input_schema: schema,
                });
            }
            cursor = page["nextCursor"].as_str().map(str::to_string);
            if cursor.is_none() {
                break;
            }
        }
        Ok(tools)
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        self.start_request(method, params).1.await
    }

    /// Sends a request and returns its id with a future of its result.
    fn start_request(&self, method: &str, params: Value) -> (u64, Reply<'_>) {
        match &self.conn {
            Conn::Stdio(conn) => {
                let (id, future) = conn.request(method, params);
                (id, Box::pin(future))
            }
            Conn::Http(conn) => {
                let id = conn.next_id.fetch_add(1, Ordering::Relaxed);
                let method = method.to_string();
                (
                    id,
                    Box::pin(async move { conn.request(id, &method, params).await }),
                )
            }
        }
    }

    async fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        let message = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        match &self.conn {
            Conn::Stdio(conn) => conn.send(&message).await,
            Conn::Http(conn) => conn.notify(&message).await,
        }
    }

    /// `err` with the end of a local server's error output, which usually
    /// says why it stopped.
    async fn explain(&self, err: String) -> String {
        match &self.conn {
            Conn::Stdio(conn) => {
                // A server that stopped may still be flushing its last words.
                let mut closed = conn.stderr_closed.clone();
                let _ = tokio::time::timeout(STDERR_GRACE, closed.wait_for(|c| *c)).await;
                let tail = conn.stderr_tail();
                if tail.is_empty() {
                    err
                } else {
                    format!("{err}. The server printed:\n{tail}")
                }
            }
            Conn::Http(_) => err,
        }
    }
}

/// The text the model reads for a `tools/call` result.
fn tool_outcome(result: &Value) -> ToolOutcome {
    let mut parts = Vec::new();
    for item in result["content"].as_array().into_iter().flatten() {
        match item["type"].as_str() {
            Some("text") => parts.push(item["text"].as_str().unwrap_or_default().to_string()),
            Some("resource") => {
                let resource = &item["resource"];
                match resource["text"].as_str() {
                    Some(text) => parts.push(text.to_string()),
                    None => parts.push(format!(
                        "[resource {}]",
                        resource["uri"].as_str().unwrap_or("without a URI")
                    )),
                }
            }
            Some("resource_link") => parts.push(format!(
                "[resource {}]",
                item["uri"].as_str().unwrap_or("without a URI")
            )),
            Some(kind) => parts.push(format!(
                "[{kind} {}]",
                item["mimeType"].as_str().unwrap_or("content")
            )),
            None => {}
        }
    }
    if parts.is_empty() {
        if let Some(structured) = result.get("structuredContent") {
            parts.push(structured.to_string());
        }
    }
    let mut output = parts.join("\n");
    if output.chars().count() > MAX_RESULT_CHARS {
        output = output.chars().take(MAX_RESULT_CHARS).collect();
        output.push_str("\n[the rest of the result was cut]");
    }
    if output.is_empty() {
        output = "(no output)".into();
    }
    ToolOutcome {
        output,
        is_error: result["isError"].as_bool().unwrap_or(false),
        meta: None,
    }
}

/// The error a JSON-RPC response carries, or its result.
fn response_result(response: &Value) -> Result<Value, String> {
    match response.get("error") {
        Some(error) => Err(error["message"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| error.to_string())),
        None => Ok(response.get("result").cloned().unwrap_or(Value::Null)),
    }
}

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

/// The result of a request that was sent, still to arrive.
type Reply<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value, String>> + Send + 'a>>;

/// A local server: requests go to its standard input, one JSON message a
/// line, and a task reads the replies from its standard output.
struct StdioConn {
    _child: Child,
    stdin: Arc<tokio::sync::Mutex<ChildStdin>>,
    pending: Pending,
    next_id: AtomicU64,
    stderr: Arc<Mutex<VecDeque<String>>>,
    /// Turns true once the server's error output has closed.
    stderr_closed: tokio::sync::watch::Receiver<bool>,
}

impl StdioConn {
    fn spawn(command: &str, args: &[String], env: &[(String, String)]) -> Result<Self, String> {
        if command.trim().is_empty() {
            return Err("no command to start the server".into());
        }
        let mut child = Command::new(command)
            .args(args)
            .envs(env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|err| format!("cannot start `{command}`: {err}"))?;
        let stdin = Arc::new(tokio::sync::Mutex::new(
            child
                .stdin
                .take()
                .ok_or("the server has no standard input")?,
        ));
        let stdout = child
            .stdout
            .take()
            .ok_or("the server has no standard output")?;
        let pending: Pending = Arc::default();
        let stderr: Arc<Mutex<VecDeque<String>>> = Arc::default();
        let (closed, stderr_closed) = tokio::sync::watch::channel(false);
        if let Some(err) = child.stderr.take() {
            let kept = stderr.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(err).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let mut kept = kept.lock().unwrap();
                    if kept.len() == STDERR_LINES {
                        kept.pop_front();
                    }
                    kept.push_back(line);
                }
                let _ = closed.send(true);
            });
        } else {
            let _ = closed.send(true);
        }
        tokio::spawn(read_replies(stdout, pending.clone(), stdin.clone()));
        Ok(Self {
            _child: child,
            stdin,
            pending,
            next_id: AtomicU64::new(1),
            stderr,
            stderr_closed,
        })
    }

    fn request(
        &self,
        method: &str,
        params: Value,
    ) -> (
        u64,
        impl std::future::Future<Output = Result<Value, String>> + Send + '_,
    ) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let future = async move {
            if let Err(err) = self.send(&message).await {
                self.pending.lock().unwrap().remove(&id);
                return Err(err);
            }
            match rx.await {
                Ok(response) => response_result(&response),
                Err(_) => Err("the server stopped".into()),
            }
        };
        (id, future)
    }

    async fn send(&self, message: &Value) -> Result<(), String> {
        write_line(&self.stdin, message).await
    }

    fn stderr_tail(&self) -> String {
        let kept = self.stderr.lock().unwrap();
        kept.iter().cloned().collect::<Vec<_>>().join("\n")
    }
}

async fn write_line(stdin: &tokio::sync::Mutex<ChildStdin>, message: &Value) -> Result<(), String> {
    let mut line = message.to_string();
    line.push('\n');
    let mut stdin = stdin.lock().await;
    stdin
        .write_all(line.as_bytes())
        .await
        .map_err(|_| "the server stopped".to_string())?;
    stdin
        .flush()
        .await
        .map_err(|_| "the server stopped".to_string())
}

/// Hands each reply to the request waiting for it, and answers the
/// server's own requests: `ping`, and an error for anything else, since
/// Ingenious offers the server no capabilities. Ends when the server
/// closes its output, failing every request still waiting.
async fn read_replies(
    stdout: tokio::process::ChildStdout,
    pending: Pending,
    stdin: Arc<tokio::sync::Mutex<ChildStdin>>,
) {
    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = message.get("id").cloned();
        match (message.get("method"), id) {
            (None, Some(id)) => {
                let waiting = id
                    .as_u64()
                    .and_then(|id| pending.lock().unwrap().remove(&id));
                if let Some(waiting) = waiting {
                    let _ = waiting.send(message);
                }
            }
            (Some(method), Some(id)) => {
                let reply = if method == "ping" {
                    json!({ "jsonrpc": "2.0", "id": id, "result": {} })
                } else {
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": { "code": -32601, "message": "Method not found" }
                    })
                };
                let _ = write_line(&stdin, &reply).await;
            }
            // A notification, such as a log message, needs no answer.
            _ => {}
        }
    }
    pending.lock().unwrap().clear();
}

/// A remote server over Streamable HTTP: each message is a POST, answered
/// with JSON or with an event stream that carries the reply.
struct HttpConn {
    http: reqwest::Client,
    url: String,
    headers: Vec<(String, String)>,
    session: Mutex<Option<String>>,
    next_id: AtomicU64,
}

impl HttpConn {
    fn new(url: &str, headers: &[(String, String)]) -> Result<Self, String> {
        reqwest::Url::parse(url).map_err(|_| format!("not a valid URL: {url}"))?;
        Ok(Self {
            http: reqwest::Client::new(),
            url: url.to_string(),
            headers: headers.to_vec(),
            session: Mutex::new(None),
            next_id: AtomicU64::new(1),
        })
    }

    fn post(&self, message: &Value) -> reqwest::RequestBuilder {
        let mut call = self
            .http
            .post(&self.url)
            .header("Accept", "application/json, text/event-stream")
            .header("MCP-Protocol-Version", PROTOCOL_VERSION)
            .json(message);
        if let Some(session) = self.session.lock().unwrap().clone() {
            call = call.header("Mcp-Session-Id", session);
        }
        for (name, value) in &self.headers {
            call = call.header(name.as_str(), value.as_str());
        }
        call
    }

    async fn request(&self, id: u64, method: &str, params: Value) -> Result<Value, String> {
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let mut response = self
            .post(&message)
            .send()
            .await
            .map_err(|err| format!("cannot reach the server: {err}"))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("the server answered {status}: {}", body.trim()));
        }
        if let Some(session) = response
            .headers()
            .get("mcp-session-id")
            .and_then(|v| v.to_str().ok())
        {
            *self.session.lock().unwrap() = Some(session.to_string());
        }
        let streamed = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("text/event-stream"));
        if !streamed {
            let body: Value = response
                .json()
                .await
                .map_err(|err| format!("the server's reply is not JSON: {err}"))?;
            return response_result(&body);
        }
        let mut parser = crate::sse::SseParser::default();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|err| format!("the server's reply broke off: {err}"))?
        {
            for event in parser.push(&chunk) {
                let Ok(message) = serde_json::from_str::<Value>(&event.data) else {
                    continue;
                };
                if message.get("method").is_none() && message["id"].as_u64() == Some(id) {
                    return response_result(&message);
                }
            }
        }
        Err("the server closed the stream without replying".into())
    }

    async fn notify(&self, message: &Value) -> Result<(), String> {
        let response = self
            .post(message)
            .send()
            .await
            .map_err(|err| format!("cannot reach the server: {err}"))?;
        if response.status().is_success() {
            Ok(())
        } else {
            Err(format!("the server answered {}", response.status()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_reads_as_its_text_and_marks_an_error() {
        let outcome = tool_outcome(&json!({
            "content": [
                { "type": "text", "text": "first" },
                { "type": "image", "data": "...", "mimeType": "image/png" },
                { "type": "resource", "resource": { "uri": "file:///a", "text": "inside" } }
            ],
            "isError": true
        }));
        assert_eq!(outcome.output, "first\n[image image/png]\ninside");
        assert!(outcome.is_error);
    }

    #[test]
    fn a_result_with_only_structured_content_shows_it() {
        let outcome = tool_outcome(&json!({ "content": [], "structuredContent": { "n": 1 } }));
        assert_eq!(outcome.output, r#"{"n":1}"#);
        assert!(!outcome.is_error);
    }

    #[test]
    fn a_json_rpc_error_carries_its_message() {
        let err = response_result(&json!({ "id": 1, "error": { "code": -1, "message": "nope" } }));
        assert_eq!(err, Err("nope".to_string()));
    }
}
