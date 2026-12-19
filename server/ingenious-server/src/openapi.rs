//! The host's OpenAPI document (Issue #480): a description of the API
//! other apps call with a local API key, served at `/api/openapi.json`.
//! Settings → Local API reads it to list endpoints in its playground.
//!
//! It covers the keyed endpoints only (the OpenAI-compatible routes and the
//! MCP server); the routes the app itself uses are not a public contract.

use std::sync::Arc;

use axum::{routing::get, Json, Router};
use serde_json::{json, Value};

use crate::state::AppState;

/// The route, under `/api`.
pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/openapi.json", get(document))
}

async fn document() -> Json<Value> {
    Json(spec())
}

fn error_response(description: &str) -> Value {
    json!({
        "description": description,
        "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Error"}}}
    })
}

/// The OpenAPI 3.1 document. Each operation names the key scope it needs
/// in `x-ingenious-scope`.
// i18n: not translatable (an API contract read by machines)
pub fn spec() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Ingenious local API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "OpenAI-compatible endpoints and an MCP server, called with a key made in Settings → Local API. Send it as `Authorization: Bearer <key>`."
        },
        "security": [{"apiKey": []}],
        "paths": {
            "/v1/models": {
                "get": {
                    "operationId": "listModels",
                    "summary": "List the models",
                    "description": "Every configured model, named provider/model.",
                    "x-ingenious-scope": "models",
                    "responses": {
                        "200": {
                            "description": "The models",
                            "content": {"application/json": {"schema": {"$ref": "#/components/schemas/ModelList"}}}
                        },
                        "401": error_response("The key is missing or not valid"),
                        "403": error_response("The key lacks the models scope"),
                        "429": error_response("The key is past its rate limit")
                    }
                }
            },
            "/v1/chat/completions": {
                "post": {
                    "operationId": "createChatCompletion",
                    "summary": "Chat with a model",
                    "description": "OpenAI's chat completions shape. Set stream to true for server-sent events.",
                    "x-ingenious-scope": "chat",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {"$ref": "#/components/schemas/ChatRequest"},
                                "example": {"model": "ollama/llama3.2", "messages": [{"role": "user", "content": "Say hi"}]}
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "The reply, or a stream of chunks when stream is true",
                            "content": {
                                "application/json": {"schema": {"$ref": "#/components/schemas/ChatCompletion"}},
                                "text/event-stream": {"schema": {"type": "string"}}
                            }
                        },
                        "400": error_response("The request is not valid"),
                        "401": error_response("The key is missing or not valid"),
                        "403": error_response("The key lacks the chat scope"),
                        "429": error_response("The key is past its rate limit")
                    }
                }
            },
            "/mcp": {
                "post": {
                    "operationId": "mcpCall",
                    "summary": "Call the MCP server",
                    "description": "A JSON-RPC 2.0 message for the Model Context Protocol over Streamable HTTP.",
                    "x-ingenious-scope": "mcp",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {"$ref": "#/components/schemas/JsonRpcRequest"},
                                "example": {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "The JSON-RPC answer",
                            "content": {"application/json": {"schema": {"type": "object"}}}
                        },
                        "401": error_response("The key is missing or not valid"),
                        "403": error_response("The key lacks the mcp scope")
                    }
                }
            }
        },
        "components": {
            "securitySchemes": {
                "apiKey": {"type": "http", "scheme": "bearer", "description": "A local API key, starting ing_"}
            },
            "schemas": {
                "Error": {
                    "type": "object",
                    "properties": {
                        "error": {
                            "type": "object",
                            "properties": {
                                "message": {"type": "string"},
                                "type": {"type": "string"},
                                "code": {"type": "string"}
                            }
                        }
                    }
                },
                "ModelList": {
                    "type": "object",
                    "properties": {
                        "object": {"const": "list"},
                        "data": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "id": {"type": "string"},
                                    "object": {"const": "model"},
                                    "owned_by": {"type": "string"}
                                }
                            }
                        }
                    }
                },
                "ChatRequest": {
                    "type": "object",
                    "required": ["model", "messages"],
                    "properties": {
                        "model": {"type": "string", "description": "provider/model, as /v1/models lists it"},
                        "messages": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["role"],
                                "properties": {
                                    "role": {"enum": ["system", "user", "assistant"]},
                                    "content": {"description": "Text, or a list of text parts"}
                                }
                            }
                        },
                        "stream": {"type": "boolean", "default": false},
                        "max_tokens": {"type": "integer", "minimum": 1},
                        "max_completion_tokens": {"type": "integer", "minimum": 1}
                    }
                },
                "ChatCompletion": {
                    "type": "object",
                    "properties": {
                        "id": {"type": "string"},
                        "object": {"const": "chat.completion"},
                        "model": {"type": "string"},
                        "choices": {"type": "array", "items": {"type": "object"}},
                        "usage": {"type": "object"}
                    }
                },
                "JsonRpcRequest": {
                    "type": "object",
                    "required": ["jsonrpc", "method"],
                    "properties": {
                        "jsonrpc": {"const": "2.0"},
                        "id": {},
                        "method": {"type": "string"},
                        "params": {"type": "object"}
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_route_serves_the_document() {
        assert_eq!(document().await.0, spec());
    }

    #[test]
    fn every_keyed_route_is_described_with_its_scope() {
        let spec = spec();
        assert_eq!(spec["openapi"], "3.1.0");
        for (path, method, scope) in [
            ("/v1/models", "get", "models"),
            ("/v1/chat/completions", "post", "chat"),
            ("/mcp", "post", "mcp"),
        ] {
            assert_eq!(
                spec["paths"][path][method]["x-ingenious-scope"], scope,
                "{path}"
            );
        }
    }

    #[test]
    fn every_scope_named_is_one_a_key_can_have() {
        let spec = spec();
        for (_, item) in spec["paths"].as_object().unwrap() {
            for (_, op) in item.as_object().unwrap() {
                let scope = op["x-ingenious-scope"].as_str().unwrap();
                assert!(api_types::ApiKeyScope::parse(scope).is_some(), "{scope}");
            }
        }
    }

    #[test]
    fn every_reference_points_at_a_schema_in_the_document() {
        let spec = spec();
        let text = spec.to_string();
        let schemas = spec["components"]["schemas"].as_object().unwrap();
        for part in text.split("#/components/schemas/").skip(1) {
            let name: String = part.chars().take_while(|c| c.is_alphanumeric()).collect();
            assert!(schemas.contains_key(&name), "{name}");
        }
    }
}
