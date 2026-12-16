//! The OpenAI Responses API format, for custom providers that speak it: how a
//! request is written and how the event stream becomes model events.

use serde_json::{json, Value};

use crate::model::{ChatMessage, ContentBlock, ModelError, ModelEvent, ModelRequest, Role};
use crate::openai_compat::error_message;

/// One of our messages as input items. Each tool call and result is an item of
/// its own, in order; an image a tool returned goes after the message's tool
/// results, so they stay together. Thinking blocks are another format and
/// are left out.
fn input_items(message: &ChatMessage) -> Vec<Value> {
    let role = match message.role {
        Role::User => "user",
        Role::Assistant => "assistant",
    };
    let has_results = message
        .content
        .iter()
        .any(|block| matches!(block, ContentBlock::ToolResult { .. }));
    let (images, others): (Vec<&ContentBlock>, Vec<&ContentBlock>) = message
        .content
        .iter()
        .partition(|block| has_results && matches!(block, ContentBlock::Image { .. }));
    others
        .into_iter()
        .chain(images)
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(json!({ "role": role, "content": text })),
            ContentBlock::ToolUse { id, name, input } => Some(json!({
                "type": "function_call",
                "call_id": id,
                "name": name,
                "arguments": input.to_string(),
            })),
            ContentBlock::ToolResult {
                tool_use_id,
                content,
                is_error,
            } => Some(json!({
                "type": "function_call_output",
                "call_id": tool_use_id,
                // The format has no error flag, so the text has to say it.
                "output": if *is_error { format!("Error: {content}") } else { content.clone() },
            })),
            ContentBlock::Image { source } => Some(json!({
                "role": role,
                "content": [{ "type": "input_image", "image_url": source.data_url() }],
            })),
            ContentBlock::Thinking { .. } | ContentBlock::RedactedThinking { .. } => None,
        })
        .collect()
}

pub(crate) fn request_body(model: &str, max_tokens: Option<u32>, request: &ModelRequest) -> Value {
    let input: Vec<Value> = request.messages.iter().flat_map(input_items).collect();
    let mut body = json!({
        "model": model,
        "stream": true,
        // Ingenious keeps the conversation and sends all of it every time.
        "store": false,
        "input": input,
    });
    if !request.tools.is_empty() {
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "type": "function",
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.input_schema,
                })
            })
            .collect();
        body["tools"] = json!(tools);
    }
    if let Some(system) = &request.system {
        body["instructions"] = json!(system);
    }
    if let Some(max_tokens) = request.max_tokens.or(max_tokens) {
        body["max_output_tokens"] = json!(max_tokens);
    }
    if let Some(effort) = request.effort {
        body["reasoning"] = json!({ "effort": effort.as_str() });
    }
    body
}

/// A tool call while its arguments are still arriving.
#[derive(Default)]
struct PartialCall {
    call_id: String,
    name: String,
    arguments: String,
}

/// Turns the Responses event stream into model events: text deltas as they
/// arrive, then the whole message once the stream ends.
#[derive(Default)]
pub(crate) struct ResponsesAssembler {
    text: String,
    calls: Vec<(u64, PartialCall)>,
    usage: Option<api_types::Usage>,
}

/// A Responses `usage` object, normalized: `input_tokens` counts cached
/// tokens too, so they are moved out of `input` (ADR 0012).
fn responses_usage(reported: &Value) -> Option<api_types::Usage> {
    let input = reported["input_tokens"].as_u64()?;
    let cached = reported["input_tokens_details"]["cached_tokens"]
        .as_u64()
        .unwrap_or(0);
    Some(api_types::Usage {
        input: input.saturating_sub(cached),
        output: reported["output_tokens"].as_u64().unwrap_or(0),
        cache_read: cached,
        cache_write: 0,
    })
}

impl ResponsesAssembler {
    fn call_at(&mut self, index: u64) -> &mut PartialCall {
        let position = match self.calls.iter().position(|(i, _)| *i == index) {
            Some(position) => position,
            None => {
                self.calls.push((index, PartialCall::default()));
                self.calls.len() - 1
            }
        };
        &mut self.calls[position].1
    }

    pub(crate) fn handle(&mut self, data: &str) -> Result<Vec<ModelEvent>, ModelError> {
        if data.trim() == "[DONE]" {
            return Ok(Vec::new());
        }
        let event: Value =
            serde_json::from_str(data).map_err(|e| ModelError::Stream(e.to_string()))?;
        let index = event["output_index"].as_u64().unwrap_or_default();
        match event["type"].as_str() {
            Some("response.output_text.delta") => {
                let piece = event["delta"].as_str().unwrap_or_default();
                if !piece.is_empty() {
                    self.text.push_str(piece);
                    return Ok(vec![ModelEvent::TextDelta(piece.to_string())]);
                }
            }
            Some("response.reasoning_summary_text.delta" | "response.reasoning_text.delta") => {
                let piece = event["delta"].as_str().unwrap_or_default();
                if !piece.is_empty() {
                    return Ok(vec![ModelEvent::ReasoningDelta(piece.to_string())]);
                }
            }
            Some("response.output_item.added") if event["item"]["type"] == "function_call" => {
                let item = &event["item"];
                let call = self.call_at(index);
                call.call_id = item["call_id"].as_str().unwrap_or_default().to_string();
                call.name = item["name"].as_str().unwrap_or_default().to_string();
                call.arguments = item["arguments"].as_str().unwrap_or_default().to_string();
                return Ok(vec![ModelEvent::ToolCallDelta]);
            }
            Some("response.function_call_arguments.delta") => {
                let piece = event["delta"].as_str().unwrap_or_default();
                self.call_at(index).arguments.push_str(piece);
                return Ok(vec![ModelEvent::ToolCallDelta]);
            }
            Some("response.completed") => {
                self.usage = responses_usage(&event["response"]["usage"]);
            }
            Some("response.function_call_arguments.done") => {
                if let Some(arguments) = event["arguments"].as_str() {
                    self.call_at(index).arguments = arguments.to_string();
                }
            }
            Some("response.refusal.done") => return Err(ModelError::Refusal),
            Some("response.failed") => {
                return Err(ModelError::Stream(
                    error_message(&event["response"])
                        .unwrap_or_else(|| "the provider reported an error".to_string()),
                ));
            }
            Some("error") => {
                return Err(ModelError::Stream(
                    error_message(&event)
                        .unwrap_or_else(|| "the provider reported an error".to_string()),
                ));
            }
            _ => {}
        }
        Ok(Vec::new())
    }

    /// The usage (if reported) and then the whole message.
    pub(crate) fn finish(self) -> Vec<ModelEvent> {
        let usage = self.usage;
        let mut content = Vec::new();
        if !self.text.is_empty() {
            content.push(ContentBlock::Text { text: self.text });
        }
        for (i, (_, call)) in self.calls.into_iter().enumerate() {
            content.push(ContentBlock::ToolUse {
                // The result has to name the call, so each needs some id.
                id: if call.call_id.is_empty() {
                    format!("call_{i}")
                } else {
                    call.call_id
                },
                name: call.name,
                // An unparsable input leaves the tool without arguments; the
                // tool then reports what is missing to the model.
                input: serde_json::from_str(&call.arguments).unwrap_or_else(|_| json!({})),
            });
        }
        usage
            .map(ModelEvent::Usage)
            .into_iter()
            .chain([ModelEvent::Message(content)])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ToolSpec;

    #[test]
    fn a_request_uses_the_responses_format() {
        let request = ModelRequest {
            messages: vec![
                ChatMessage::user_text("Hi"),
                ChatMessage::assistant(vec![
                    ContentBlock::Thinking {
                        thinking: "hmm".into(),
                        signature: "sig".into(),
                    },
                    ContentBlock::Text {
                        text: "Reading.".into(),
                    },
                    ContentBlock::ToolUse {
                        id: "a".into(),
                        name: "read_file".into(),
                        input: json!({ "path": "a.rs" }),
                    },
                ]),
                ChatMessage::user(vec![ContentBlock::ToolResult {
                    tool_use_id: "a".into(),
                    content: "no such file".into(),
                    is_error: true,
                }]),
            ],
            tools: vec![ToolSpec {
                name: "read_file",
                description: "Reads a file",
                input_schema: json!({ "type": "object" }),
            }],
            system: Some("Be brief.".into()),
            effort: Some(api_types::ReasoningEffort::Low),
            max_tokens: Some(5),
        };

        let body = request_body("m1", Some(64_000), &request);

        assert_eq!(body["model"], "m1");
        assert_eq!(body["store"], false);
        assert_eq!(body["instructions"], "Be brief.");
        assert_eq!(body["max_output_tokens"], 5);
        assert_eq!(body["reasoning"], json!({ "effort": "low" }));
        assert_eq!(
            body["tools"],
            json!([{
                "type": "function",
                "name": "read_file",
                "description": "Reads a file",
                "parameters": { "type": "object" },
            }])
        );
        assert_eq!(
            body["input"],
            json!([
                { "role": "user", "content": "Hi" },
                { "role": "assistant", "content": "Reading." },
                {
                    "type": "function_call",
                    "call_id": "a",
                    "name": "read_file",
                    "arguments": "{\"path\":\"a.rs\"}",
                },
                { "type": "function_call_output", "call_id": "a", "output": "Error: no such file" },
            ])
        );
    }

    #[test]
    fn an_image_a_tool_returned_follows_the_tool_results() {
        let request = ModelRequest {
            messages: vec![ChatMessage::user(vec![
                ContentBlock::ToolResult {
                    tool_use_id: "shot".into(),
                    content: "Screenshot attached.".into(),
                    is_error: false,
                },
                ContentBlock::Image {
                    source: crate::model::ImageSource::Base64 {
                        media_type: "image/png".into(),
                        data: "iVBORw0KGgo=".into(),
                    },
                },
                ContentBlock::ToolResult {
                    tool_use_id: "read".into(),
                    content: "body".into(),
                    is_error: false,
                },
            ])],
            tools: vec![],
            system: None,
            effort: None,
            max_tokens: None,
        };
        assert_eq!(
            request_body("m1", None, &request)["input"],
            json!([
                { "type": "function_call_output", "call_id": "shot", "output": "Screenshot attached." },
                { "type": "function_call_output", "call_id": "read", "output": "body" },
                { "role": "user", "content": [
                    { "type": "input_image", "image_url": "data:image/png;base64,iVBORw0KGgo=" },
                ] },
            ])
        );
    }

    #[test]
    fn an_image_is_an_input_image_item_with_a_data_url() {
        let request = ModelRequest {
            messages: vec![ChatMessage::user(vec![
                ContentBlock::Image {
                    source: crate::model::ImageSource::Base64 {
                        media_type: "image/jpeg".into(),
                        data: "/9j/4A==".into(),
                    },
                },
                ContentBlock::Text {
                    text: "Describe it".into(),
                },
            ])],
            tools: vec![],
            system: None,
            effort: None,
            max_tokens: None,
        };
        assert_eq!(
            request_body("m1", None, &request)["input"],
            json!([
                { "role": "user", "content": [
                    { "type": "input_image", "image_url": "data:image/jpeg;base64,/9j/4A==" },
                ] },
                { "role": "user", "content": "Describe it" },
            ])
        );
    }

    #[test]
    fn text_and_tool_calls_are_assembled_from_the_stream() {
        let mut assembler = ResponsesAssembler::default();
        let mut deltas = Vec::new();
        for event in [
            json!({ "type": "response.created" }),
            json!({ "type": "response.output_text.delta", "output_index": 0, "delta": "Hel" }),
            json!({ "type": "response.output_text.delta", "output_index": 0, "delta": "lo" }),
            json!({ "type": "response.output_item.added", "output_index": 1, "item": {
                "type": "function_call", "call_id": "c1", "name": "read_file", "arguments": "",
            } }),
            json!({ "type": "response.function_call_arguments.delta", "output_index": 1, "delta": "{\"pa" }),
            json!({ "type": "response.function_call_arguments.delta", "output_index": 1, "delta": "th\":\"a\"}" }),
            json!({ "type": "response.output_item.added", "output_index": 2, "item": {
                "type": "function_call", "call_id": "c2", "name": "list_dir", "arguments": "",
            } }),
            json!({ "type": "response.function_call_arguments.done", "output_index": 2, "arguments": "{}" }),
            json!({ "type": "response.completed" }),
        ] {
            deltas.extend(assembler.handle(&event.to_string()).unwrap());
        }
        assert_eq!(
            deltas,
            [
                ModelEvent::TextDelta("Hel".into()),
                ModelEvent::TextDelta("lo".into()),
                // Each call's start and argument pieces mark activity.
                ModelEvent::ToolCallDelta,
                ModelEvent::ToolCallDelta,
                ModelEvent::ToolCallDelta,
                ModelEvent::ToolCallDelta,
            ]
        );
        assert_eq!(
            assembler.finish(),
            [ModelEvent::Message(vec![
                ContentBlock::Text {
                    text: "Hello".into()
                },
                ContentBlock::ToolUse {
                    id: "c1".into(),
                    name: "read_file".into(),
                    input: json!({ "path": "a" }),
                },
                ContentBlock::ToolUse {
                    id: "c2".into(),
                    name: "list_dir".into(),
                    input: json!({}),
                },
            ])]
        );
    }

    #[test]
    fn reasoning_streams_and_usage_comes_before_the_message() {
        let mut assembler = ResponsesAssembler::default();
        let mut deltas = Vec::new();
        for event in [
            json!({ "type": "response.reasoning_summary_text.delta", "delta": "Think" }),
            json!({ "type": "response.output_text.delta", "delta": "Hi" }),
            json!({ "type": "response.completed", "response": { "usage": {
                "input_tokens": 1000,
                "input_tokens_details": { "cached_tokens": 800 },
                "output_tokens": 20
            } } }),
        ] {
            deltas.extend(assembler.handle(&event.to_string()).unwrap());
        }
        assert_eq!(
            deltas,
            [
                ModelEvent::ReasoningDelta("Think".into()),
                ModelEvent::TextDelta("Hi".into()),
            ]
        );
        let finished = assembler.finish();
        assert_eq!(
            finished[0],
            ModelEvent::Usage(api_types::Usage {
                input: 200,
                output: 20,
                cache_read: 800,
                cache_write: 0,
            })
        );
        assert!(matches!(finished[1], ModelEvent::Message(_)));
    }

    #[test]
    fn failures_in_the_stream_are_reported() {
        let mut assembler = ResponsesAssembler::default();
        let failed = json!({
            "type": "response.failed",
            "response": { "error": { "message": "overloaded" } },
        });
        assert_eq!(
            assembler.handle(&failed.to_string()),
            Err(ModelError::Stream("overloaded".into()))
        );
        assert_eq!(
            assembler.handle(&json!({ "type": "error", "message": "bad" }).to_string()),
            Err(ModelError::Stream("bad".into()))
        );
        assert_eq!(
            assembler.handle(&json!({ "type": "response.refusal.done" }).to_string()),
            Err(ModelError::Refusal)
        );
        assert!(matches!(
            assembler.handle("not json"),
            Err(ModelError::Stream(_))
        ));
    }
}
