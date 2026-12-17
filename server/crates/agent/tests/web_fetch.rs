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
    let count = Arc::new(AtomicUsize::new(0));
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
        .route("/huge", get(|| async { "y".repeat(40_000) }))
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
        .route("/to-private", get(|| async { Redirect::temporary("http://[::1]/article") }))
        .route(
            "/image",
            get(|| async { ([(axum::http::header::CONTENT_TYPE, "image/png")], "\u{89}PNG") }),
        )
        .route(
            "/count",
            get(move || {
                let count = count.clone();
                async move { (count.fetch_add(1, Ordering::SeqCst) + 1).to_string() }
            }),
        )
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
    let agent = Agent::new(model, events).with_web_limits(local());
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

/// The default limits, with the test server's loopback address allowed.
fn local() -> web::Limits {
    web::Limits {
        allowed: vec![std::net::Ipv4Addr::LOCALHOST.into()],
        ..Default::default()
    }
}

fn quick() -> web::Limits {
    web::Limits {
        allowed: vec![std::net::Ipv4Addr::LOCALHOST.into()],
        timeout: Duration::from_secs(1),
        max_bytes: 1_000,
        max_chars: 500,
        retries: 2,
        backoff: Duration::from_millis(10),
        redirects: 3,
        ..Default::default()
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

#[tokio::test]
async fn private_loopback_and_link_local_addresses_are_refused() {
    let base = serve().await;
    let port = base.rsplit(':').next().unwrap();
    for url in [
        format!("{base}/article"),
        format!("http://localhost:{port}/article"),
        format!("http://[::1]:{port}/article"),
        "http://169.254.169.254/latest/meta-data".to_string(),
        "http://10.0.0.1/".to_string(),
        "http://[fd00::1]/".to_string(),
        "http://[::ffff:192.168.1.1]/".to_string(),
    ] {
        let (outcome, meta) = web::fetch(&url, &web::Limits::default()).await;
        assert!(outcome.is_error, "{url}");
        assert!(
            outcome.output.contains("refused to fetch"),
            "{url}: {}",
            outcome.output
        );
        assert!(meta.is_none());
    }

    // A redirect cannot lead into the user's own network either.
    let (outcome, _) = web::fetch(&format!("{base}/to-private"), &quick()).await;
    assert!(outcome.is_error);
    assert!(
        outcome
            .output
            .contains("refused to fetch http://[::1]/article"),
        "{}",
        outcome.output
    );
}

#[test]
fn only_public_addresses_count_as_public() {
    for private in [
        "127.0.0.1",
        "10.1.2.3",
        "172.16.0.1",
        "192.168.0.1",
        "169.254.1.1",
        "100.64.0.1",
        "0.0.0.0",
        "255.255.255.255",
        "224.0.0.1",
        "::1",
        "::",
        "fe80::1",
        "fc00::1",
        "::ffff:127.0.0.1",
        "64:ff9b::a00:1",
        "2001:db8::1",
    ] {
        assert!(web::is_private(private.parse().unwrap()), "{private}");
    }
    for public in [
        "1.1.1.1",
        "93.184.216.34",
        "2606:4700::1111",
        "64:ff9b::101:101",
    ] {
        assert!(!web::is_private(public.parse().unwrap()), "{public}");
    }
}

#[tokio::test]
async fn only_text_like_content_is_read() {
    let base = serve().await;
    let (outcome, meta) = web::fetch(&format!("{base}/image"), &quick()).await;
    assert!(outcome.is_error);
    assert!(outcome.output.contains("image/png"), "{}", outcome.output);
    assert!(
        outcome.output.contains("reads only text"),
        "{}",
        outcome.output
    );
    assert_eq!(meta.unwrap()["content_type"], "image/png");
}

#[tokio::test]
async fn a_fetched_page_is_kept_with_its_time_and_source_until_it_expires() {
    let base = serve().await;
    let fetcher = web::Fetcher::new(local());
    let url = format!("{base}/count");
    let (first, meta) = fetcher.fetch(&url).await;
    assert_eq!(first.output, "1");
    let meta = meta.unwrap();
    assert_eq!(meta["cached"], false);
    assert_eq!(meta["url"], url);
    let fetched_at = meta["fetched_at"].as_u64().unwrap();
    assert!(meta["expires_at"].as_u64().unwrap() > fetched_at);

    let (again, meta) = fetcher.fetch(&url).await;
    assert_eq!(again.output, "1");
    let meta = meta.unwrap();
    assert_eq!(meta["cached"], true);
    assert_eq!(meta["fetched_at"].as_u64(), Some(fetched_at));
    assert_eq!(meta["url"], url);

    let short = web::Fetcher::new(web::Limits {
        cache_ttl: Duration::from_millis(50),
        ..local()
    });
    assert_eq!(short.fetch(&url).await.0.output, "2");
    tokio::time::sleep(Duration::from_millis(100)).await;
    let (fresh, meta) = short.fetch(&url).await;
    assert_eq!(fresh.output, "3");
    assert_eq!(meta.unwrap()["cached"], false);
}

/// An agent with the network on, `policy` in force and its audit kept,
/// that fetches `url` once.
fn with_policy(
    url: &str,
    policy: api_types::WebFetchPolicy,
) -> (
    Agent,
    broadcast::Receiver<SessionEnvelope>,
    Arc<Mutex<Vec<api_types::WebFetchRecord>>>,
) {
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
    let rx = events.subscribe();
    let kept = Arc::new(Mutex::new(Vec::new()));
    let sink = kept.clone();
    let agent = Agent::new(model, events)
        .with_web_limits(local())
        .with_web_audit(Arc::new(move |record| sink.lock().unwrap().push(record)));
    agent.set_web_policy(policy);
    agent.open_session("s1", ToolBox::new(&root));
    let mut sandbox = Policy::project(&root);
    sandbox.network = true;
    assert!(agent.set_sandbox_policy("s1", sandbox));
    agent.send_message("s1", "fetch").unwrap();
    (agent, rx, kept)
}

fn outcomes(kept: &Mutex<Vec<api_types::WebFetchRecord>>) -> Vec<api_types::WebFetchOutcome> {
    kept.lock().unwrap().iter().map(|r| r.outcome).collect()
}

#[tokio::test]
async fn a_blocked_domain_is_refused_and_audited() {
    use api_types::{WebFetchOutcome, WebFetchPolicy};
    let base = serve().await;
    let url = format!("{base}/page");
    let policy = WebFetchPolicy {
        deny: vec!["127.0.0.1".into()],
        ..WebFetchPolicy::default()
    };
    let (_agent, mut rx, kept) = with_policy(&url, policy);
    let (output, is_error, _) = result(&mut rx).await;
    assert!(is_error);
    assert!(output.contains("block 127.0.0.1"), "{output}");
    assert_eq!(outcomes(&kept), vec![WebFetchOutcome::Blocked]);
    assert_eq!(kept.lock().unwrap()[0].url, url);
}

#[tokio::test]
async fn allowed_only_mode_refuses_an_unlisted_site() {
    use api_types::{WebFetchMode, WebFetchPolicy};
    let base = serve().await;
    let policy = WebFetchPolicy {
        mode: WebFetchMode::AllowedOnly,
        allow: vec!["docs.rs".into()],
        ..WebFetchPolicy::default()
    };
    let (_agent, mut rx, _) = with_policy(&format!("{base}/page"), policy);
    let (output, is_error, _) = result(&mut rx).await;
    assert!(is_error);
    assert!(output.contains("allow only"), "{output}");
}

#[tokio::test]
async fn an_ask_first_domain_waits_for_the_user_and_each_answer_is_audited() {
    use api_types::{ApprovalDecision, ApprovalKind, WebFetchOutcome, WebFetchPolicy};
    let base = serve().await;
    let url = format!("{base}/page");
    for (answer, expected) in [
        (ApprovalDecision::Approve, WebFetchOutcome::Fetched),
        (ApprovalDecision::Deny, WebFetchOutcome::Declined),
    ] {
        let policy = WebFetchPolicy {
            ask: vec!["127.0.0.1".into()],
            ..WebFetchPolicy::default()
        };
        let (agent, mut rx, kept) = with_policy(&url, policy);
        let request = loop {
            let event = tokio::time::timeout(Duration::from_secs(5), rx.recv())
                .await
                .expect("no approval card")
                .unwrap()
                .event;
            if let SessionEvent::ApprovalRequested { kind, command, .. } = event {
                break (kind, command);
            }
        };
        assert_eq!(request, (ApprovalKind::WebFetch, Some(url.clone())));
        assert!(agent.answer_approval("s1", "t1", answer));
        let (output, is_error, _) = result(&mut rx).await;
        assert_eq!(is_error, answer == ApprovalDecision::Deny, "{output}");
        assert_eq!(outcomes(&kept), vec![expected]);
    }
}

/// Runs one turn in which the model fetches each of `urls` in its own
/// step, in a chat set to `mode`, and returns each result and the mode the
/// turn started with.
async fn fetch_in_mode(
    urls: &[String],
    mode: api_types::SearchMode,
) -> (Vec<(String, bool)>, Option<api_types::SearchMode>) {
    let root = std::env::temp_dir();
    let mut steps: VecDeque<Vec<ModelEvent>> = urls
        .iter()
        .enumerate()
        .map(|(i, url)| {
            vec![ModelEvent::Message(vec![ContentBlock::ToolUse {
                id: format!("t{i}"),
                name: WEB_FETCH.into(),
                input: json!({ "url": url }),
            }])]
        })
        .collect();
    steps.push_back(vec![ModelEvent::TextDelta("ok".into())]);
    let model = Arc::new(FakeModel {
        replies: Mutex::new(steps),
    });
    let events = EventService::new();
    let mut rx = events.subscribe();
    let agent = Agent::new(model, events).with_web_limits(local());
    agent.open_session("s1", ToolBox::new(&root));
    let mut policy = Policy::project(&root);
    policy.network = true;
    assert!(agent.set_sandbox_policy("s1", policy));
    assert!(agent.set_search_mode("s1", Some(mode)));
    assert_eq!(agent.search_mode("s1"), Some(mode));

    agent.send_message("s1", "search").unwrap();
    let mut started = None;
    let mut results = Vec::new();
    while results.len() < urls.len() {
        let event = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("timed out waiting for a result")
            .unwrap()
            .event;
        match event {
            SessionEvent::TurnStarted { search_mode, .. } => started = search_mode,
            SessionEvent::ToolResult {
                output, is_error, ..
            } => results.push((output, is_error)),
            _ => {}
        }
    }
    (results, started)
}

#[tokio::test]
async fn the_search_mode_caps_the_pages_one_answer_fetches() {
    let base = serve().await;
    let urls: Vec<String> = ["plain", "page", "article"]
        .iter()
        .map(|p| format!("{base}/{p}"))
        .collect();
    let (results, started) = fetch_in_mode(&urls, api_types::SearchMode::Speed).await;
    assert_eq!(started, Some(api_types::SearchMode::Speed));
    assert!(!results[0].1 && !results[1].1, "{results:?}");
    assert!(results[2].1, "the third fetch is over Speed's two");
    assert!(
        results[2].0.contains("speed search mode"),
        "{}",
        results[2].0
    );

    let (results, _) = fetch_in_mode(&urls, api_types::SearchMode::Balanced).await;
    assert!(results.iter().all(|(_, error)| !error), "{results:?}");
}

#[tokio::test]
async fn the_search_mode_cuts_pages_past_its_token_budget() {
    let base = serve().await;
    let urls = vec![format!("{base}/huge"), format!("{base}/plain")];
    let (results, _) = fetch_in_mode(&urls, api_types::SearchMode::Speed).await;
    let (page, error) = &results[0];
    assert!(!error);
    assert!(page.contains("The rest of the page was left out"), "{page}");
    assert!(
        page.matches('y').count() <= 32_000,
        "Speed keeps about 8,000 tokens"
    );
    assert!(results[1].1, "nothing is left for another page");
}
