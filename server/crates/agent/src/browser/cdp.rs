//! A minimal Chrome DevTools Protocol client over `tokio-tungstenite`:
//! numbered requests, matched responses; events are ignored (ADR 0017).

use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

pub struct Cdp {
    next_id: AtomicU64,
    out: mpsc::UnboundedSender<Message>,
    pending: Pending,
}

impl Cdp {
    pub async fn connect(url: &str) -> Result<Self, String> {
        let (socket, _) = tokio_tungstenite::connect_async(url)
            .await
            .map_err(|err| format!("cannot connect to the browser: {err}"))?;
        let (mut sink, mut stream) = socket.split();
        let (out, mut rx) = mpsc::unbounded_channel::<Message>();
        let pending: Pending = Arc::default();
        tokio::spawn(async move {
            while let Some(message) = rx.recv().await {
                if sink.send(message).await.is_err() {
                    break;
                }
            }
        });
        let waiting = pending.clone();
        tokio::spawn(async move {
            while let Some(Ok(message)) = stream.next().await {
                let Message::Text(text) = message else {
                    continue;
                };
                let Ok(value) = serde_json::from_str::<Value>(text.as_str()) else {
                    continue;
                };
                let Some(id) = value["id"].as_u64() else {
                    continue;
                };
                if let Some(tx) = waiting.lock().unwrap().remove(&id) {
                    let _ = tx.send(match value.get("error") {
                        Some(error) => Err(error["message"]
                            .as_str()
                            .unwrap_or("browser error")
                            .to_string()),
                        None => Ok(value["result"].clone()),
                    });
                }
            }
            // The socket closed: fail every request still waiting.
            for (_, tx) in waiting.lock().unwrap().drain() {
                let _ = tx.send(Err("the browser closed the connection".into()));
            }
        });
        Ok(Self {
            next_id: AtomicU64::new(1),
            out,
            pending,
        })
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        let body = json!({ "id": id, "method": method, "params": params }).to_string();
        if self.out.send(Message::text(body)).is_err() {
            self.pending.lock().unwrap().remove(&id);
            return Err("the browser closed the connection".into());
        }
        match tokio::time::timeout(Duration::from_secs(30), rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err("the browser closed the connection".into()),
            Err(_) => {
                self.pending.lock().unwrap().remove(&id);
                Err(format!("{method} timed out"))
            }
        }
    }
}
