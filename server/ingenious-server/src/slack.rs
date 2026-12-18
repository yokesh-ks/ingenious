//! A small Slack client for the messaging gateway (#529): who a bot
//! token belongs to, Socket Mode for new messages, and sending replies.
//! Socket Mode needs the app's app-level token (`xapp-`), with the
//! `connections:write` scope; replies use the bot token (`xoxb-`). The
//! API's base URL is passed in, so tests run against a fake.
//!
//! The bot answers direct messages, and in channels only messages that
//! mention it. Slack keeps `/` for its own commands, so the gateway's
//! commands can also start with `!` (`!new`, `!stop`).

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as WsMessage;

use crate::gateway_platforms::{pieces, Event, Incoming, Link};

/// Slack's own API.
pub const API: &str = "https://slack.com/api";
/// How long one message is kept before it is split.
pub const MAX_TEXT: usize = 3500;

/// Calls Slack's `method` with `token`, answering its reply or why it
/// failed. No token appears in an error.
async fn call(base: &str, token: &str, method: &str, body: Value) -> Result<Value, String> {
    let url = format!("{}/{method}", base.trim_end_matches('/'));
    let response = reqwest::Client::new()
        .post(&url)
        .timeout(Duration::from_secs(20))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("cannot reach Slack: {}", e.without_url()))?;
    let status = response.status();
    let reply: Value = response
        .json()
        .await
        .map_err(|_| format!("Slack answered {status} with something unreadable"))?;
    if reply["ok"].as_bool() == Some(true) {
        Ok(reply)
    } else {
        let why = reply["error"].as_str().unwrap_or("no reason given");
        Err(format!("Slack refused {method}: {why}"))
    }
}

/// The bot user the token belongs to, as `(id, name)`.
async fn me(base: &str, token: &str) -> Result<(String, String), String> {
    let reply = call(base, token, "auth.test", json!({})).await?;
    let id = reply["user_id"].as_str().unwrap_or_default().to_owned();
    let name = reply["user"].as_str().unwrap_or(&id).to_owned();
    Ok((id, name))
}

fn app_token(link: &Link) -> Result<&str, String> {
    link.app_token
        .as_deref()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| "its Slack app token is missing".to_owned())
}

/// The bot account the tokens belong to, checking that the app token
/// opens Socket Mode too.
pub async fn account(link: &Link) -> Result<String, String> {
    let (_, name) = me(&link.api_base, &link.token).await?;
    call(
        &link.api_base,
        app_token(link)?,
        "apps.connections.open",
        json!({}),
    )
    .await?;
    Ok(format!("@{name}"))
}

/// Sends `text` to conversation `chat`, in as many messages as it needs.
pub async fn send(base: &str, token: &str, chat: &str, text: &str) -> Result<(), String> {
    for piece in pieces(text, MAX_TEXT) {
        call(
            base,
            token,
            "chat.postMessage",
            json!({ "channel": chat, "text": piece }),
        )
        .await?;
    }
    Ok(())
}

/// The message a Slack `message` event carries, if the bot answers it:
/// a person's message, in a direct message or mentioning the bot, with
/// the mention left out and a leading `!` read as `/`.
pub fn incoming(event: &Value, me: &str) -> Option<Incoming> {
    if event["type"].as_str() != Some("message")
        || event.get("subtype").is_some_and(|s| !s.is_null())
        || event.get("bot_id").is_some_and(|b| !b.is_null())
    {
        return None;
    }
    let sender = event["user"].as_str()?;
    if sender == me {
        return None;
    }
    let mut text = event["text"].as_str()?.to_owned();
    let direct = event["channel_type"].as_str() == Some("im");
    if !direct {
        let mention = format!("<@{me}>");
        if me.is_empty() || !text.contains(&mention) {
            return None;
        }
        text = text.replace(&mention, "");
    }
    let mut text = text.trim().to_owned();
    if let Some(rest) = text.strip_prefix('!') {
        text = format!("/{rest}");
    }
    if text.is_empty() {
        return None;
    }
    let chat = event["channel"].as_str()?.to_owned();
    Some(Incoming {
        title: if direct {
            sender.to_owned()
        } else {
            format!("channel {chat}")
        },
        chat,
        sender: sender.to_owned(),
        sender_name: sender.to_owned(),
        text,
        ..Default::default()
    })
}

/// A person's name as Slack shows it, or `None` when the app may not
/// read it.
async fn name_of(link: &Link, user: &str) -> Option<String> {
    let reply = call(
        &link.api_base,
        &link.token,
        "users.info",
        json!({ "user": user }),
    )
    .await
    .ok()?;
    let user = &reply["user"];
    for value in [
        &user["profile"]["display_name"],
        &user["profile"]["real_name"],
        &user["name"],
    ] {
        if let Some(name) = value.as_str().filter(|s| !s.is_empty()) {
            return Some(name.to_owned());
        }
    }
    None
}

/// Listens over Socket Mode, reporting the messages the bot answers,
/// until the connection fails or Slack asks for a new one.
pub async fn listen(link: &Link, events: mpsc::Sender<Event>) -> Result<(), String> {
    let (me, _) = me(&link.api_base, &link.token).await?;
    let opened = call(
        &link.api_base,
        app_token(link)?,
        "apps.connections.open",
        json!({}),
    )
    .await?;
    let url = opened["url"]
        .as_str()
        .ok_or("Slack did not say where to connect")?;
    let socket = crate::gateway_net::websocket(url).await?;
    let (mut sink, mut stream) = socket.split();
    loop {
        let text = match stream.next().await {
            Some(Ok(WsMessage::Text(text))) => text,
            Some(Ok(WsMessage::Ping(data))) => {
                let _ = sink.send(WsMessage::Pong(data)).await;
                continue;
            }
            Some(Ok(WsMessage::Close(_))) | None => return Ok(()),
            Some(Ok(_)) => continue,
            Some(Err(err)) => return Err(format!("Slack's connection failed: {err}")),
        };
        let Ok(envelope) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if let Some(id) = envelope["envelope_id"].as_str() {
            let ack = json!({ "envelope_id": id }).to_string();
            sink.send(WsMessage::text(ack))
                .await
                .map_err(|e| e.to_string())?;
        }
        match envelope["type"].as_str() {
            Some("hello") => {
                if events.send(Event::Ready).await.is_err() {
                    return Ok(());
                }
            }
            Some("disconnect") => return Ok(()),
            Some("events_api") => {
                if let Some(mut message) = incoming(&envelope["payload"]["event"], &me) {
                    if let Some(name) = name_of(link, &message.sender).await {
                        if message.title == message.sender {
                            message.title = name.clone();
                        }
                        message.sender_name = name;
                    }
                    if events.send(Event::Message(message)).await.is_err() {
                        return Ok(());
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_channel_message_counts_only_when_it_mentions_the_bot() {
        let dm = json!({ "type": "message", "channel_type": "im", "channel": "D1", "user": "U1", "text": "!new" });
        let got = incoming(&dm, "B1").unwrap();
        assert_eq!((got.chat.as_str(), got.text.as_str()), ("D1", "/new"));
        let quiet = json!({ "type": "message", "channel_type": "channel", "channel": "C1", "user": "U1", "text": "hi all" });
        assert!(incoming(&quiet, "B1").is_none());
        let asked = json!({ "type": "message", "channel_type": "channel", "channel": "C1", "user": "U1", "text": "<@B1> hello" });
        assert_eq!(incoming(&asked, "B1").unwrap().text, "hello");
        let edited = json!({ "type": "message", "subtype": "message_changed", "channel_type": "im", "channel": "D1", "user": "U1", "text": "x" });
        assert!(incoming(&edited, "B1").is_none());
        let bot = json!({ "type": "message", "bot_id": "Bx", "channel_type": "im", "channel": "D1", "user": "U2", "text": "x" });
        assert!(incoming(&bot, "B1").is_none());
    }

    #[tokio::test]
    async fn socket_mode_brings_messages_and_replies_go_back() {
        use std::sync::{Arc, Mutex};

        use axum::extract::ws::{Message as Frame, WebSocketUpgrade};
        use axum::extract::State;
        use axum::http::HeaderMap;
        use axum::routing::{get, post};
        use axum::{Json, Router};

        #[derive(Default)]
        struct Fake {
            port: Mutex<u16>,
            posted: Mutex<Vec<Value>>,
            acked: Mutex<Vec<String>>,
        }
        fn bearer(headers: &HeaderMap) -> String {
            headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .trim_start_matches("Bearer ")
                .to_owned()
        }
        let fake = Arc::new(Fake::default());
        let app = Router::new()
            .route(
                "/auth.test",
                post(|headers: HeaderMap| async move {
                    if bearer(&headers) == "xoxb-1" {
                        Json(json!({ "ok": true, "user_id": "B1", "user": "ada" }))
                    } else {
                        Json(json!({ "ok": false, "error": "invalid_auth" }))
                    }
                }),
            )
            .route(
                "/apps.connections.open",
                post(|State(f): State<Arc<Fake>>, headers: HeaderMap| async move {
                    if bearer(&headers) != "xapp-1" {
                        return Json(json!({ "ok": false, "error": "invalid_auth" }));
                    }
                    let port = *f.port.lock().unwrap();
                    Json(json!({ "ok": true, "url": format!("ws://127.0.0.1:{port}/live") }))
                }),
            )
            .route(
                "/users.info",
                post(|| async { Json(json!({ "ok": true, "user": { "name": "grace", "profile": { "display_name": "Grace" } } })) }),
            )
            .route(
                "/chat.postMessage",
                post(|State(f): State<Arc<Fake>>, Json(body): Json<Value>| async move {
                    f.posted.lock().unwrap().push(body);
                    Json(json!({ "ok": true }))
                }),
            )
            .route(
                "/live",
                get(|State(f): State<Arc<Fake>>, ws: WebSocketUpgrade| async move {
                    ws.on_upgrade(move |mut socket| async move {
                        socket.send(Frame::text(json!({ "type": "hello" }).to_string())).await.unwrap();
                        let event = json!({ "envelope_id": "e1", "type": "events_api", "payload": { "event": {
                            "type": "message", "channel_type": "im", "channel": "D1", "user": "U1", "text": "!new",
                        } } });
                        socket.send(Frame::text(event.to_string())).await.unwrap();
                        while let Some(Ok(frame)) = socket.recv().await {
                            if let Frame::Text(text) = frame {
                                let ack: Value = serde_json::from_str(&text).unwrap();
                                f.acked.lock().unwrap().push(ack["envelope_id"].as_str().unwrap().to_owned());
                            }
                        }
                    })
                }),
            )
            .with_state(fake.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        *fake.port.lock().unwrap() = port;
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let link = Link {
            platform: "slack".into(),
            api_base: format!("http://127.0.0.1:{port}"),
            token: "xoxb-1".into(),
            app_token: Some("xapp-1".into()),
            ..Default::default()
        };
        assert_eq!(account(&link).await.unwrap(), "@ada");
        let wrong = Link {
            app_token: Some("xapp-2".into()),
            ..link.clone()
        };
        assert!(account(&wrong).await.unwrap_err().contains("invalid_auth"));

        let (tx, mut rx) = mpsc::channel(8);
        let listening = link.clone();
        let task = tokio::spawn(async move { listen(&listening, tx).await });
        assert!(matches!(rx.recv().await, Some(Event::Ready)));
        let Some(Event::Message(message)) = rx.recv().await else {
            panic!("no message: {:?}", task.await);
        };
        task.abort();
        assert_eq!(message.text, "/new", "a leading ! reads as a command");
        assert_eq!(message.sender_name, "Grace");
        assert_eq!(fake.acked.lock().unwrap().clone(), vec!["e1".to_owned()]);

        send(&link.api_base, &link.token, "D1", "hi").await.unwrap();
        assert_eq!(fake.posted.lock().unwrap()[0]["channel"], "D1");
    }
}
