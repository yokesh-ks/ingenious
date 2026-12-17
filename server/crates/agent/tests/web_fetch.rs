//! The web_fetch tool (PRD §6.1 Built-in tools, ADR 0014): fetches a page
//! as text, only when the session's sandbox allows the network.

use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use agent::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest},
    sandbox::Policy,
    tools::{ToolBox, WEB_FETCH},
    web, Agent,
};
use api_types::{SessionEnvelope, SessionEvent};
use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Redirect},
    routing::get,
    Router,
};
use serde_json::{json, Value};
use services::EventService;
use tokio::sync::{broadcast, mpsc};

#[derive(Default)]
struct FakeModel {
    replies: Mutex<VecDeque<Vec<ModelEvent>>>,
}

impl ModelClient for FakeModel {
    fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        let steps = self.replies.lock().unwrap().pop_front().unwrap_or_default();
        let (tx, rx) = mpsc::channel(16);
        tokio::spawn(async move {
            for step in steps {
                if tx.send(Ok(step)).await.is_err() {
                    return;
                }
            }
        });
        rx
    }
}

const ARTICLE: &str = r#"<html><head><title>Release notes</title>
<meta name="description" content="What changed in 2.0."></head>
<body><nav><a href="/">Home</a> <a href="/blog">Blog</a></nav>
<main><h1>Version 2.0</h1><p>See the <a href="/docs/upgrade">upgrade guide</a>.</p>
<ul><li>Faster</li><li>Smaller</li></ul>
<table><tr><th>Item</th><th>Before</th><th>After</th></tr><tr><td>Start</td><td>2 s</td><td>1 s</td></tr></table>
<img src="/chart.png" alt="Chart"></main><footer>Contact us</footer></body></html>"#;

/// A local server with an HTML page, a text file and a missing page, an
/// article, a redirect to it, a page that fails twice, a large page and a
/// slow one.
async fn serve() -> String {
    let flaky = Arc::new(AtomicUsize::new(0));
    let app = Router::new()
        .route("/article", get(|| async { Html(ARTICLE) }))
        .route("/moved", get(|| async { Redirect::permanent("/article") }))
        .route("/loop", get(|| async { Redirect::temporary("/loop") }))
        .route(
            "/flaky",
            get(move || {
                let flaky = flaky.clone();
                async move {
                    if flaky.fetch_add(1, Ordering::SeqCst) < 2 {
                        (StatusCode::SERVICE_UNAVAILABLE, "busy").into_response()
                    } else {
                        "third time".into_response()
                    }
                }
            }),
        )
        .route("/large", get(|| async { "x".repeat(10_000) }))
        .route(
            "/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_secs(3)).await;
                "late"
            }),
        )
        .route(
            "/page",
            get(|| async {
                Html("<html><body><h1>Release notes</h1><script>x()</script><p>Fixed &amp; shipped.</p></body></html>")
            }),
        )
        .route("/plain", get(|| async { "just text" }))
        .route("/gone", get(|| async { (StatusCode::NOT_FOUND, "no such page") }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

/// Runs one turn in which the model fetches `url`, with the network
/// allowed or not, and returns the tool result's text, error flag and meta.
async fn fetch(url: &str, network: bool) -> (String, bool, Option<Value>) {
    let root = std::env::temp_dir();
    let model = Arc::new(FakeModel {
        replies: Mutex::new(
            vec![
                vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
                    id: "t1".into(),
                    name: WEB_FETCH.into(),
                    input: json!({ "url": url }),
                }])],
                vec![ModelEvent::TextDelta("ok".into())],
            ]
            .into(),
        ),
    });
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::new(model, events);
    agent.open_session("s1", ToolBox::new(&root));
    let mut policy = Policy::project(&root);
    policy.network = network;
    assert!(agent.set_sandbox_policy("s1", policy));

    agent.send_message("s1", "fetch").unwrap();
    result(&mut rx).await
}

async fn result(rx: &mut broadcast::Receiver<SessionEnvelope>) -> (String, bool, Option<Value>) {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("timed out waiting for the result")
            .unwrap()
            .event;
        if let SessionEvent::ToolResult {
            output,
            is_error,
            meta,
            started_at,
            ended_at,
            ..
        } = event
        {
            assert!(started_at > 0 && ended_at >= started_at);
            return (output, is_error, meta);
        }
    }
}

#[tokio::test]
async fn without_network_access_nothing_is_fetched() {
    let base = serve().await;
    let (output, is_error, meta) = fetch(&format!("{base}/page"), false).await;
    assert!(is_error);
    assert!(output.contains("Network access is off"), "{output}");
    assert!(meta.is_none());
}

#[tokio::test]
async fn an_html_page_comes_back_as_text_with_its_details() {
    let base = serve().await;
    let (output, is_error, meta) = fetch(&format!("{base}/page"), true).await;
    assert!(!is_error, "{output}");
    assert_eq!(
        output,
        format!("URL: {base}/page\n\n# Release notes\n\nFixed & shipped.")
    );
    let meta = meta.unwrap();
    assert_eq!(meta["status"], 200);
    assert!(meta["content_type"].as_str().unwrap().contains("html"));
}

#[tokio::test]
async fn plain_text_is_returned_as_is() {
    let base = serve().await;
    let (output, is_error, _) = fetch(&format!("{base}/plain"), true).await;
    assert!(!is_error);
    assert_eq!(output, "just text");
}

#[tokio::test]
async fn an_http_error_is_a_failed_result_with_its_status() {
    let base = serve().await;
    let (output, is_error, meta) = fetch(&format!("{base}/gone"), true).await;
    assert!(is_error);
    assert!(output.starts_with("HTTP 404"), "{output}");
    assert_eq!(meta.unwrap()["status"], 404);
}

#[tokio::test]
async fn only_http_urls_are_fetched() {
    let (output, is_error, _) = fetch("file:///etc/hosts", true).await;
    assert!(is_error);
    assert!(output.contains("only http and https"), "{output}");
    let (output, is_error, _) = fetch("not a url", true).await;
    assert!(is_error);
    assert!(output.contains("invalid URL"), "{output}");
}

#[tokio::test]
async fn an_article_comes_back_as_markdown_with_its_title_and_links() {
    let base = serve().await;
    let (output, is_error, meta) = fetch(&format!("{base}/moved"), true).await;
    assert!(!is_error, "{output}");
    assert_eq!(
        output,
        format!(
            "Title: Release notes\nURL: {base}/article\nDescription: What changed in 2.0.\n\n\
             # Version 2.0\n\nSee the [upgrade guide]({base}/docs/upgrade).\n\n- Faster\n- Smaller\n\n\
             | Item | Before | After |\n| --- | --- | --- |\n| Start | 2 s | 1 s |\n\n![Chart]({base}/chart.png)"
        )
    );
    let meta = meta.unwrap();
    assert_eq!(meta["url"], format!("{base}/article"));
    assert_eq!(meta["requested_url"], format!("{base}/moved"));
    assert_eq!(meta["title"], "Release notes");
    assert_eq!(
        (
            meta["links"].clone(),
            meta["images"].clone(),
            meta["tables"].clone()
        ),
        (json!(1), json!(1), json!(1))
    );
}

fn quick() -> web::Limits {
    web::Limits {
        timeout: Duration::from_secs(1),
        max_bytes: 1_000,
        max_chars: 500,
        retries: 2,
        backoff: Duration::from_millis(10),
        redirects: 3,
    }
}

#[tokio::test]
async fn a_failure_that_may_pass_is_tried_again() {
    let base = serve().await;
    let (outcome, meta) = web::fetch(&format!("{base}/flaky"), &quick()).await;
    assert!(!outcome.is_error, "{}", outcome.output);
    assert_eq!(outcome.output, "third time");
    assert_eq!(meta.unwrap()["attempts"], 3);
}

#[tokio::test]
async fn size_and_time_limits_stop_large_and_slow_pages() {
    let base = serve().await;
    let (outcome, meta) = web::fetch(&format!("{base}/large"), &quick()).await;
    assert!(!outcome.is_error);
    assert!(outcome.output.starts_with(&"x".repeat(500)));
    assert!(outcome
        .output
        .ends_with("[The page was longer; this is its beginning.]"));
    let meta = meta.unwrap();
    assert_eq!(meta["bytes"], 1_000);
    assert_eq!(meta["truncated"], true);

    let limits = web::Limits {
        retries: 0,
        ..quick()
    };
    let started = std::time::Instant::now();
    let (outcome, _) = web::fetch(&format!("{base}/slow"), &limits).await;
    assert!(outcome.is_error);
    assert!(
        outcome.output.contains("did not answer within 1 seconds"),
        "{}",
        outcome.output
    );
    assert!(started.elapsed() < Duration::from_secs(3));

    let (outcome, _) = web::fetch(&format!("{base}/loop"), &quick()).await;
    assert!(outcome.is_error);
    assert!(
        outcome.output.contains("more than 3 redirects"),
        "{}",
        outcome.output
    );
}
