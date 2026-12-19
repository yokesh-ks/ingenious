#![cfg(not(target_arch = "wasm32"))]
//! The connection contract, run against the in-memory host and against the
//! desktop socket talking to a real WebSocket echo host.

use std::time::Duration;

use futures::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use transport::{
    Backoff, Event, connection, contract,
    memory::{DROP, MemoryConnector},
    native::NativeConnector,
};

const LIMIT: Duration = Duration::from_secs(20);

#[tokio::test]
async fn in_memory_host_meets_the_contract() {
    tokio::time::timeout(
        LIMIT,
        contract::run_all(MemoryConnector::default, "mem://host/ws"),
    )
    .await
    .expect("the contract timed out");
}

#[tokio::test]
async fn refused_connections_back_off_then_connect() {
    let connector = MemoryConnector::default();
    connector.log.refuse.set(3);
    let backoff = Backoff {
        first: Duration::from_millis(100),
        max: Duration::from_millis(250),
    };
    let log = connector.log.clone();
    let (client, mut events, driver) = connection::connect(connector, "mem://host/ws", backoff);
    let body = async move {
        assert_eq!(events.next().await, Some(Event::Disconnected));
        assert_eq!(
            events.next().await,
            Some(Event::Connected { resumed: false })
        );
        client.close();
    };
    futures::join!(driver, body);
    assert_eq!(
        *log.sleeps.borrow(),
        [
            Duration::from_millis(100),
            Duration::from_millis(200),
            Duration::from_millis(250)
        ]
    );
    assert_eq!(log.connections.get(), 1);
}

async fn echo_host() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
                    return;
                };
                while let Some(Ok(message)) = socket.next().await {
                    match message {
                        Message::Text(text) if text.as_str() == DROP => {
                            let _ = socket.close(None).await;
                            return;
                        }
                        Message::Text(text) => {
                            if socket.send(Message::Text(text)).await.is_err() {
                                return;
                            }
                        }
                        Message::Close(_) => return,
                        _ => {}
                    }
                }
            });
        }
    });
    format!("ws://{addr}/ws")
}

#[tokio::test]
async fn desktop_socket_meets_the_contract() {
    let url = echo_host().await;
    tokio::time::timeout(LIMIT, contract::run_all(|| NativeConnector, &url))
        .await
        .expect("the contract timed out");
}
