# agent-client

A Rust client for the Ingenious host's
[agent event protocol](../../docs/protocol/agent-events.md), for the
desktop app, the browser (WASM) and apps outside Ingenious (PRD 2.0 §20,
Epic #418). `agent-ui` draws what it reads.

## Add it

It is a member of the `apps/ui` Cargo workspace and isn't on crates.io.
From a crate in this repository:

```toml
[dependencies]
agent-client = { path = "../../packages/agent-client" }
```

Build and test it from `apps/ui`:

```sh
cargo test -p agent-client
```

## Follow a run

`events` connects to a session's stream and yields what happens. It
reconnects with backoff (500 ms, doubling up to 30 s) and resumes after the
last event it delivered, so each event comes once. `AgentStore` folds the
events into runs a chat view can draw.

```rust,no_run
use agent_client::{AgentStore, ClientEvent, HttpConnector, Options, events};
use futures::StreamExt;

async fn follow() {
    let mut options = Options::new("http://127.0.0.1:3001", "SESSION_ID");
    // A paired device's token that may chat, for a host on another device
    // or a page the host doesn't serve.
    options.token = std::env::var("INGENIOUS_TOKEN").ok();

    let mut store = AgentStore::new();
    let mut stream = events(HttpConnector::default(), options);
    while let Some(event) = stream.next().await {
        match event {
            ClientEvent::Event(event) => {
                store.apply(&event);
            }
            ClientEvent::Disconnected { retry_in, .. } => {
                eprintln!("reconnecting in {retry_in:?}");
            }
            ClientEvent::Stopped(why) => {
                eprintln!("stopped: {why}");
                break;
            }
            _ => {}
        }
    }
    println!("{} runs", store.runs.len());
}
```

It stops for good when the host refuses (401, 403 or 404) or speaks
another major version of the protocol.

## Answer an approval

An `approval_requested` event shows up as an `Item::Approval` with no
decision. Answer it on the host; the answer comes back on the stream as
`approval_resolved`.

```rust,no_run
use agent_client::{ApprovalDecision, HttpConnector, Options};

async fn approve(call_id: &str) -> Result<(), agent_client::ClientError> {
    let options = Options::new("http://127.0.0.1:3001", "SESSION_ID");
    HttpConnector::default()
        .answer_approval(&options, call_id, ApprovalDecision::Approve)
        .await
}
```

## Bring your own transport

`SseParser` splits a stream's bytes into frames and `decode` reads one
frame, for callers that open the connection themselves. A type this
version doesn't know comes back as `Decoded::Unknown`, which callers skip.

```rust
use agent_client::{Decoded, SseParser, decode};

let mut parser = SseParser::new();
let bytes = b"id: 1\nevent: text_delta\ndata: {\"v\":\"1.0\",\"session_id\":\"s1\",\"seq\":1,\"ts\":0,\"type\":\"text_delta\",\"text\":\"Hi\"}\n\n";
for frame in parser.feed(bytes) {
    match decode(&frame) {
        Ok(Decoded::Event(event)) => assert_eq!(event.seq, 1),
        Ok(Decoded::Unknown { .. }) => {}
        Err(error) => panic!("{error}"),
    }
}
```

For other languages, the TypeScript SDK in
[`packages/agent-sdk-js`](../agent-sdk-js/README.md) speaks the same
protocol.
