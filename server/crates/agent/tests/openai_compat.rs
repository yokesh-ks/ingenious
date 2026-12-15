//! Runs the OpenAI-compatible adapter against a local stand-in for a provider,
//! so its HTTP and streaming are exercised without a network call.

use std::sync::{Arc, Mutex};

use agent::model::{ChatMessage, ContentBlock, ModelError, ModelEvent, ModelRequest};
use agent::openai_compat::{OpenAiCompatProvider, PROVIDERS};
use agent::providers::{ModelProvider, Providers};
use api_types::{ReasoningEffort, TurnEndReason};
use axum::{
    body::Body,
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::post,
    Router,
};

#[derive(Default, Clone)]
struct Seen {
    headers: Arc<Mutex<Option<HeaderMap>>>,
    body: Arc<Mutex<Option<serde_json::Value>>>,
}

async fn serve(status: StatusCode, body: &'static str) -> (String, Seen) {
    let seen = Seen::default();
    let s = seen.clone();
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |headers: HeaderMap, raw: String| {
            let s = s.clone();
            async move {
                *s.headers.lock().unwrap() = Some(headers);
                *s.body.lock().unwrap() = serde_json::from_str(&raw).ok();
                Response::builder()
                    .status(status)
                    .header("content-type", "text/event-stream")
                    .body(Body::from(body))
                    .unwrap()
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}/v1"), seen)
}

fn nvidia(key: Option<&str>, url: &str) -> OpenAiCompatProvider {
    let spec = PROVIDERS.iter().find(|p| p.id == "nvidia").unwrap();
    OpenAiCompatProvider::new(spec, key.map(String::from)).with_base_url(url)
}

fn request() -> ModelRequest {
    ModelRequest {
        messages: vec![ChatMessage::user_text("Say hi")],
        tools: vec![],
        system: None,
        effort: Some(ReasoningEffort::Low),
        max_tokens: None,
    }
}

const STREAM: &str = "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"content\":\"Hel\"}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"content\":\"lo\"},\"finish_reason\":\"stop\"}]}\n\n\
data: [DONE]\n\n";

async fn collect(provider: &OpenAiCompatProvider) -> Vec<Result<ModelEvent, ModelError>> {
    let model = &provider.models()[0].id;
    let mut rx = provider.client(model).stream(request());
    let mut events = Vec::new();
    while let Some(event) = rx.recv().await {
        events.push(event);
    }
    events
}

#[tokio::test]
async fn a_reply_streams_with_the_key_model_and_effort_sent() {
    let (url, seen) = serve(StatusCode::OK, STREAM).await;
    let provider = nvidia(Some("nv-key"), &url);

    assert_eq!(
        collect(&provider).await,
        vec![
            Ok(ModelEvent::TextDelta("Hel".into())),
            Ok(ModelEvent::TextDelta("lo".into())),
            Ok(ModelEvent::Message(vec![ContentBlock::Text {
                text: "Hello".into()
            }])),
        ]
    );
    let headers = seen.headers.lock().unwrap().clone().unwrap();
    assert_eq!(headers["authorization"], "Bearer nv-key");
    let body = seen.body.lock().unwrap().clone().unwrap();
    assert_eq!(body["model"], "minimaxai/minimax-m3.1-flash");
    assert_eq!(body["reasoning_effort"], "low");
    assert_eq!(body["max_tokens"], 64_000);
    assert_eq!(body["messages"][0]["content"], "Say hi");
}

#[tokio::test]
async fn a_rejected_key_reports_the_providers_reason() {
    let (url, _) = serve(StatusCode::UNAUTHORIZED, r#"{"detail":"Bad token"}"#).await;
    let provider = nvidia(Some("bad"), &url);
    assert_eq!(
        collect(&provider).await,
        vec![Err(ModelError::Api {
            status: 401,
            message: "Bad token".into()
        })]
    );
}

#[tokio::test]
async fn no_key_makes_no_request_and_names_the_provider() {
    let (url, seen) = serve(StatusCode::OK, STREAM).await;
    let provider = nvidia(None, &url);

    let events = collect(&provider).await;

    assert_eq!(
        events,
        vec![Err(ModelError::MissingApiKey {
            provider: "NVIDIA".into()
        })]
    );
    assert!(seen.headers.lock().unwrap().is_none());
    assert!(!provider.is_configured());
}

#[tokio::test]
async fn an_open_client_follows_the_key_in_settings() {
    let (url, seen) = serve(StatusCode::OK, STREAM).await;
    let provider = nvidia(Some("old"), &url);
    let client = provider.client(&provider.models()[0].id);

    *provider.key_handle().write().unwrap() = Some("new".into());
    let mut rx = client.stream(request());
    while rx.recv().await.is_some() {}

    let headers = seen.headers.lock().unwrap().clone().unwrap();
    assert_eq!(headers["authorization"], "Bearer new");
}

#[tokio::test]
async fn its_key_can_be_tested_like_any_providers() {
    let (url, seen) = serve(StatusCode::OK, STREAM).await;
    let mut providers = Providers::new();
    providers.register(Arc::new(nvidia(Some("nv-key"), &url)));

    providers.test_key("nvidia").await.unwrap();

    let body = seen.body.lock().unwrap().clone().unwrap();
    assert_eq!(body["max_tokens"], 16);
    assert!(body.get("reasoning_effort").is_none());
}

#[tokio::test]
async fn each_model_offers_its_own_efforts_in_the_catalog() {
    use ReasoningEffort::{High, Max, Medium};
    let mut providers = Providers::new();
    providers.register(Arc::new(nvidia(Some("k"), "http://unused")));

    let catalog = providers.catalog();
    let models = &catalog.providers[0].models;
    let efforts = |id: &str| {
        models
            .iter()
            .find(|m| m.id == id)
            .unwrap()
            .efforts
            .as_slice()
    };

    assert_eq!(efforts("z-ai/glm-5.3-flash")[1..], [High, Max]);
    assert_eq!(efforts("nvidia/nemotron-3-ultra-550b-a55b"), [Medium, High]);
    assert!(efforts("nvidia/nemotron-3.5-lightning-30b-a3b").is_empty());
}

/// A stand-in that answers each request with the next reply and keeps every
/// request body.
async fn serve_script(replies: Vec<&'static str>) -> (String, Arc<Mutex<Vec<serde_json::Value>>>) {
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let recorded = bodies.clone();
    let replies = Arc::new(Mutex::new(replies.into_iter()));
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |raw: String| {
            let recorded = recorded.clone();
            let replies = replies.clone();
            async move {
                recorded
                    .lock()
                    .unwrap()
                    .push(serde_json::from_str::<serde_json::Value>(&raw).unwrap());
                let reply = replies
                    .lock()
                    .unwrap()
                    .next()
                    .expect("an unexpected request");
                Response::builder()
                    .status(StatusCode::OK)
                    .header("content-type", "text/event-stream")
                    .body(Body::from(reply))
                    .unwrap()
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}/v1"), bodies)
}

const CALLS_EDIT: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"Editing.\"}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call-1\",\"type\":\"function\",\"function\":{\"name\":\"edit\",\"arguments\":\"\"}}]}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"file_path\\\":\\\"a.txt\\\",\"}}]}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"old_string\\\":\\\"old\\\",\\\"new_string\\\":\\\"new\\\"}\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\n\
data: [DONE]\n\n";

const FINISHES: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"Done.\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";

/// Runs a turn on NVIDIA that edits a.txt, answering its approval card with
/// `decision`. Returns the folder and the request bodies sent.
async fn edit_on_nvidia(
    decision: api_types::ApprovalDecision,
) -> (std::path::PathBuf, Vec<serde_json::Value>) {
    use agent::{providers::ModelChoice, tools::ToolBox, Agent};
    use api_types::{ApprovalMode, SessionEvent};
    use std::time::Duration;

    let dir = std::env::temp_dir().join(format!("ig-nvidia-{}-{:?}", std::process::id(), decision));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), "old").unwrap();

    let (url, bodies) = serve_script(vec![CALLS_EDIT, FINISHES]).await;
    let mut providers = Providers::new();
    providers.register(Arc::new(nvidia(Some("nv-key"), &url)));
    let events = services::EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::with_providers(providers, events);
    let pick = ModelChoice {
        provider: "nvidia".into(),
        model: "minimaxai/minimax-m3.1-flash".into(),
        effort: Some(ReasoningEffort::High),
    };
    agent
        .open_session_with("s", ToolBox::new(&dir), &pick)
        .unwrap();
    assert!(agent.set_approval_mode("s", ApprovalMode::Ask));

    agent.send_message("s", "Change old to new").unwrap();

    let mut text = String::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .unwrap()
            .unwrap()
            .event;
        match event {
            SessionEvent::ApprovalRequested { call_id, path, .. } => {
                assert_eq!(call_id, "call-1");
                assert_eq!(path.as_deref(), Some("a.txt"));
                // The file waits for the answer.
                assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "old");
                assert!(agent.answer_approval("s", &call_id, decision));
            }
            SessionEvent::Output { chunk, .. } => text.push_str(&chunk),
            SessionEvent::TurnEnded {
                reason: TurnEndReason::Completed,
                ..
            } => break,
            SessionEvent::TurnEnded {
                reason: TurnEndReason::Error { message, .. },
                ..
            } => panic!("{message}"),
            _ => {}
        }
    }
    assert!(text.ends_with("Done."), "{text}");
    let bodies = bodies.lock().unwrap().clone();
    (dir, bodies)
}

#[tokio::test]
async fn an_approved_edit_runs_and_its_result_goes_back_to_the_model() {
    let (dir, bodies) = edit_on_nvidia(api_types::ApprovalDecision::Approve).await;

    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "new");
    assert_eq!(bodies.len(), 2);
    assert!(bodies[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["function"]["name"] == "edit"));
    assert_eq!(bodies[0]["reasoning_effort"], "high");

    let messages = bodies[1]["messages"].as_array().unwrap();
    let assistant = messages
        .iter()
        .find(|m| m["role"] == "assistant")
        .expect("the assistant's tool call is replayed");
    let call = &assistant["tool_calls"][0];
    assert_eq!(call["id"], "call-1");
    assert_eq!(call["function"]["name"], "edit");
    let arguments: serde_json::Value =
        serde_json::from_str(call["function"]["arguments"].as_str().unwrap()).unwrap();
    assert_eq!(arguments["new_string"], "new");
    let result = messages.last().unwrap();
    assert_eq!(result["role"], "tool");
    assert_eq!(result["tool_call_id"], "call-1");
    assert!(!result["content"].as_str().unwrap().starts_with("Error:"));
}

#[tokio::test]
async fn a_denied_edit_leaves_the_file_and_tells_the_model() {
    let (dir, bodies) = edit_on_nvidia(api_types::ApprovalDecision::Deny).await;

    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "old");
    let messages = bodies[1]["messages"].as_array().unwrap();
    let result = messages.last().unwrap();
    assert_eq!(result["role"], "tool");
    assert_eq!(result["tool_call_id"], "call-1");
}

fn picks() -> Vec<api_types::ProviderModel> {
    vec![api_types::ProviderModel {
        id: "gw-1".into(),
        name: "Gateway 1".into(),
        context_window: None,
        details: None,
    }]
}

/// Serves one fixed reply at `path` and records the headers and body.
async fn serve_at(path: &'static str, body: &'static str) -> (String, Seen) {
    let seen = Seen::default();
    let s = seen.clone();
    let app = Router::new().route(
        path,
        post(move |headers: HeaderMap, raw: String| {
            let s = s.clone();
            async move {
                *s.headers.lock().unwrap() = Some(headers);
                *s.body.lock().unwrap() = serde_json::from_str(&raw).ok();
                Response::builder()
                    .header("content-type", "text/event-stream")
                    .body(Body::from(body))
                    .unwrap()
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}"), seen)
}

async fn run(provider: &dyn ModelProvider) -> Vec<Result<ModelEvent, ModelError>> {
    let mut rx = provider.client("gw-1").stream(ModelRequest {
        effort: None,
        ..request()
    });
    let mut events = Vec::new();
    while let Some(event) = rx.recv().await {
        events.push(event);
    }
    events
}

fn hello() -> Vec<Result<ModelEvent, ModelError>> {
    vec![
        Ok(ModelEvent::TextDelta("Hello".into())),
        Ok(ModelEvent::Message(vec![ContentBlock::Text {
            text: "Hello".into(),
        }])),
    ]
}

#[tokio::test]
async fn a_custom_provider_can_use_the_responses_api() {
    let stream = "event: response.output_text.delta\n\
data: {\"type\":\"response.output_text.delta\",\"delta\":\"Hello\"}\n\n\
event: response.completed\ndata: {\"type\":\"response.completed\"}\n\n";
    let (url, seen) = serve_at("/v1/responses", stream).await;
    let provider =
        OpenAiCompatProvider::custom("gw", "Gateway", &format!("{url}/v1"), true, &picks());
    *provider.key_handle().write().unwrap() = Some("gw-key".into());

    assert_eq!(run(&provider).await, hello());

    let headers = seen.headers.lock().unwrap().clone().unwrap();
    assert_eq!(headers["authorization"], "Bearer gw-key");
    let body = seen.body.lock().unwrap().clone().unwrap();
    assert_eq!(body["model"], "gw-1");
    assert_eq!(body["input"][0]["content"], "Say hi");
}

#[tokio::test]
async fn a_custom_provider_can_use_the_messages_api() {
    let stream = "event: content_block_start\n\
data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n\
event: content_block_delta\n\
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello\"}}\n\n\
event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";
    let (url, seen) = serve_at("/v1/messages", stream).await;
    // A pasted /v1 is not doubled.
    let provider = agent::anthropic::AnthropicProvider::custom(
        "gw",
        "Gateway",
        &format!("{url}/v1/"),
        &picks(),
    );
    assert!(!provider.is_configured());
    *provider.key_handle().write().unwrap() = Some("gw-key".into());

    assert_eq!(run(&provider).await, hello());

    let headers = seen.headers.lock().unwrap().clone().unwrap();
    assert_eq!(headers["x-api-key"], "gw-key");
    assert!(
        headers.get("anthropic-beta").is_none(),
        "Anthropic's own only"
    );
    let body = seen.body.lock().unwrap().clone().unwrap();
    assert!(body.get("fallbacks").is_none(), "Anthropic's own only");
    assert_eq!(provider.id(), "gw");
    assert_eq!(provider.models()[0].name, "Gateway 1");
    assert!(provider.models()[0].efforts.is_empty());
}

#[tokio::test]
async fn a_custom_anthropic_provider_names_itself_when_it_has_no_key() {
    let provider =
        agent::anthropic::AnthropicProvider::custom("gw", "Gateway", "http://unused", &picks());
    let events = run(&provider).await;
    assert_eq!(
        events,
        vec![Err(ModelError::MissingApiKey {
            provider: "Gateway".into()
        })]
    );
}

#[tokio::test]
async fn a_fetched_model_id_drops_the_models_prefix() {
    let app = Router::new().route(
        "/v1/models",
        axum::routing::get(|| async {
            axum::Json(serde_json::json!({"data": [
                {"id": "models/gemini-x", "display_name": "Gemini X", "inputTokenLimit": 1048576},
                {"id": "models/gemini-y", "context_length": 131072},
                {"id": "vendor/models/z"},
            ]}))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let models = agent::providers::fetch_models(
        agent::providers::ModelListRequest {
            url: format!("http://{addr}/v1/models"),
            headers: vec![],
        },
        "Google",
    )
    .await
    .unwrap();

    let listed: Vec<_> = models
        .iter()
        .map(|m| (m.id.as_str(), m.name.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            ("gemini-x", "Gemini X"),
            ("gemini-y", "gemini-y"),
            ("vendor/models/z", "vendor/models/z"),
        ]
    );
    // The context window, when the list says it.
    let windows: Vec<_> = models
        .iter()
        .map(|m| m.details.as_ref().and_then(|d| d.context_window.as_ref()))
        .map(|f| f.map(|f| f.value))
        .collect();
    assert_eq!(windows, [Some(1_048_576), Some(131_072), None]);
}

/// The figures a model list served at `body` reports, from the provider `name`.
async fn listed_details(body: &'static str, name: &str) -> Vec<api_types::ProviderModel> {
    let app = Router::new().route(
        "/v1/models",
        axum::routing::get(move || async move { body }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    agent::providers::fetch_models(
        agent::providers::ModelListRequest {
            url: format!("http://{addr}/v1/models"),
            headers: vec![],
        },
        name,
    )
    .await
    .unwrap()
}

/// Trimmed from OpenRouter's `GET /api/v1/models`.
const OPENROUTER_MODELS: &str = r#"{"data":[
  {"id":"anthropic/claude-sonnet-5.5","name":"Anthropic: Claude Sonnet 5.5",
   "context_length":1000000,
   "architecture":{"modality":"text+image->text","input_modalities":["text","image","file"],
                   "output_modalities":["text"]},
   "pricing":{"prompt":"0.000002","completion":"0.00001","request":"0",
              "input_cache_read":"0.0000002","input_cache_write":"0.0000025"},
   "top_provider":{"context_length":1000000,"max_completion_tokens":128000},
   "supported_parameters":["max_tokens","reasoning","tools","tool_choice"]},
  {"id":"openrouter/auto","name":"Auto Router","context_length":2000000,
   "architecture":{"input_modalities":["text"]},
   "pricing":{"prompt":"-1","completion":"-1"},
   "supported_parameters":["max_tokens"]},
  {"id":"vendor/free-model:free","name":"Free model",
   "pricing":{"prompt":"0","completion":"0"}}
]}"#;

/// Trimmed from Vercel AI Gateway's `GET /v1/models`.
const VERCEL_MODELS: &str = r#"{"object":"list","data":[
  {"id":"openai/gpt-6.1-terra","object":"model","owned_by":"openai","name":"GPT-6.1 Terra",
   "type":"language","context_window":400000,"max_tokens":128000,
   "tags":["reasoning","tool-use","vision","file-input"],
   "pricing":{"input":"0.00000125","output":"0.00001","input_cache_read":"0.000000125"}},
  {"id":"zai/glm-5.3-flash","object":"model","name":"GLM 5.3 Flash","type":"language",
   "context_window":200000,"tags":["tool-use"],
   "pricing":{"input":"0.0000003","output":"0.0000012"}}
]}"#;

#[tokio::test]
async fn openrouter_figures_come_from_its_model_list_with_openrouter_as_source() {
    let models = listed_details(OPENROUTER_MODELS, "OpenRouter").await;
    let sonnet = models[0].details.clone().unwrap();
    let value = |f: &Option<api_types::Figure>| f.as_ref().map(|f| f.value);
    let flag = |f: &Option<api_types::Capability>| f.as_ref().map(|f| f.value);
    assert_eq!(value(&sonnet.context_window), Some(1_000_000));
    assert_eq!(value(&sonnet.max_output), Some(128_000));
    assert_eq!(value(&sonnet.input_price), Some(2_000_000));
    assert_eq!(value(&sonnet.output_price), Some(10_000_000));
    assert_eq!(value(&sonnet.cache_read_price), Some(200_000));
    assert_eq!(value(&sonnet.cache_write_price), Some(2_500_000));
    assert_eq!(flag(&sonnet.tools), Some(true));
    assert_eq!(flag(&sonnet.images), Some(true));
    assert_eq!(flag(&sonnet.reasoning), Some(true));
    let source = &sonnet.input_price.unwrap().source;
    assert_eq!(source.kind, api_types::FigureSourceKind::Provider);
    assert_eq!(source.name, "OpenRouter");
    assert_eq!(
        source.date.as_deref(),
        Some(agent::providers::today().as_str())
    );

    // A price that varies is unknown, and complete lists say what is missing.
    let auto = models[1].details.clone().unwrap();
    assert_eq!(value(&auto.input_price), None);
    assert_eq!(flag(&auto.tools), Some(false));
    assert_eq!(flag(&auto.images), Some(false));
    // A real zero price is kept, so it shows as free.
    let free = models[2].details.clone().unwrap();
    assert_eq!(value(&free.input_price), Some(0));
    assert_eq!(value(&free.context_window), None);
}

#[tokio::test]
async fn vercel_figures_come_from_its_model_list_and_a_missing_tag_says_nothing() {
    let models = listed_details(VERCEL_MODELS, "Vercel AI Gateway").await;
    let terra = models[0].details.clone().unwrap();
    let value = |f: &Option<api_types::Figure>| f.as_ref().map(|f| f.value);
    let flag = |f: &Option<api_types::Capability>| f.as_ref().map(|f| f.value);
    assert_eq!(value(&terra.context_window), Some(400_000));
    assert_eq!(value(&terra.max_output), Some(128_000));
    assert_eq!(value(&terra.input_price), Some(1_250_000));
    assert_eq!(value(&terra.output_price), Some(10_000_000));
    assert_eq!(value(&terra.cache_read_price), Some(125_000));
    assert_eq!(value(&terra.cache_write_price), None);
    assert_eq!(flag(&terra.tools), Some(true));
    assert_eq!(flag(&terra.images), Some(true));
    assert_eq!(flag(&terra.reasoning), Some(true));
    assert_eq!(terra.tools.unwrap().source.name, "Vercel AI Gateway");

    let glm = models[1].details.clone().unwrap();
    assert_eq!(flag(&glm.tools), Some(true));
    assert_eq!(flag(&glm.images), None);
    assert_eq!(flag(&glm.reasoning), None);
}
