//! Ollama against a local stand-in: its pulled models become the picker's
//! list, chats stream through its OpenAI-compatible endpoint, and a stopped
//! Ollama says so.

use agent::model::{ChatMessage, ModelError, ModelEvent, ModelRequest};
use agent::ollama::{OllamaError, OllamaProvider};
use agent::providers::{ModelProvider, Providers};
use axum::{
    body::Body,
    response::Response,
    routing::{get, post},
    Json, Router,
};
use std::sync::Arc;

const STREAM: &str =
    "data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"},\"finish_reason\":\"stop\"}]}\n\n\
data: [DONE]\n\n";

async fn fake_ollama() -> String {
    let app = Router::new()
        .route(
            "/api/tags",
            get(|| async {
                Json(serde_json::json!({"models": [
                    {"name": "llama3.2:latest", "size": 1},
                    {"name": "qwen2.5-coder:7b", "size": 2}
                ]}))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(|| async {
                Response::builder()
                    .header("content-type", "text/event-stream")
                    .body(Body::from(STREAM))
                    .unwrap()
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

/// An address nothing listens on.
async fn closed() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    format!("http://{addr}")
}

fn request() -> ModelRequest {
    ModelRequest {
        messages: vec![ChatMessage::user_text("Say hi")],
        tools: vec![],
        system: None,
        effort: None,
        max_tokens: None,
    }
}

#[tokio::test]
async fn pulled_models_are_offered_and_a_chat_streams_from_one() {
    let ollama = OllamaProvider::new(fake_ollama().await);
    assert!(!ollama.is_configured());
    let names = ollama.refresh().await.unwrap();
    assert_eq!(names, ["llama3.2:latest", "qwen2.5-coder:7b"]);

    let providers = Providers::new();
    providers.add(Arc::new(ollama.clone()));
    let catalog = providers.catalog();
    let offered = catalog
        .providers
        .iter()
        .find(|p| p.id == "ollama")
        .expect("ollama in the catalog");
    assert_eq!(offered.models[0].id, "llama3.2:latest");

    let mut rx = ollama.client("llama3.2:latest").stream(request());
    let mut text = String::new();
    while let Some(event) = rx.recv().await {
        if let ModelEvent::TextDelta(delta) = event.unwrap() {
            text.push_str(&delta);
        }
    }
    assert_eq!(text, "Hi");
}

#[tokio::test]
async fn a_stopped_ollama_offers_no_models_and_says_it_is_unreachable() {
    let url = closed().await;
    let ollama = OllamaProvider::new(url.clone());
    assert_eq!(
        ollama.refresh().await,
        Err(OllamaError::Unreachable(url.clone()))
    );
    assert!(!ollama.is_configured());

    let mut rx = ollama.client("llama3.2:latest").stream(request());
    match rx.recv().await {
        Some(Err(ModelError::Request(message))) => {
            assert!(message.contains("isn't reachable"), "{message}");
            assert!(message.contains(&url), "{message}");
        }
        other => panic!("{other:?}"),
    }
}

/// A stand-in whose replies take a moment, so requests overlap.
async fn slow_ollama() -> String {
    let app = Router::new()
        .route(
            "/api/tags",
            get(|| async {
                Json(serde_json::json!({"models": [{"name": "llama3.2", "size": 1}]}))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(|| async {
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                Response::builder()
                    .header("content-type", "text/event-stream")
                    .body(Body::from(STREAM))
                    .unwrap()
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

async fn all(
    mut rx: tokio::sync::mpsc::Receiver<Result<ModelEvent, ModelError>>,
) -> Vec<ModelEvent> {
    let mut events = Vec::new();
    while let Some(event) = rx.recv().await {
        events.push(event.unwrap());
    }
    events
}

#[tokio::test]
async fn requests_for_two_local_models_take_turns_and_say_where_they_wait() {
    let ollama = OllamaProvider::new(slow_ollama().await);
    let first = ollama.client("llama3.2").stream(request());
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    // The same model goes ahead beside the first; another model waits.
    let same = ollama.client("llama3.2").stream(request());
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let other = ollama.client("qwen2.5-coder:7b").stream(request());
    let (first, same, other) = tokio::join!(all(first), all(same), all(other));

    assert!(!first.iter().any(|e| matches!(e, ModelEvent::Queued(_))));
    assert!(!same.iter().any(|e| matches!(e, ModelEvent::Queued(_))));
    assert_eq!(other[0], ModelEvent::Queued(Some(1)));
    assert_eq!(other[1], ModelEvent::Queued(None));
    assert!(other
        .iter()
        .any(|e| matches!(e, ModelEvent::TextDelta(t) if t == "Hi")));
}
