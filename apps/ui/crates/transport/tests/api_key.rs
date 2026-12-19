//! The Local API playground sends a request with a key and reads the
//! answer whatever its status (Issue #480).
#![cfg(not(target_arch = "wasm32"))]

#[tokio::test]
async fn a_request_carries_the_key_and_an_error_answer_comes_back_as_is() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buf = vec![0u8; 8192];
        let read = stream.read(&mut buf).await.unwrap();
        let request = String::from_utf8_lossy(&buf[..read]).into_owned();
        let body = "{\"error\":{\"code\":\"insufficient_scope\"}}";
        let reply = format!(
            "HTTP/1.1 403 Forbidden\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(reply.as_bytes()).await.unwrap();
        request
    });

    let (host, _, _) = transport::Host::connect(
        transport::memory::MemoryConnector::default(),
        format!("http://{addr}"),
        transport::Backoff::default(),
    );
    // The device token is not sent; the key takes its place.
    let host = host.with_token("device-token");
    let (status, body) = host
        .try_with_key("POST", "/v1/chat/completions", "ing_key", Some("{}".into()))
        .await
        .unwrap();
    assert_eq!(status, 403);
    assert!(body.contains("insufficient_scope"));
    let request = server.await.unwrap().to_lowercase();
    assert!(request.starts_with("post /v1/chat/completions"));
    assert!(request.contains("authorization: bearer ing_key"));
    assert!(!request.contains("device-token"));
    assert!(request.contains("content-type: application/json"));
}
