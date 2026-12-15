//! Model providers that plugins add (PRD §6.2 Plugin architecture; ADR
//! 0020). The agent loop talks to them through [`ModelProvider`] and
//! [`ModelClient`] like any built-in provider, so a plugin adds a provider
//! without a change to the agent's core.
//!
//! Each request starts the plugin's program in its folder, outside the
//! command sandbox like a built-in provider's network call. The program
//! reads one JSON object from its standard input:
//!
//! ```json
//! { "model": "small", "system": "…", "messages": [ … ], "tools": [ … ],
//!   "effort": "medium", "max_tokens": null }
//! ```
//!
//! `messages` are `{ "role": "user" | "assistant", "content": [ … ] }`, each
//! block `text`, `thinking`, `redacted_thinking`, `tool_use`, `tool_result`
//! or `image`, an image the user attached, as `{ "type": "image", "source":
//! { "type": "base64", "media_type": "image/png", "data": "…" } }`; `tools`
//! are `{ "name", "description", "input_schema" }`.
//! It answers with one JSON object a line on its standard output, then
//! exits:
//!
//! - `{ "type": "text", "text": "…" }`: part of the reply;
//! - `{ "type": "reasoning", "text": "…" }`: part of the model's reasoning;
//! - `{ "type": "tool_use", "id": "…", "name": "…", "input": { … } }`;
//! - `{ "type": "usage", "input": 10, "output": 5 }`, optionally with
//!   `cache_read` and `cache_write`;
//! - `{ "type": "error", "message": "…" }`: the request failed.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use api_types::{ModelDetails, Usage};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

use super::plugins;
use crate::model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest};
use crate::providers::{ModelInfo, ModelProvider};

/// How many of the last lines of a program's error output a failure shows.
const STDERR_LINES: usize = 20;

/// The id a plugin's provider is registered under, so it never takes a
/// built-in provider's place: `plugin__<plugin>__<provider>`.
pub fn provider_id(plugin: &str, provider: &str) -> String {
    format!("{}{plugin}__{provider}", plugins::PREFIX)
}

/// A model provider a plugin adds.
#[derive(Debug, Clone)]
pub struct PluginModelProvider {
    id: String,
    name: String,
    dir: PathBuf,
    command: Vec<String>,
    models: Vec<ModelInfo>,
}

impl PluginModelProvider {
    pub fn new(plugin: &plugins::Plugin, provider: &plugins::PluginProvider) -> Self {
        Self {
            id: provider_id(&plugin.id, &provider.id),
            name: provider.name.clone(),
            dir: plugin.dir.clone(),
            command: provider.command.clone(),
            models: provider
                .models
                .iter()
                .map(|model| ModelInfo {
                    id: model.id.clone(),
                    name: model.name.clone().unwrap_or_else(|| model.id.clone()),
                    efforts: model.efforts.clone(),
                    details: ModelDetails::default(),
                })
                .collect(),
        }
    }
}

impl ModelProvider for PluginModelProvider {
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn models(&self) -> Vec<ModelInfo> {
        self.models.clone()
    }
    fn client(&self, model: &str) -> Arc<dyn ModelClient> {
        Arc::new(PluginClient {
            provider: self.name.clone(),
            dir: self.dir.clone(),
            command: plugins::resolve(&self.dir, &self.command),
            model: model.to_string(),
        })
    }
}

struct PluginClient {
    provider: String,
    dir: PathBuf,
    command: Vec<String>,
    model: String,
}

impl ModelClient for PluginClient {
    fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        let (tx, rx) = mpsc::channel(64);
        let body = request_body(&self.model, &request);
        let provider = self.provider.clone();
        let dir = self.dir.clone();
        let command = self.command.clone();
        tokio::spawn(async move {
            let result = run(&dir, &command, &body, &tx).await;
            if let Err(err) = result {
                let _ = tx.send(Err(explain(&provider, err))).await;
            }
        });
        rx
    }
}

/// The JSON the program reads.
fn request_body(model: &str, request: &ModelRequest) -> Value {
    let tools: Vec<Value> = request
        .tools
        .iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.description,
                "input_schema": tool.input_schema,
            })
        })
        .collect();
    json!({
        "model": model,
        "system": request.system,
        "messages": request.messages,
        "tools": tools,
        "effort": request.effort,
        "max_tokens": request.max_tokens,
    })
}

fn explain(provider: &str, err: ModelError) -> ModelError {
    match err {
        ModelError::Request(message) => ModelError::Request(format!("{provider}: {message}")),
        other => other,
    }
}

/// Runs one request, sending its events to `tx`. Returns early, killing the
/// program, when the turn stops listening.
async fn run(
    dir: &std::path::Path,
    command: &[String],
    body: &Value,
    tx: &mpsc::Sender<Result<ModelEvent, ModelError>>,
) -> Result<(), ModelError> {
    let (program, args) = command
        .split_first()
        .ok_or_else(|| ModelError::Request("no command".into()))?;
    let mut child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .env("INGENIOUS_PLUGIN_DIR", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| ModelError::Request(format!("cannot start `{program}`: {err}")))?;
    let stderr: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let mut stderr_read = None;
    if let Some(err) = child.stderr.take() {
        let kept = stderr.clone();
        stderr_read = Some(tokio::spawn(async move {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let mut kept = kept.lock().unwrap();
                if kept.len() == STDERR_LINES {
                    kept.pop_front();
                }
                kept.push_back(line);
            }
        }));
    }
    if let Some(mut stdin) = child.stdin.take() {
        let mut line = body.to_string();
        line.push('\n');
        // Written aside, so a program that answers before reading it all
        // cannot stall the reply. One that exits without reading is
        // reported by its status.
        tokio::spawn(async move {
            let _ = stdin.write_all(line.as_bytes()).await;
        });
    }
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| ModelError::Request("no standard output".into()))?;
    let mut lines = BufReader::new(stdout).lines();
    let mut reply = Reply::default();
    loop {
        let line = tokio::select! {
            line = lines.next_line() => line,
            () = tx.closed() => return Ok(()),
        };
        let line = match line {
            Ok(Some(line)) => line,
            Ok(None) => break,
            Err(err) => return Err(ModelError::Stream(err.to_string())),
        };
        if line.trim().is_empty() {
            continue;
        }
        let event: Value = serde_json::from_str(&line)
            .map_err(|_| ModelError::Stream(format!("not a JSON event: {line}")))?;
        if let Some(event) = reply.read(&event)? {
            if tx.send(Ok(event)).await.is_err() {
                return Ok(());
            }
        }
    }
    let status = child
        .wait()
        .await
        .map_err(|err| ModelError::Request(err.to_string()))?;
    if !status.success() {
        // Its last error output may still be on its way.
        if let Some(read) = stderr_read {
            let _ = tokio::time::timeout(std::time::Duration::from_millis(500), read).await;
        }
        let tail = stderr.lock().unwrap().iter().cloned().collect::<Vec<_>>();
        let mut message = format!("the program stopped ({status})");
        if !tail.is_empty() {
            message.push_str(": ");
            message.push_str(&tail.join("\n"));
        }
        return Err(ModelError::Request(message));
    }
    let _ = tx.send(Ok(ModelEvent::Message(reply.blocks))).await;
    Ok(())
}

/// The reply so far.
#[derive(Default)]
struct Reply {
    blocks: Vec<ContentBlock>,
}

impl Reply {
    /// Reads one event from the program: the event to forward, if any.
    fn read(&mut self, event: &Value) -> Result<Option<ModelEvent>, ModelError> {
        let text = || event["text"].as_str().unwrap_or_default().to_string();
        Ok(match event["type"].as_str().unwrap_or_default() {
            "text" => {
                let delta = text();
                match self.blocks.last_mut() {
                    Some(ContentBlock::Text { text }) => text.push_str(&delta),
                    _ => self.blocks.push(ContentBlock::Text {
                        text: delta.clone(),
                    }),
                }
                Some(ModelEvent::TextDelta(delta))
            }
            "reasoning" => Some(ModelEvent::ReasoningDelta(text())),
            "tool_use" => {
                let (Some(id), Some(name)) = (event["id"].as_str(), event["name"].as_str()) else {
                    return Err(ModelError::Stream(
                        "a tool_use event needs an id and a name".into(),
                    ));
                };
                let input = match &event["input"] {
                    Value::Null => json!({}),
                    input => input.clone(),
                };
                self.blocks.push(ContentBlock::ToolUse {
                    id: id.to_string(),
                    name: name.to_string(),
                    input,
                });
                Some(ModelEvent::ToolCallDelta)
            }
            "usage" => {
                let count = |key: &str| event[key].as_u64().unwrap_or(0);
                Some(ModelEvent::Usage(Usage {
                    input: count("input"),
                    output: count("output"),
                    cache_read: count("cache_read"),
                    cache_write: count("cache_write"),
                }))
            }
            "error" => {
                return Err(ModelError::Stream(
                    event["message"]
                        .as_str()
                        .unwrap_or("the provider failed")
                        .to_string(),
                ))
            }
            // Events a later version may add are skipped.
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_build_the_reply_and_an_error_event_fails_it() {
        let mut reply = Reply::default();
        let read = |reply: &mut Reply, event: Value| reply.read(&event);
        assert_eq!(
            read(&mut reply, json!({"type": "text", "text": "Hel"})).unwrap(),
            Some(ModelEvent::TextDelta("Hel".into()))
        );
        read(&mut reply, json!({"type": "text", "text": "lo"})).unwrap();
        assert_eq!(
            read(
                &mut reply,
                json!({"type": "tool_use", "id": "t1", "name": "bash"})
            )
            .unwrap(),
            Some(ModelEvent::ToolCallDelta)
        );
        assert_eq!(read(&mut reply, json!({"type": "later"})).unwrap(), None);
        assert_eq!(
            reply.blocks,
            vec![
                ContentBlock::Text {
                    text: "Hello".into()
                },
                ContentBlock::ToolUse {
                    id: "t1".into(),
                    name: "bash".into(),
                    input: json!({}),
                },
            ]
        );
        assert_eq!(
            read(&mut reply, json!({"type": "error", "message": "quota"})),
            Err(ModelError::Stream("quota".into()))
        );
    }
}
