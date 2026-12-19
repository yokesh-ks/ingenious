//! A frame socket keeps the binary frames a terminal's output comes in.
#![cfg(not(target_arch = "wasm32"))]

use futures::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use transport::frames::Frame;

#[tokio::test]
async fn binary_and_text_frames_both_arrive_and_text_goes_out() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
        ws.send(Message::binary(vec![0x1b, b'[', b'm', 0xff]))
            .await
            .unwrap();
        ws.send(Message::text("{\"type\":\"exit\"}")).await.unwrap();
        let got = ws.next().await.unwrap().unwrap();
        ws.close(None).await.unwrap();
        got
    });

    let (mut tx, mut rx) = transport::frames::open(&format!("ws://{addr}/t"))
        .await
        .unwrap();
    assert_eq!(
        rx.next().await.unwrap().unwrap(),
        Frame::Binary(vec![0x1b, b'[', b'm', 0xff])
    );
    assert_eq!(
        rx.next().await.unwrap().unwrap(),
        Frame::Text("{\"type\":\"exit\"}".into())
    );
    tx.send("{\"type\":\"input\",\"data\":\"ls\\r\"}".into())
        .await
        .unwrap();
    let got = server.await.unwrap();
    assert_eq!(
        got.into_text().unwrap(),
        "{\"type\":\"input\",\"data\":\"ls\\r\"}"
    );
    assert!(rx.next().await.is_none());
}
