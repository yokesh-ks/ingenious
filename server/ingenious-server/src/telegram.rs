//! A small client for the Telegram Bot API (#527): who a token belongs to,
//! long-polling for new messages, and sending replies. The API's base URL
//! is passed in, so tests run against a fake.

use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};

/// Telegram's own API.
pub const API: &str = "https://api.telegram.org";
/// The longest message Telegram takes.
pub const MAX_TEXT: usize = 4096;

/// A message sent to the bot, as the gateway uses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    pub update_id: i64,
    /// The chat it came from, which a reply goes back to.
    pub chat: String,
    /// The chat's name: a group's title, or the person's name.
    pub title: String,
    /// The person who sent it.
    pub sender: String,
    /// Their name as Telegram shows it.
    pub sender_name: String,
    pub text: String,
}

#[derive(Deserialize)]
struct Reply<T> {
    ok: bool,
    result: Option<T>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct Me {
    username: Option<String>,
    first_name: String,
}

#[derive(Deserialize)]
struct Update {
    update_id: i64,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    chat: Chat,
    from: Option<User>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct Chat {
    id: i64,
    title: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
}

#[derive(Deserialize)]
struct User {
    id: i64,
    first_name: String,
    last_name: Option<String>,
}

fn full_name(first: &str, last: Option<&str>) -> String {
    match last {
        Some(last) if !last.is_empty() => format!("{first} {last}"),
        _ => first.to_owned(),
    }
}

/// Calls `method` with `body`, answering its result or why it failed. The
/// token never appears in an error.
async fn call<T: for<'de> Deserialize<'de>>(
    base: &str,
    token: &str,
    method: &str,
    body: Value,
    wait: Duration,
) -> Result<T, String> {
    let url = format!("{}/bot{token}/{method}", base.trim_end_matches('/'));
    let response = reqwest::Client::new()
        .post(&url)
        .timeout(wait + Duration::from_secs(10))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("cannot reach Telegram: {}", e.without_url()))?;
    let status = response.status();
    let reply: Reply<T> = response
        .json()
        .await
        .map_err(|_| format!("Telegram answered {status} with something unreadable"))?;
    match (reply.ok, reply.result) {
        (true, Some(result)) => Ok(result),
        _ => Err(reply
            .description
            .unwrap_or_else(|| format!("Telegram answered {status}"))),
    }
}

/// The bot account `token` belongs to, as `@username`.
pub async fn account(base: &str, token: &str) -> Result<String, String> {
    let me: Me = call(base, token, "getMe", json!({}), Duration::ZERO).await?;
    Ok(me
        .username
        .map(|u| format!("@{u}"))
        .unwrap_or(me.first_name))
}

/// The text messages after update `after`, waiting up to `wait` for one.
/// Updates that hold no text are skipped but counted, so they are not
/// read again: the last id read comes back with the messages.
pub async fn messages(
    base: &str,
    token: &str,
    after: i64,
    wait: Duration,
) -> Result<(Vec<Incoming>, Option<i64>), String> {
    let updates: Vec<Update> = call(
        base,
        token,
        "getUpdates",
        json!({ "offset": after + 1, "timeout": wait.as_secs(), "allowed_updates": ["message"] }),
        wait,
    )
    .await?;
    let last = updates.iter().map(|u| u.update_id).max();
    let incoming = updates
        .into_iter()
        .filter_map(|update| {
            let message = update.message?;
            let text = message.text?;
            let chat = message.chat;
            let title = chat
                .title
                .or_else(|| {
                    chat.first_name
                        .as_deref()
                        .map(|f| full_name(f, chat.last_name.as_deref()))
                })
                .or(chat.username)
                .unwrap_or_else(|| chat.id.to_string());
            let (sender, sender_name) = match message.from {
                Some(user) => (
                    user.id.to_string(),
                    full_name(&user.first_name, user.last_name.as_deref()),
                ),
                None => (chat.id.to_string(), title.clone()),
            };
            Some(Incoming {
                update_id: update.update_id,
                chat: chat.id.to_string(),
                title,
                sender,
                sender_name,
                text,
            })
        })
        .collect();
    Ok((incoming, last))
}

/// `text` in pieces Telegram takes, split at a line break where it can.
pub fn pieces(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    while rest.chars().count() > MAX_TEXT {
        let cut = rest
            .char_indices()
            .nth(MAX_TEXT)
            .map_or(rest.len(), |(i, _)| i);
        let at = rest[..cut].rfind('\n').filter(|&i| i > 0).unwrap_or(cut);
        out.push(rest[..at].trim_end().to_owned());
        rest = rest[at..].trim_start();
    }
    if !rest.is_empty() {
        out.push(rest.to_owned());
    }
    out
}

/// Sends `text` to chat `chat`, in as many messages as it needs.
pub async fn send(base: &str, token: &str, chat: &str, text: &str) -> Result<(), String> {
    for piece in pieces(text) {
        let _: Value = call(
            base,
            token,
            "sendMessage",
            json!({ "chat_id": chat, "text": piece }),
            Duration::ZERO,
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_reply_is_split_at_line_breaks() {
        let line = "a".repeat(3000);
        let text = format!("{line}\n{line}\n{line}");
        let split = pieces(&text);
        assert_eq!(split.len(), 3);
        assert!(split.iter().all(|p| p.chars().count() <= MAX_TEXT));
        let long = "b".repeat(MAX_TEXT + 10);
        let split = pieces(&long);
        assert_eq!(split[0].chars().count(), MAX_TEXT);
        assert_eq!(split[1], "b".repeat(10));
        assert!(pieces("  ").is_empty());
    }
}
