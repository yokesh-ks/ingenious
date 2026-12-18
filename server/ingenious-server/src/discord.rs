//! A small Discord client for the messaging gateway (#529): who a bot
//! token belongs to, Discord's live gateway for new messages, and sending
//! replies through its REST API. The API's base URL is passed in, and the
//! live gateway's address comes from it, so tests run against a fake.
//!
//! The bot answers direct messages, and in a server only messages that
//! mention it. Reading messages in servers needs the Message Content
//! intent switched on for the bot in the Developer Portal.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as WsMessage;

use crate::gateway_platforms::{pieces, Event, Incoming, Link};

/// Discord's own API.
pub const API: &str = "https://discord.com/api/v10";
/// The longest message Discord takes.
pub const MAX_TEXT: usize = 2000;
/// Messages in servers, direct messages, and what they say.
const INTENTS: u64 = (1 << 9) | (1 << 12) | (1 << 15);

async fn call(
    base: &str,
    token: &str,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> Result<Value, String> {
    let url = format!("{}{path}", base.trim_end_matches('/'));
    let mut request = reqwest::Client::new()
        .request(method, &url)
        .timeout(Duration::from_secs(20))
        .header("Authorization", format!("Bot {token}"));
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request
        .send()
        .await
        .map_err(|e| format!("cannot reach Discord: {}", e.without_url()))?;
    let status = response.status();
    let value: Value = response.json().await.unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(value);
    }
    let why = value["message"].as_str().unwrap_or("no reason given");
    Err(format!("Discord answered {status}: {why}"))
}

/// The bot account `token` belongs to, by its name.
pub async fn account(base: &str, token: &str) -> Result<String, String> {
    let me = call(base, token, reqwest::Method::GET, "/users/@me", None).await?;
    me["username"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "Discord did not say whose token this is".into())
}

/// Sends `text` to channel `chat`, in as many messages as it needs.
pub async fn send(base: &str, token: &str, chat: &str, text: &str) -> Result<(), String> {
    for piece in pieces(text, MAX_TEXT) {
        call(
            base,
            token,
            reqwest::Method::POST,
            &format!("/channels/{chat}/messages"),
            Some(json!({ "content": piece })),
        )
        .await?;
    }
    Ok(())
}

/// The message a `MESSAGE_CREATE` event carries, if the bot answers it:
/// not the bot's own or another bot's, and in a server only when it
/// mentions the bot, with the mention left out.
pub fn incoming(message: &Value, me: &str) -> Option<Incoming> {
    let author = &message["author"];
    let sender = author["id"].as_str()?;
    if sender == me || author["bot"].as_bool() == Some(true) {
        return None;
    }
    let mut text = message["content"].as_str()?.to_owned();
    let in_server = message["guild_id"].is_string();
    if in_server {
        let mentioned = message["mentions"]
            .as_array()
            .is_some_and(|all| all.iter().any(|m| m["id"].as_str() == Some(me)));
        if !mentioned {
            return None;
        }
        text = text
            .replace(&format!("<@{me}>"), "")
            .replace(&format!("<@!{me}>"), "");
    }
    let text = text.trim().to_owned();
    if text.is_empty() {
        return None;
    }
    let chat = message["channel_id"].as_str()?.to_owned();
    let sender_name = author["global_name"]
        .as_str()
        .or(author["username"].as_str())
        .unwrap_or(sender)
        .to_owned();
    let title = if in_server {
        format!("server channel {chat}")
    } else {
        sender_name.clone()
    };
    Some(Incoming {
        chat,
        title,
        sender: sender.to_owned(),
        sender_name,
        text,
        ..Default::default()
    })
}

/// Listens on Discord's live gateway, reporting the messages the bot
/// answers, until the connection fails or Discord asks for a new one.
pub async fn listen(link: &Link, events: mpsc::Sender<Event>) -> Result<(), String> {
    let found = call(
        &link.api_base,
        &link.token,
        reqwest::Method::GET,
        "/gateway/bot",
        None,
    )
    .await?;
    let url = found["url"]
        .as_str()
        .ok_or("Discord did not say where its gateway is")?;
    let socket = crate::gateway_net::websocket(&format!(
        "{}/?v=10&encoding=json",
        url.trim_end_matches('/')
    ))
    .await?;
    let (mut sink, mut stream) = socket.split();
    let mut beat = tokio::time::interval(Duration::from_secs(3600));
    beat.reset();
    let mut seq = Value::Null;
    let mut me = String::new();
    loop {
        let frame = tokio::select! {
            _ = beat.tick() => {
                let ping = json!({ "op": 1, "d": seq }).to_string();
                sink.send(WsMessage::text(ping)).await.map_err(|e| e.to_string())?;
                continue;
            }
            frame = stream.next() => frame,
        };
        let text = match frame {
            Some(Ok(WsMessage::Text(text))) => text,
            Some(Ok(WsMessage::Close(close))) => {
                let why = close.map(|c| c.reason.to_string()).unwrap_or_default();
                return Err(if why.is_empty() {
                    "Discord closed the connection".into()
                } else {
                    format!("Discord closed the connection: {why}")
                });
            }
            Some(Ok(_)) => continue,
            Some(Err(err)) => return Err(format!("Discord's gateway failed: {err}")),
            None => return Err("Discord closed the connection".into()),
        };
        let Ok(payload) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if !payload["s"].is_null() {
            seq = payload["s"].clone();
        }
        match payload["op"].as_u64() {
            Some(10) => {
                let every = payload["d"]["heartbeat_interval"]
                    .as_u64()
                    .unwrap_or(41_250);
                let every = Duration::from_millis(every.max(1000));
                beat = tokio::time::interval_at(tokio::time::Instant::now() + every, every);
                let identify = json!({
                    "op": 2,
                    "d": {
                        "token": link.token,
                        "intents": INTENTS,
                        "properties": { "os": std::env::consts::OS, "browser": "ingenious", "device": "ingenious" },
                    },
                });
                sink.send(WsMessage::text(identify.to_string()))
                    .await
                    .map_err(|e| e.to_string())?;
            }
            Some(1) => {
                let ping = json!({ "op": 1, "d": seq }).to_string();
                sink.send(WsMessage::text(ping))
                    .await
                    .map_err(|e| e.to_string())?;
            }
            Some(7) => return Ok(()),
            Some(9) => return Err("Discord ended the session; connecting again".into()),
            Some(0) => match payload["t"].as_str() {
                Some("READY") => {
                    me = payload["d"]["user"]["id"].as_str().unwrap_or("").to_owned();
                    if events.send(Event::Ready).await.is_err() {
                        return Ok(());
                    }
                }
                Some("MESSAGE_CREATE") => {
                    if let Some(message) = incoming(&payload["d"], &me) {
                        if events.send(Event::Message(message)).await.is_err() {
                            return Ok(());
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_message_counts_only_when_it_mentions_the_bot() {
        let dm = json!({
            "channel_id": "c1",
            "content": "hello",
            "author": { "id": "u1", "username": "grace", "global_name": "Grace" },
        });
        let got = incoming(&dm, "me").unwrap();
        assert_eq!((got.chat.as_str(), got.title.as_str()), ("c1", "Grace"));
        let quiet = json!({
            "channel_id": "c2", "guild_id": "g", "content": "hi all",
            "author": { "id": "u1", "username": "grace" }, "mentions": [],
        });
        assert!(incoming(&quiet, "me").is_none());
        let asked = json!({
            "channel_id": "c2", "guild_id": "g", "content": "<@me> what's up",
            "author": { "id": "u1", "username": "grace" }, "mentions": [{ "id": "me" }],
        });
        assert_eq!(incoming(&asked, "me").unwrap().text, "what's up");
        let bot = json!({
            "channel_id": "c1", "content": "beep",
            "author": { "id": "u9", "username": "other", "bot": true },
        });
        assert!(incoming(&bot, "me").is_none());
    }

    #[tokio::test]
    async fn the_live_gateway_brings_messages_and_replies_go_back() {
        use std::sync::{Arc, Mutex};

        use axum::extract::ws::{Message as Frame, WebSocketUpgrade};
        use axum::extract::{Path, State};
        use axum::routing::{get, post};
        use axum::{Json, Router};

        #[derive(Default)]
        struct Fake {
            port: Mutex<u16>,
            sent: Mutex<Vec<(String, String)>>,
            identified: Mutex<Option<Value>>,
        }
        let fake = Arc::new(Fake::default());
        let app = Router::new()
            .route("/users/@me", get(|| async { Json(json!({ "id": "me", "username": "ada" })) }))
            .route(
                "/gateway/bot",
                get(|State(f): State<Arc<Fake>>| async move {
                    Json(json!({ "url": format!("ws://127.0.0.1:{}", f.port.lock().unwrap()) }))
                }),
            )
            .route(
                "/channels/{id}/messages",
                post(|State(f): State<Arc<Fake>>, Path(id): Path<String>, Json(body): Json<Value>| async move {
                    let content = body["content"].as_str().unwrap_or_default().to_owned();
                    f.sent.lock().unwrap().push((id, content));
                    Json(json!({ "id": "m" }))
                }),
            )
            .route(
                "/",
                get(|State(f): State<Arc<Fake>>, ws: WebSocketUpgrade| async move {
                    ws.on_upgrade(move |mut socket| async move {
                        let hello = json!({ "op": 10, "d": { "heartbeat_interval": 45000 } });
                        socket.send(Frame::text(hello.to_string())).await.unwrap();
                        if let Some(Ok(Frame::Text(text))) = socket.recv().await {
                            *f.identified.lock().unwrap() = serde_json::from_str(&text).ok();
                        }
                        let ready = json!({ "op": 0, "s": 1, "t": "READY", "d": { "user": { "id": "me" } } });
                        socket.send(Frame::text(ready.to_string())).await.unwrap();
                        let message = json!({ "op": 0, "s": 2, "t": "MESSAGE_CREATE", "d": {
                            "channel_id": "dm1", "content": "hello",
                            "author": { "id": "u1", "username": "grace" },
                        } });
                        socket.send(Frame::text(message.to_string())).await.unwrap();
                        while socket.recv().await.is_some() {}
                    })
                }),
            )
            .with_state(fake.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        *fake.port.lock().unwrap() = port;
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let base = format!("http://127.0.0.1:{port}");

        assert_eq!(account(&base, "tok").await.unwrap(), "ada");
        let link = Link {
            platform: "discord".into(),
            api_base: base.clone(),
            token: "tok".into(),
            ..Default::default()
        };
        let (tx, mut rx) = mpsc::channel(8);
        let task = tokio::spawn(async move { listen(&link, tx).await });
        assert!(matches!(rx.recv().await, Some(Event::Ready)));
        let Some(Event::Message(message)) = rx.recv().await else {
            panic!("no message: {:?}", task.await);
        };
        task.abort();
        assert_eq!(
            (message.chat.as_str(), message.text.as_str()),
            ("dm1", "hello")
        );
        let identified = fake.identified.lock().unwrap().clone().unwrap();
        assert_eq!(identified["d"]["token"], "tok");
        assert_eq!(identified["d"]["intents"], INTENTS);

        send(&base, "tok", "dm1", &"x".repeat(MAX_TEXT + 5))
            .await
            .unwrap();
        let sent = fake.sent.lock().unwrap().clone();
        assert_eq!(sent.len(), 2, "a long reply is split");
        assert_eq!(sent[0].0, "dm1");
    }
}
