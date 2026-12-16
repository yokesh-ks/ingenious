//! Images attached to a message (PRD §6.1 Image input).

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use agent::{
    model::{
        ChatMessage, ContentBlock, ImageSource, ModelClient, ModelError, ModelEvent, ModelRequest,
    },
    providers::{ModelChoice, ModelInfo, ModelProvider, Providers},
    tools::ToolBox,
    Agent, AgentError, MessageOptions,
};
use api_types::{
    Capability, FigureSource, FigureSourceKind, ImageAttachment, ImageInfo, MessageSource,
    ModelDetails, SessionEnvelope, SessionEvent,
};
use services::{
    log::{LogRecord, SessionLog},
    EventService,
};
use tokio::sync::{broadcast, mpsc, Semaphore};

/// A 1x1 PNG's first bytes, base64-encoded.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAAB";

/// Replays one scripted reply per request and records every request. With
/// `hold`, each reply waits for a permit first.
#[derive(Default)]
struct FakeModel {
    replies: Mutex<VecDeque<Vec<Result<ModelEvent, ModelError>>>>,
    requests: Mutex<Vec<ModelRequest>>,
    hold: Option<Arc<Semaphore>>,
}

impl FakeModel {
    fn replying(replies: Vec<Vec<Result<ModelEvent, ModelError>>>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into()),
            ..Self::default()
        })
    }

    fn requests(&self) -> Vec<ModelRequest> {
        self.requests.lock().unwrap().clone()
    }
}

impl ModelClient for FakeModel {
    fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        self.requests.lock().unwrap().push(request);
        let items = self.replies.lock().unwrap().pop_front().unwrap_or_default();
        let hold = self.hold.clone();
        let (tx, rx) = mpsc::channel(16);
        tokio::spawn(async move {
            if let Some(hold) = hold {
                hold.acquire().await.unwrap().forget();
            }
            for item in items {
                if tx.send(item).await.is_err() {
                    return;
                }
            }
        });
        rx
    }
}

/// Provider `p`, whose model `m` has `images` as its image support.
struct Provider {
    model: Arc<FakeModel>,
    images: Option<bool>,
}

impl ModelProvider for Provider {
    fn id(&self) -> &str {
        "p"
    }
    fn name(&self) -> &str {
        "P"
    }
    /// `m`, and `blind`, which is known not to read images.
    fn models(&self) -> Vec<ModelInfo> {
        let model = |id: &str, images: Option<bool>| ModelInfo {
            id: id.into(),
            name: id.to_uppercase(),
            efforts: Vec::new(),
            details: ModelDetails {
                images: images.map(|value| Capability {
                    value,
                    source: FigureSource {
                        kind: FigureSourceKind::User,
                        name: "test".into(),
                        date: None,
                    },
                }),
                ..ModelDetails::default()
            },
        };
        vec![model("m", self.images), model("blind", Some(false))]
    }
    fn client(&self, _: &str) -> Arc<dyn ModelClient> {
        self.model.clone()
    }
}

fn reply(text: &str) -> Vec<Result<ModelEvent, ModelError>> {
    vec![Ok(ModelEvent::TextDelta(text.into()))]
}

fn temp_dir(kind: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-images-{kind}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// An agent on `model`, whose image support is `images`, logging to `logs`,
/// with session `s1` open in `root`.
fn start(
    model: Arc<FakeModel>,
    images: Option<bool>,
    logs: &Path,
    root: &Path,
) -> (Agent, broadcast::Receiver<SessionEnvelope>) {
    let mut providers = Providers::new();
    providers.register(Arc::new(Provider { model, images }));
    let events = EventService::with_log(Arc::new(SessionLog::open(logs).unwrap()));
    let rx = events.subscribe();
    let agent = Agent::with_providers(providers, events);
    let choice = ModelChoice {
        provider: "p".into(),
        model: "m".into(),
        effort: None,
    };
    agent
        .open_session_with("s1", ToolBox::new(root), &choice)
        .unwrap();
    (agent, rx)
}

fn attachment(name: &str) -> ImageAttachment {
    ImageAttachment {
        name: name.into(),
        media_type: "image/png".into(),
        data: PNG.into(),
    }
}

fn with_images(images: Vec<ImageAttachment>) -> MessageOptions {
    MessageOptions {
        images,
        ..MessageOptions::default()
    }
}

async fn next(rx: &mut broadcast::Receiver<SessionEnvelope>) -> SessionEvent {
    tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("timed out waiting for a session event")
        .unwrap()
        .event
}

/// The events of `s1` until its turn ends.
async fn turn_events(rx: &mut broadcast::Receiver<SessionEnvelope>) -> Vec<SessionEvent> {
    let mut out = Vec::new();
    loop {
        let event = next(rx).await;
        let end = matches!(event, SessionEvent::TurnEnded { .. });
        out.push(event);
        if end {
            return out;
        }
    }
}

fn image_blocks(message: &ChatMessage) -> Vec<&ImageSource> {
    message
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Image { source } => Some(source),
            _ => None,
        })
        .collect()
}

fn png_info(name: &str) -> ImageInfo {
    ImageInfo {
        name: name.into(),
        media_type: "image/png".into(),
        bytes: 24,
    }
}

#[tokio::test]
async fn an_attached_image_reaches_the_model_and_the_log_names_it() {
    let (logs, root) = (temp_dir("logs"), temp_dir("project"));
    let model = FakeModel::replying(vec![reply("A login form")]);
    let (agent, mut rx) = start(model.clone(), Some(true), &logs, &root);
    agent
        .send_message_opts(
            "s1",
            "What is on this screenshot?",
            with_images(vec![attachment("shot.png")]),
        )
        .unwrap();
    let events = turn_events(&mut rx).await;

    let sent = &model.requests()[0].messages;
    let last = sent.last().unwrap();
    assert_eq!(
        image_blocks(last),
        vec![&ImageSource::Base64 {
            media_type: "image/png".into(),
            data: PNG.into(),
        }]
    );
    let texts: Vec<_> = last
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        texts,
        ["[Attached image: shot.png]", "What is on this screenshot?"]
    );

    let message = events
        .iter()
        .find_map(|event| match event {
            SessionEvent::UserMessage { text, images, .. } => Some((text.clone(), images.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        message,
        (
            "What is on this screenshot?".to_string(),
            vec![png_info("shot.png")]
        )
    );

    // The session log names the image and keeps it for a resume.
    let records = SessionLog::open(&logs).unwrap().read("s1").unwrap();
    assert!(records.iter().any(|record| matches!(
        record,
        LogRecord::Event { event: SessionEvent::UserMessage { images, .. }, .. }
            if images == &vec![png_info("shot.png")]
    )));
}

#[tokio::test]
async fn an_image_survives_a_restart_and_leaves_with_an_undo() {
    let (logs, root) = (temp_dir("logs"), temp_dir("project"));
    {
        let model = FakeModel::replying(vec![reply("A login form")]);
        let (agent, mut rx) = start(model, Some(true), &logs, &root);
        agent
            .send_message_opts("s1", "Look", with_images(vec![attachment("shot.png")]))
            .unwrap();
        turn_events(&mut rx).await;
    }

    // A new agent on the same log, as after a restart.
    let model = FakeModel::replying(vec![reply("Still a login form"), reply("Fresh")]);
    let (agent, mut rx) = start(model.clone(), Some(true), &logs, &root);
    agent.send_message("s1", "And now?").unwrap();
    turn_events(&mut rx).await;
    let resumed = &model.requests()[0].messages;
    assert_eq!(image_blocks(&resumed[0]).len(), 1, "{resumed:?}");

    agent.undo_last_message("s1").unwrap();
    agent.undo_last_message("s1").unwrap();
    agent.send_message("s1", "Start over").unwrap();
    turn_events(&mut rx).await;
    let after_undo = &model.requests()[1].messages;
    assert!(after_undo.iter().all(|m| image_blocks(m).is_empty()));
}

#[tokio::test]
async fn a_message_of_images_alone_is_sent() {
    let (logs, root) = (temp_dir("logs"), temp_dir("project"));
    let model = FakeModel::replying(vec![reply("Two mockups")]);
    let (agent, mut rx) = start(model.clone(), None, &logs, &root);
    agent
        .send_message_opts(
            "s1",
            "  ",
            with_images(vec![attachment("a.png"), attachment("b.png")]),
        )
        .unwrap();
    turn_events(&mut rx).await;
    let last = model.requests()[0].messages.last().cloned().unwrap();
    assert_eq!(image_blocks(&last).len(), 2);
    // No empty text block, which providers refuse.
    assert!(!last
        .content
        .iter()
        .any(|block| matches!(block, ContentBlock::Text { text } if text.trim().is_empty())));
}

#[tokio::test]
async fn an_image_that_cannot_be_sent_is_refused_before_any_turn() {
    let (logs, root) = (temp_dir("logs"), temp_dir("project"));
    let model = FakeModel::replying(vec![]);
    let (agent, _rx) = start(model.clone(), Some(true), &logs, &root);
    let heic = ImageAttachment {
        name: "photo.heic".into(),
        media_type: "image/heic".into(),
        data: PNG.into(),
    };
    let err = agent
        .send_message_opts("s1", "Look", with_images(vec![heic]))
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::Image(message) if message.contains("photo.heic")),
        "{err}"
    );
    assert!(!agent.is_running("s1"));
    assert!(model.requests().is_empty());
}

#[tokio::test]
async fn a_model_known_not_to_read_images_is_not_sent_them() {
    let (logs, root) = (temp_dir("logs"), temp_dir("project"));
    let model = FakeModel::replying(vec![reply("ok")]);
    let (agent, mut rx) = start(model.clone(), Some(false), &logs, &root);
    let err = agent
        .send_message_opts("s1", "Look", with_images(vec![attachment("shot.png")]))
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "m cannot read images; choose a model that can, or remove the images"
    );
    assert!(model.requests().is_empty());
    // Text alone still goes.
    agent.send_message("s1", "Hello").unwrap();
    turn_events(&mut rx).await;
    assert_eq!(model.requests().len(), 1);
}

#[tokio::test]
async fn an_image_sent_while_a_turn_runs_reaches_its_next_step() {
    let (logs, root) = (temp_dir("logs"), temp_dir("project"));
    let hold = Arc::new(Semaphore::new(0));
    let model = Arc::new(FakeModel {
        replies: Mutex::new(
            vec![
                vec![Ok(ModelEvent::Message(vec![ContentBlock::ToolUse {
                    id: "c1".into(),
                    name: "glob".into(),
                    input: serde_json::json!({ "pattern": "*" }),
                }]))],
                reply("Seen it"),
            ]
            .into(),
        ),
        hold: Some(hold.clone()),
        ..FakeModel::default()
    });
    let (agent, mut rx) = start(model.clone(), Some(true), &logs, &root);
    agent.send_message("s1", "Find the files").unwrap();
    // Wait until the turn is running before steering it.
    loop {
        if let SessionEvent::TurnStarted { .. } = next(&mut rx).await {
            break;
        }
    }
    agent
        .send_message_opts("s1", "Also this", with_images(vec![attachment("x.png")]))
        .unwrap();
    hold.add_permits(2);
    let events = turn_events(&mut rx).await;
    assert!(events.iter().any(|event| matches!(
        event,
        SessionEvent::UserMessage { source: MessageSource::Steering, images, .. }
            if images == &vec![png_info("x.png")]
    )));
    let requests = model.requests();
    let steered = requests[1].messages.last().unwrap();
    assert_eq!(image_blocks(steered).len(), 1, "{steered:?}");
    assert!(matches!(
        steered.content.first(),
        Some(ContentBlock::ToolResult { .. })
    ));
}

#[tokio::test]
async fn images_sent_earlier_go_as_a_note_to_a_model_that_cannot_read_them() {
    let (logs, root) = (temp_dir("logs"), temp_dir("project"));
    let model = FakeModel::replying(vec![reply("A chart"), reply("Noted")]);
    let (agent, mut rx) = start(model.clone(), Some(true), &logs, &root);
    agent
        .send_message_opts("s1", "Look", with_images(vec![attachment("chart.png")]))
        .unwrap();
    turn_events(&mut rx).await;
    agent
        .set_model(
            "s1",
            &ModelChoice {
                provider: "p".into(),
                model: "blind".into(),
                effort: None,
            },
        )
        .unwrap();
    agent.send_message("s1", "Summarise").unwrap();
    turn_events(&mut rx).await;

    let sent = &model.requests()[1].messages;
    assert!(sent.iter().all(|m| image_blocks(m).is_empty()), "{sent:?}");
    assert!(sent[0].content.contains(&ContentBlock::Text {
        text: agent::images::IMAGE_NOTE.into()
    }));
}

/// The tools a request offered, by name.
fn offered(request: &ModelRequest) -> Vec<&'static str> {
    request.tools.iter().map(|t| t.name).collect()
}

#[tokio::test]
async fn browser_screenshot_is_offered_only_to_a_model_known_to_read_images() {
    for (images, expected) in [(Some(true), true), (Some(false), false), (None, false)] {
        let (logs, root) = (temp_dir("logs"), temp_dir("project"));
        let model = FakeModel::replying(vec![reply("ok")]);
        let (agent, mut rx) = start(model.clone(), images, &logs, &root);
        agent.send_message("s1", "Look at the chart").unwrap();
        turn_events(&mut rx).await;
        let tools = offered(&model.requests()[0]);
        assert!(tools.contains(&"browser_state"), "{tools:?}");
        assert_eq!(
            tools.contains(&agent::browser::SCREENSHOT),
            expected,
            "images {images:?}: {tools:?}"
        );
    }
}

#[tokio::test]
async fn a_model_that_cannot_read_images_is_refused_a_screenshot() {
    let (logs, root) = (temp_dir("logs"), temp_dir("project"));
    let model = FakeModel::replying(vec![
        vec![Ok(ModelEvent::Message(vec![ContentBlock::ToolUse {
            id: "shot".into(),
            name: agent::browser::SCREENSHOT.into(),
            input: serde_json::json!({}),
        }]))],
        reply("ok"),
    ]);
    let (agent, mut rx) = start(model.clone(), Some(false), &logs, &root);
    agent.send_message("s1", "Look").unwrap();
    let events = turn_events(&mut rx).await;
    let output = events
        .iter()
        .find_map(|e| match e {
            SessionEvent::ToolResult {
                is_error: true,
                output,
                ..
            } => Some(output.clone()),
            _ => None,
        })
        .expect("the screenshot call fails");
    assert!(output.contains("cannot read images"), "{output}");
    // No image went to the model after the refusal.
    let second = model.requests()[1].messages.last().cloned().unwrap();
    assert!(image_blocks(&second).is_empty());
}

/// A stand-in browser whose screenshots are [`PNG`]; every other call gets
/// an empty result.
async fn screenshot_browser() -> String {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let socket = tokio_tungstenite::accept_async(stream).await.unwrap();
        let (mut sink, mut source) = socket.split();
        while let Some(Ok(Message::Text(text))) = source.next().await {
            let request: serde_json::Value = serde_json::from_str(text.as_str()).unwrap();
            let result = if request["method"] == "Page.captureScreenshot" {
                serde_json::json!({ "data": PNG })
            } else {
                serde_json::json!({})
            };
            let reply = serde_json::json!({ "id": request["id"], "result": result });
            if sink.send(Message::text(reply.to_string())).await.is_err() {
                break;
            }
        }
    });
    url
}

#[tokio::test]
async fn a_screenshot_reaches_the_model_right_after_its_result_and_the_row_shows_it() {
    let (logs, root) = (temp_dir("logs"), temp_dir("project"));
    let model = FakeModel::replying(vec![
        vec![Ok(ModelEvent::Message(vec![ContentBlock::ToolUse {
            id: "shot".into(),
            name: agent::browser::SCREENSHOT.into(),
            input: serde_json::json!({}),
        }]))],
        reply("A bar chart"),
    ]);
    let (agent, mut rx) = start(model.clone(), Some(true), &logs, &root);
    let browser = agent::browser::Browser::attach(&screenshot_browser().await)
        .await
        .unwrap();
    agent.adopt_browser("s1", browser).await;
    agent.send_message("s1", "Describe the chart").unwrap();
    let events = turn_events(&mut rx).await;

    let meta = events
        .iter()
        .find_map(|e| match e {
            SessionEvent::ToolResult {
                is_error: false,
                meta,
                ..
            } => meta.clone(),
            _ => None,
        })
        .expect("the screenshot's result carries details");
    assert_eq!(meta["screenshot"]["media_type"], "image/png");
    assert_eq!(meta["screenshot"]["data"], PNG);

    let results = model.requests()[1].messages.last().cloned().unwrap();
    assert!(matches!(
        &results.content[0],
        ContentBlock::ToolResult { tool_use_id, is_error: false, .. } if tool_use_id == "shot"
    ));
    assert_eq!(
        results.content[1],
        ContentBlock::Image {
            source: ImageSource::Base64 {
                media_type: "image/png".into(),
                data: PNG.into(),
            }
        }
    );
}
