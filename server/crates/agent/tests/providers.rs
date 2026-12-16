//! Model providers plug in through adapters (PRD §6.1 Models and reasoning
//! effort): a provider registered with the agent can be selected for a
//! session without changing the agent loop.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::{
    anthropic::{AnthropicProvider, DEFAULT_MODEL},
    model::{ModelClient, ModelError, ModelEvent, ModelRequest},
    providers::{CustomizableProvider, ModelChoice, ModelInfo, ModelProvider, Providers},
    tools::ToolBox,
    Agent, AgentError,
};
use api_types::{HeaderReason, SessionEvent, TurnEndReason};
use services::EventService;
use tokio::sync::mpsc;

/// A provider that answers every request with "<provider>:<model>".
struct EchoProvider {
    id: &'static str,
    models: Vec<&'static str>,
    calls: Arc<Mutex<Vec<String>>>,
}

struct EchoClient {
    label: String,
    calls: Arc<Mutex<Vec<String>>>,
}

impl ModelClient for EchoClient {
    fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        self.calls.lock().unwrap().push(self.label.clone());
        let (tx, rx) = mpsc::channel(4);
        let label = self.label.clone();
        tokio::spawn(async move {
            let _ = tx.send(Ok(ModelEvent::TextDelta(label))).await;
        });
        rx
    }
}

impl ModelProvider for EchoProvider {
    fn id(&self) -> &str {
        self.id
    }
    fn name(&self) -> &str {
        "Echo"
    }
    fn models(&self) -> Vec<ModelInfo> {
        self.models
            .iter()
            .map(|m| ModelInfo {
                id: m.to_string(),
                name: m.to_uppercase(),
                efforts: api_types::ReasoningEffort::ALL.to_vec(),
                // Model "x" says how long its context is; the others don't.
                details: agent::providers::reported_details(
                    "Echo",
                    &api_types::ProviderModel {
                        id: m.to_string(),
                        name: m.to_string(),
                        context_window: (*m == "x").then_some(128_000),
                        details: None,
                    },
                ),
            })
            .collect()
    }
    fn client(&self, model: &str) -> Arc<dyn ModelClient> {
        Arc::new(EchoClient {
            label: format!("{}:{model}", self.id),
            calls: self.calls.clone(),
        })
    }
}

fn echo(
    id: &'static str,
    models: Vec<&'static str>,
) -> (Arc<EchoProvider>, Arc<Mutex<Vec<String>>>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    (
        Arc::new(EchoProvider {
            id,
            models,
            calls: calls.clone(),
        }),
        calls,
    )
}

fn choice(provider: &str, model: &str) -> ModelChoice {
    ModelChoice {
        provider: provider.into(),
        model: model.into(),
        effort: None,
    }
}

#[tokio::test]
async fn a_session_that_changes_model_sends_its_next_message_to_the_new_one() {
    let (a, calls) = echo("a", vec!["x", "y"]);
    let mut providers = Providers::new();
    providers.register(a);
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::with_providers(providers, events);
    agent
        .open_session_with("s", ToolBox::new(std::env::temp_dir()), &choice("a", "x"))
        .unwrap();

    assert!(agent.set_model("s", &choice("a", "y")).unwrap());
    assert!(matches!(
        agent.set_model("s", &choice("a", "nope")),
        Err(AgentError::Model(_))
    ));
    assert!(!agent.set_model("closed", &choice("a", "y")).unwrap());

    agent.send_message("s", "hi").unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !matches!(
            rx.recv().await.unwrap().event,
            SessionEvent::TurnEnded {
                reason: TurnEndReason::Completed,
                ..
            }
        ) {}
    })
    .await
    .unwrap();
    assert_eq!(*calls.lock().unwrap(), vec!["a:y".to_string()]);
}

// ---- registry ----

#[test]
fn the_first_provider_and_its_first_model_are_the_default() {
    let (a, _) = echo("a", vec!["a1", "a2"]);
    let (b, _) = echo("b", vec!["b1"]);
    let mut providers = Providers::new();
    providers.register(a);
    providers.register(b);

    assert_eq!(providers.default_choice(), Some(choice("a", "a1")));
    assert_eq!(Providers::new().default_choice(), None);
}

#[test]
fn a_registered_provider_and_model_resolve_to_a_client() {
    let (a, _) = echo("a", vec!["a1"]);
    let mut providers = Providers::new();
    providers.register(a);

    assert!(providers.resolve(&choice("a", "a1")).is_ok());
    assert_eq!(
        providers.resolve(&choice("zzz", "a1")).err(),
        Some(ModelError::UnknownProvider("zzz".into()))
    );
    assert_eq!(
        providers.resolve(&choice("a", "nope")).err(),
        Some(ModelError::UnknownModel {
            provider: "a".into(),
            model: "nope".into()
        })
    );
}

#[test]
fn registering_the_same_id_again_replaces_the_provider() {
    let (first, _) = echo("a", vec!["old"]);
    let (second, _) = echo("a", vec!["new"]);
    let mut providers = Providers::new();
    providers.register(first);
    providers.register(second);

    assert_eq!(providers.list().len(), 1);
    assert_eq!(providers.default_choice(), Some(choice("a", "new")));
}

#[test]
fn the_anthropic_provider_offers_the_default_claude_model_first() {
    let provider = AnthropicProvider::new(None);
    assert_eq!(provider.id(), "anthropic");
    let models = provider.models();
    assert_eq!(models[0].id, DEFAULT_MODEL);
    assert!(models.iter().all(|m| m.id.starts_with("claude-")));
}

#[test]
fn a_provider_without_a_key_is_neither_listed_nor_the_default() {
    let keyless = AnthropicProvider::new(None);
    let key = keyless.key_handle();
    let mut providers = Providers::new();
    providers.register(Arc::new(keyless));
    let pick = choice("anthropic", DEFAULT_MODEL);

    assert_eq!(providers.default_choice(), None);
    let catalog = providers.catalog();
    assert!(catalog.providers.is_empty());
    assert_eq!(catalog.default, None);
    assert_eq!(
        providers.check_usable(&pick),
        Err(ModelError::MissingApiKey {
            provider: "Anthropic".into()
        })
    );

    *key.write().unwrap() = Some("sk-1".into());

    assert_eq!(providers.default_choice(), Some(pick.clone()));
    assert_eq!(providers.catalog().providers.len(), 1);
    assert_eq!(providers.check_usable(&pick), Ok(()));
}

#[test]
fn a_catalog_model_shows_the_shipped_catalog_figures() {
    let mut providers = Providers::new();
    providers.register(Arc::new(AnthropicProvider::new(Some("sk-1".into()))));
    let catalog = providers.catalog();
    let model = &catalog.providers[0].models[0];
    assert_eq!(model.id, DEFAULT_MODEL);
    let shipped = agent::catalog::source();
    for figure in [
        &model.details.context_window,
        &model.details.input_price,
        &model.details.output_price,
    ] {
        assert_eq!(figure.as_ref().map(|f| &f.source), Some(&shipped));
    }
}

#[test]
fn a_model_missing_from_the_catalog_has_no_figures() {
    let (a, _) = echo("a", vec!["a1"]);
    let mut providers = Providers::new();
    providers.register(a);
    let catalog = providers.catalog();
    assert_eq!(
        catalog.providers[0].models[0].details,
        api_types::ModelDetails::default()
    );
}

#[test]
fn a_figure_the_provider_reports_comes_before_the_catalogs() {
    let provider = AnthropicProvider::new(Some("sk-1".into())).customized(
        None,
        Some(&[api_types::ProviderModel {
            id: DEFAULT_MODEL.into(),
            name: "Opus".into(),
            context_window: Some(42),
            details: None,
        }]),
    );
    let mut providers = Providers::new();
    providers.register(provider);
    let details = providers.details("anthropic", DEFAULT_MODEL);
    let window = details.context_window.unwrap();
    assert_eq!(window.value, 42);
    assert_eq!(window.source.kind, api_types::FigureSourceKind::Provider);
    // The catalog still fills in what the provider did not say.
    assert_eq!(
        details.input_price.unwrap().source,
        agent::catalog::source()
    );
}

#[test]
fn a_gateway_figure_comes_first_then_the_catalogs_then_none() {
    use api_types::{Figure, FigureSource, FigureSourceKind, ModelDetails, ProviderModel};
    let spec = agent::openai_compat::PROVIDERS
        .iter()
        .find(|p| p.id == "openrouter")
        .unwrap();
    let gateway = FigureSource {
        kind: FigureSourceKind::Provider,
        name: "OpenRouter".into(),
        date: Some("2026-12-15".into()),
    };
    let reported = ModelDetails {
        input_price: Some(Figure {
            value: 1,
            source: gateway.clone(),
        }),
        ..ModelDetails::default()
    };
    let pick = |id: &str| ProviderModel {
        id: id.into(),
        name: id.into(),
        context_window: None,
        details: Some(reported.clone()),
    };
    let provider = agent::openai_compat::OpenAiCompatProvider::new(spec, Some("sk".into()))
        .customized(
            None,
            Some(&[pick("deepseek/deepseek-v4-pro"), pick("vendor/unlisted")]),
        );
    let mut providers = Providers::new();
    providers.register(provider);
    let models = &providers.catalog().providers[0].models;

    let listed = &models[0].details;
    let shipped = agent::catalog::details("openrouter", "deepseek/deepseek-v4-pro");
    assert!(shipped.input_price.is_some() && shipped.output_price.is_some());
    // The gateway's figure wins over the catalog's.
    assert_eq!(listed.input_price, reported.input_price);
    // A figure the gateway omits falls back to the catalog...
    assert_eq!(listed.output_price, shipped.output_price);
    assert_eq!(listed.context_window, shipped.context_window);
    // ...and to unknown when neither has it.
    let unlisted = &models[1].details;
    assert_eq!(unlisted.input_price, reported.input_price);
    assert_eq!(unlisted.output_price, None);
    assert_eq!(unlisted.context_window, None);
}

#[test]
fn a_figure_the_user_entered_comes_before_the_catalogs() {
    use api_types::{Figure, FigureSource, FigureSourceKind, ModelDetails, ProviderModel};
    let mine = Figure {
        value: 1,
        source: FigureSource {
            kind: FigureSourceKind::User,
            name: "You".into(),
            date: Some("2026-12-15".into()),
        },
    };
    let provider = AnthropicProvider::new(Some("sk-1".into())).customized(
        None,
        Some(&[ProviderModel {
            id: DEFAULT_MODEL.into(),
            name: "Opus".into(),
            context_window: None,
            details: Some(ModelDetails {
                input_price: Some(mine.clone()),
                ..ModelDetails::default()
            }),
        }]),
    );
    let mut providers = Providers::new();
    providers.register(provider);
    let shown = &providers.catalog().providers[0].models[0].details;
    let shipped = agent::catalog::details("anthropic", DEFAULT_MODEL);
    assert_ne!(shipped.input_price, Some(mine.clone()));
    assert_eq!(shown.input_price, Some(mine));
    assert_eq!(shown.output_price, shipped.output_price);
}

#[test]
fn the_first_configured_provider_is_the_default_whatever_its_position() {
    let (a, _) = echo("a", vec!["a1"]);
    let mut providers = Providers::new();
    providers.register(Arc::new(AnthropicProvider::new(None)));
    providers.register(a);

    assert_eq!(providers.default_choice(), Some(choice("a", "a1")));
    let listed: Vec<_> = providers
        .catalog()
        .providers
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(listed, ["a"]);
}

#[test]
fn an_effort_the_model_does_not_offer_is_not_sent() {
    use agent::openai_compat::{OpenAiCompatProvider, PROVIDERS};
    use api_types::ReasoningEffort::{High, Max, Medium};
    let mut providers = Providers::new();
    providers.register(Arc::new(OpenAiCompatProvider::new(
        PROVIDERS.iter().find(|p| p.id == "nvidia").unwrap(),
        None,
    )));
    let ultra = "nvidia/nemotron-3-ultra-550b-a55b";
    let with = |model: &str, effort| ModelChoice {
        provider: "nvidia".into(),
        model: model.into(),
        effort: Some(effort),
    };

    assert_eq!(providers.effort_for(&with(ultra, Medium)), Some(Medium));
    assert_eq!(providers.effort_for(&with(ultra, Max)), None);
    assert_eq!(
        providers.effort_for(&with("nvidia/nemotron-3.5-lightning-30b-a3b", High)),
        None
    );
    // A model it cannot look up keeps what the session saved.
    assert_eq!(providers.effort_for(&with("gone", High)), Some(High));
}

// ---- in a session ----

async fn reply_text(
    agent: &Agent,
    session: &str,
    rx: &mut tokio::sync::broadcast::Receiver<api_types::SessionEnvelope>,
) -> String {
    agent.send_message(session, "hi").unwrap();
    let mut text = String::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), rx.recv())
            .await
            .unwrap()
            .unwrap()
            .event;
        if event.session_id() != session {
            continue;
        }
        match event {
            SessionEvent::Output { chunk, .. } => text.push_str(&chunk),
            SessionEvent::TurnEnded {
                reason: TurnEndReason::Completed,
                ..
            } => return text,
            SessionEvent::TurnEnded {
                reason: TurnEndReason::Error { message, .. },
                ..
            } => panic!("{message}"),
            _ => {}
        }
    }
}

#[tokio::test]
async fn each_session_talks_to_the_provider_and_model_it_was_opened_with() {
    let (a, a_calls) = echo("a", vec!["a1"]);
    let (stub, stub_calls) = echo("stub", vec!["s1", "s2"]);
    let mut providers = Providers::new();
    providers.register(a);
    providers.register(stub);
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::with_providers(providers, events);
    let dir = std::env::temp_dir();

    agent.open_session("default", ToolBox::new(&dir));
    agent
        .open_session_with("picked", ToolBox::new(&dir), &choice("stub", "s2"))
        .unwrap();

    assert_eq!(reply_text(&agent, "default", &mut rx).await, "a:a1");
    assert_eq!(reply_text(&agent, "picked", &mut rx).await, "stub:s2");
    assert_eq!(*a_calls.lock().unwrap(), ["a:a1"]);
    assert_eq!(*stub_calls.lock().unwrap(), ["stub:s2"]);
}

#[tokio::test]
async fn opening_a_session_with_an_unknown_model_fails() {
    let (a, _) = echo("a", vec!["a1"]);
    let mut providers = Providers::new();
    providers.register(a);
    let agent = Agent::with_providers(providers, EventService::new());

    let result =
        agent.open_session_with("s", ToolBox::new(std::env::temp_dir()), &choice("a", "x"));
    assert!(matches!(result, Err(AgentError::Model(_))));
    assert!(!agent.is_open("s"));
}

#[tokio::test]
async fn an_agent_with_no_providers_reports_it_when_a_turn_starts() {
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::with_providers(Providers::new(), events);
    agent.open_session("s", ToolBox::new(std::env::temp_dir()));

    agent.send_message("s", "hi").unwrap();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), rx.recv())
            .await
            .unwrap()
            .unwrap()
            .event;
        if let SessionEvent::TurnEnded {
            reason: TurnEndReason::Error { message, .. },
            ..
        } = event
        {
            assert!(message.contains("no model provider"), "{message}");
            break;
        }
    }
}

#[tokio::test]
async fn the_session_effort_is_sent_with_every_request() {
    use agent::model::ModelRequest;
    use api_types::ReasoningEffort;

    /// Records the effort of each request.
    struct Recorder(Arc<Mutex<Vec<Option<ReasoningEffort>>>>);
    impl ModelClient for Recorder {
        fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            self.0.lock().unwrap().push(request.effort);
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("ok".into()))).await;
            });
            rx
        }
    }
    let seen = Arc::new(Mutex::new(Vec::new()));
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::new(Arc::new(Recorder(seen.clone())), events);
    let pick = ModelChoice {
        provider: "default".into(),
        model: "default".into(),
        effort: Some(ReasoningEffort::Low),
    };
    agent
        .open_session_with("s", ToolBox::new(std::env::temp_dir()), &pick)
        .unwrap();

    assert_eq!(reply_text(&agent, "s", &mut rx).await, "ok");
    assert_eq!(*seen.lock().unwrap(), [Some(ReasoningEffort::Low)]);
}

#[test]
fn a_session_approval_mode_is_kept_by_the_agent() {
    use api_types::ApprovalMode;
    let agent = Agent::new(
        Arc::new(EchoClient {
            label: "x".into(),
            calls: Arc::default(),
        }),
        EventService::new(),
    );
    agent.open_session("s", ToolBox::new(std::env::temp_dir()));
    // A session opened without a mode runs without approvals.
    assert_eq!(agent.approval_mode("s"), Some(ApprovalMode::FullAuto));
    assert!(agent.set_approval_mode("s", ApprovalMode::Ask));
    assert_eq!(agent.approval_mode("s"), Some(ApprovalMode::Ask));
    assert!(!agent.set_approval_mode("unknown", ApprovalMode::Ask));
    assert_eq!(agent.approval_mode("unknown"), None);
}

/// The events of `session` until its turn ends.
async fn one_turn(
    rx: &mut tokio::sync::broadcast::Receiver<api_types::SessionEnvelope>,
    session: &str,
) -> Vec<SessionEvent> {
    let mut out = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let event = rx.recv().await.unwrap().event;
            if event.session_id() != session {
                continue;
            }
            let end = matches!(event, SessionEvent::TurnEnded { .. });
            out.push(event);
            if end {
                return;
            }
        }
    })
    .await
    .unwrap();
    out
}

fn headers(events: &[SessionEvent]) -> Vec<(String, String, HeaderReason, usize)> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::RequestHeader {
                provider,
                model,
                reason,
                tools,
                ..
            } => Some((provider.clone(), model.clone(), *reason, tools.len())),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn request_headers_are_logged_first_and_after_a_model_change_only() {
    let (a, _) = echo("a", vec!["x", "y"]);
    let mut providers = Providers::new();
    providers.register(a);
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::with_providers(providers, events);
    let tools = ToolBox::new(std::env::temp_dir());
    // The echo model is not known to read images, so it is not offered screenshots.
    let offered = tools
        .specs()
        .iter()
        .filter(|s| s.name != "browser_screenshot")
        .count();
    agent
        .open_session_with("s", tools, &choice("a", "x"))
        .unwrap();

    agent.send_message("s", "one").unwrap();
    let first = one_turn(&mut rx, "s").await;
    agent.send_message("s", "two").unwrap();
    let second = one_turn(&mut rx, "s").await;
    assert!(agent.set_model("s", &choice("a", "y")).unwrap());
    agent.send_message("s", "three").unwrap();
    let third = one_turn(&mut rx, "s").await;

    assert_eq!(
        headers(&first),
        [("a".into(), "x".into(), HeaderReason::First, offered)]
    );
    // The context follows its header.
    let at = first
        .iter()
        .position(|e| matches!(e, SessionEvent::RequestHeader { .. }))
        .unwrap();
    assert!(matches!(
        &first[at + 1],
        SessionEvent::RequestContext { provider, model, context_window: Some(128_000), .. }
            if provider == "a" && model == "x"
    ));
    assert!(headers(&second).is_empty());
    assert_eq!(
        headers(&third),
        [("a".into(), "y".into(), HeaderReason::ModelChanged, offered)]
    );
    assert!(third.iter().any(|e| matches!(
        e,
        SessionEvent::AssistantMessage { provider, model, .. } if provider == "a" && model == "y"
    )));
}

#[tokio::test]
async fn a_model_change_is_logged_with_both_models() {
    let (a, _) = echo("a", vec!["x", "y"]);
    let mut providers = Providers::new();
    providers.register(a);
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::with_providers(providers, events);
    agent
        .open_session_with("s", ToolBox::new(std::env::temp_dir()), &choice("a", "x"))
        .unwrap();

    assert!(agent.set_model("s", &choice("a", "x")).unwrap());
    assert!(agent.set_model("s", &choice("a", "y")).unwrap());

    let event = rx.try_recv().unwrap().event;
    assert!(matches!(
        event,
        SessionEvent::ModelChanged { from: Some(ref from), ref to, .. }
            if from.model == "x" && to.model == "y" && to.provider == "a"
    ));
    // Choosing the model already in use logs nothing.
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_request_header_holds_no_more_than_its_listed_fields() {
    let header = SessionEvent::RequestHeader {
        session_id: "s".into(),
        provider: "a".into(),
        model: "x".into(),
        max_tokens: None,
        tools: Vec::new(),
        reason: HeaderReason::First,
    };
    let value = serde_json::to_value(&header).unwrap();
    let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "max_tokens",
            "model",
            "provider",
            "reason",
            "session_id",
            "tools",
            "type"
        ]
    );
}
