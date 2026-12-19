//! A UI shakes hands with the host before it uses it (PRD 2.0 §17).
#![cfg(not(target_arch = "wasm32"))]

/// The handshake is a `POST` that carries the device token; a host from
/// before the handshake answers 404 and is asked for its protocol instead.
#[tokio::test]
async fn negotiate_shakes_hands_with_the_token_and_falls_back_on_an_old_host() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn answer(listener: &tokio::net::TcpListener, status: &str, body: &str) -> String {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buf = vec![0u8; 8192];
        let read = stream.read(&mut buf).await.unwrap();
        let request = String::from_utf8_lossy(&buf[..read]).into_owned();
        let reply = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(reply.as_bytes()).await.unwrap();
        request
    }

    let host_info = serde_json::to_string(&protocol::HostInfo::current()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let reply = format!("{{\"host\":{host_info},\"granted\":[\"chat\"],\"device_id\":\"d1\"}}");
    let server = tokio::spawn(async move {
        let first = answer(&listener, "200 OK", &reply).await;
        let second = answer(&listener, "404 Not Found", "").await;
        let third = answer(&listener, "200 OK", &host_info).await;
        (first, second, third)
    });

    let (host, _, _) = transport::Host::connect(
        transport::memory::MemoryConnector::default(),
        format!("http://{addr}"),
        transport::Backoff::default(),
    );
    let host = host.with_token("secret");
    let agreed = host.negotiate().await.unwrap();
    assert!(agreed.granted(protocol::types::RemoteCapability::Chat));
    assert!(!agreed.granted(protocol::types::RemoteCapability::Terminal));
    let old = host.negotiate().await.unwrap();
    assert!(old.granted.is_empty(), "an old host grants nothing");

    let (first, second, third) = server.await.unwrap();
    assert!(first.starts_with("POST /api/protocol/handshake"), "{first}");
    assert!(
        first
            .to_lowercase()
            .contains("authorization: bearer secret"),
        "{first}"
    );
    assert!(second.starts_with("POST /api/protocol/handshake"));
    assert!(third.starts_with("GET /api/protocol "), "{third}");
}
