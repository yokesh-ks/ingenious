//! The echo host the browser socket's contract run talks to: it echoes
//! every text message and closes the socket on `drop`. Run with a port:
//! `cargo run -p transport --example echo_host -- 39117`.

#[cfg(not(target_arch = "wasm32"))]
#[tokio::main(flavor = "current_thread")]
async fn main() {
    use futures::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(39117);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("bind the echo port");
    println!("ws://127.0.0.1:{port}/ws");
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(async move {
            let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
                return;
            };
            while let Some(Ok(message)) = socket.next().await {
                match message {
                    Message::Text(text) if text.as_str() == transport::memory::DROP => {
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
}

#[cfg(target_arch = "wasm32")]
fn main() {}
