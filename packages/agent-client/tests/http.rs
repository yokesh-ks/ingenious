//! The real HTTP connector against a small host that serves one stream,
//! closes it, and serves the rest when the client resumes.
#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;

use agent_client::{
    AGENT_EVENTS_VERSION, AgentEvent, AgentEventEnvelope, AgentStore, ApprovalDecision,
    ClientError, ClientEvent, HttpConnector, Options, TurnEndReason, events,
};
use futures::StreamExt;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

fn sse(seq: u64, event: AgentEvent) -> String {
    AgentEventEnvelope {
        v: AGENT_EVENTS_VERSION.into(),
        session_id: "s1".into(),
        seq,
        ts: 0,
        event,
    }
    .to_sse()
}

/// One request's head and body, read up to its content-length.
async fn read_request(socket: &mut tokio::net::TcpStream) -> String {
    let mut bytes = Vec::new();
    let mut buf = vec![0; 4096];
    loop {
        let n = socket.read(&mut buf).await.unwrap();
        bytes.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let Some(end) = text.find("\r\n\r\n") else {
            if n == 0 {
                return text;
            }
            continue;
        };
        let length = text[..end]
            .lines()
            .find_map(|l| {
                l.to_lowercase()
                    .strip_prefix("content-length:")
                    .map(|v| v.trim().to_string())
            })
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        if n == 0 || text.len() >= end + 4 + length {
            return text;
        }
    }
}

/// Answers each connection with the next body, recording request lines.
async fn host(bodies: Vec<(u16, String)>) -> (String, tokio::task::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = Vec::new();
        for (status, body) in bodies {
            let (mut socket, _) = listener.accept().await.unwrap();
            requests.push(read_request(&mut socket).await);
            let reply = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
            socket.shutdown().await.ok();
        }
        requests
    });
    (base, task)
}

#[tokio::test]
async fn it_streams_resumes_and_stops_on_a_missing_session() {
    let first = sse(
        1,
        AgentEvent::RunStarted {
            turn: 1,
            message: Some("hi".into()),
        },
    ) + ": keep-alive\n\n"
        + &sse(2, AgentEvent::TextDelta { text: "Hel".into() });
    let second = sse(2, AgentEvent::TextDelta { text: "Hel".into() })
        + &sse(3, AgentEvent::TextDelta { text: "lo".into() })
        + &sse(
            4,
            AgentEvent::RunFinished {
                turn: 1,
                reason: TurnEndReason::Completed,
            },
        );
    let (base, task) = host(vec![(200, first), (200, second), (404, String::new())]).await;
    let mut options = Options::new(base, "s1");
    options.token = Some("tok".into());
    options.backoff.first = Duration::from_millis(10);
    let mut store = AgentStore::new();
    let mut stream = events(HttpConnector::default(), options);
    let mut last = None;
    while let Some(event) = tokio::time::timeout(Duration::from_secs(10), stream.next())
        .await
        .expect("the stream moves on")
    {
        if let ClientEvent::Event(event) = &event {
            store.apply(event);
        }
        last = Some(event);
    }
    assert_eq!(last, Some(ClientEvent::Stopped(ClientError::Status(404))));
    let run = &store.runs[0];
    assert_eq!(run.ended, Some(TurnEndReason::Completed));
    assert!(matches!(&run.items[0], agent_client::Item::Text { text, .. } if text == "Hello"));

    let requests = task.await.unwrap();
    assert!(requests[0].starts_with("GET /api/sessions/s1/agent-events?after=0 "));
    assert!(requests[1].starts_with("GET /api/sessions/s1/agent-events?after=2 "));
    assert!(requests[2].starts_with("GET /api/sessions/s1/agent-events?after=4 "));
    assert!(
        requests[0]
            .to_lowercase()
            .contains("authorization: bearer tok")
    );
}

#[tokio::test]
async fn an_approval_answer_is_posted_with_the_token() {
    let (base, host) = host(vec![(204, String::new()), (404, String::new())]).await;
    let mut options = Options::new(base, "s 1");
    options.token = Some("tok".into());
    let connector = HttpConnector::default();
    connector
        .answer_approval(&options, "c1", ApprovalDecision::Deny)
        .await
        .unwrap();
    let missing = connector
        .answer_approval(&options, "c2", ApprovalDecision::Approve)
        .await;
    assert!(
        matches!(missing, Err(ClientError::Status(404))),
        "{missing:?}"
    );
    let requests = host.await.unwrap();
    assert!(
        requests[0].starts_with("POST /api/sessions/s%201/agent-events/approvals/c1 "),
        "{}",
        requests[0]
    );
    let lower = requests[0].to_lowercase();
    assert!(
        lower.contains("authorization: bearer tok"),
        "{}",
        requests[0]
    );
    assert!(
        requests[0].ends_with(r#"{"decision":"deny"}"#),
        "{}",
        requests[0]
    );
}
