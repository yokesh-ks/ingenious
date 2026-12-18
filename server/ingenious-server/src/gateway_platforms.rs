//! The platforms a messaging gateway connects (#527, #529): Telegram,
//! Discord, Slack and email. Each one checks its credentials, listens for
//! new messages and sends replies; the gateway does the rest the same way
//! for all of them.

use std::collections::BTreeMap;
use std::time::Duration;

use tokio::sync::mpsc;

use crate::{discord, email, slack, telegram};

/// The platforms a gateway can connect.
pub const PLATFORMS: &[&str] = &["telegram", "discord", "slack", "email"];

/// How long one Telegram read waits for a new message.
const WAIT: Duration = Duration::from_secs(25);

/// A message sent to the bot, as the gateway uses it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Incoming {
    /// Where the platform's reading got to with this message, such as a
    /// Telegram update or an email's UID; 0 where the platform keeps no
    /// such place.
    pub update_id: i64,
    /// The chat it came from, which a reply goes back to.
    pub chat: String,
    /// The chat's name: a group's title, or the person's name.
    pub title: String,
    /// The person who sent it.
    pub sender: String,
    /// Their name as the platform shows it.
    pub sender_name: String,
    pub text: String,
    /// An email's subject, which the reply keeps.
    pub subject: Option<String>,
    /// An email's Message-ID, which the reply answers.
    pub message_id: Option<String>,
}

/// What a platform's listener reports.
#[derive(Debug)]
pub enum Event {
    /// The platform is reachable again.
    Ready,
    /// Reading got to this place, with or without a message to answer.
    Read(i64),
    Message(Incoming),
}

/// One gateway's way into its platform.
#[derive(Debug, Clone, Default)]
pub struct Link {
    pub platform: String,
    /// Where the platform's API is; tests point it at a fake.
    pub api_base: String,
    /// The bot token, or an email account's password.
    pub token: String,
    /// Slack's app-level token, for its live events.
    pub app_token: Option<String>,
    pub settings: BTreeMap<String, String>,
}

/// The platform's name as people know it.
pub fn label(platform: &str) -> &'static str {
    match platform {
        "telegram" => "Telegram",
        "discord" => "Discord",
        "slack" => "Slack",
        "email" => "Email",
        _ => "the platform",
    }
}

/// The API a new gateway on `platform` talks to: the platform's own, or
/// the one `INGENIOUS_<PLATFORM>_API` names, which tests point at a fake.
pub fn api_base(platform: &str) -> String {
    let own = match platform {
        "telegram" => telegram::API,
        "discord" => discord::API,
        "slack" => slack::API,
        _ => "",
    };
    std::env::var(format!("INGENIOUS_{}_API", platform.to_ascii_uppercase()))
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| own.to_owned())
}

/// What a person is asked for when a token is missing.
pub fn token_hint(platform: &str) -> &'static str {
    match platform {
        "discord" => "give the bot token from the Discord Developer Portal",
        "slack" => "give the Slack app's bot token, which starts with xoxb-",
        "email" => "give the email account's password, or an app password",
        _ => "give the bot token Telegram's BotFather gave you",
    }
}

/// `settings` with only what `platform` uses, trimmed, or what is wrong
/// with them.
pub fn clean_settings(
    platform: &str,
    settings: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    if platform != "email" {
        return Ok(BTreeMap::new());
    }
    let mut out = BTreeMap::new();
    for (key, value) in settings {
        let value = value.trim();
        if email::SETTINGS.contains(&key.as_str()) && !value.is_empty() {
            out.insert(key, value.to_owned());
        }
    }
    email::check_settings(&out)?;
    Ok(out)
}

impl Link {
    /// The account the credentials belong to, which shows that they work.
    pub async fn account(&self) -> Result<String, String> {
        match self.platform.as_str() {
            "telegram" => telegram::account(&self.api_base, &self.token).await,
            "discord" => discord::account(&self.api_base, &self.token).await,
            "slack" => slack::account(self).await,
            "email" => email::account(self).await,
            other => Err(format!("{other} is not a platform the gateway knows")),
        }
    }

    /// Sends `text` to chat `chat`, as an answer to `answering` where
    /// there is one.
    pub async fn send(
        &self,
        chat: &str,
        text: &str,
        answering: Option<&Incoming>,
    ) -> Result<(), String> {
        match self.platform.as_str() {
            "telegram" => telegram::send(&self.api_base, &self.token, chat, text).await,
            "discord" => discord::send(&self.api_base, &self.token, chat, text).await,
            "slack" => slack::send(&self.api_base, &self.token, chat, text).await,
            "email" => email::send(self, chat, text, answering).await,
            other => Err(format!("{other} is not a platform the gateway knows")),
        }
    }

    /// Listens for new messages after `last`, reporting them to `events`,
    /// until the platform cannot be reached (an error) or asks to be
    /// connected again (`Ok`).
    pub async fn listen(&self, last: i64, events: mpsc::Sender<Event>) -> Result<(), String> {
        match self.platform.as_str() {
            "telegram" => self.listen_telegram(last, events).await,
            "discord" => discord::listen(self, events).await,
            "slack" => slack::listen(self, events).await,
            "email" => email::listen(self, last, events).await,
            other => Err(format!("{other} is not a platform the gateway knows")),
        }
    }

    async fn listen_telegram(
        &self,
        mut last: i64,
        events: mpsc::Sender<Event>,
    ) -> Result<(), String> {
        loop {
            let (incoming, read) =
                telegram::messages(&self.api_base, &self.token, last, WAIT).await?;
            if events.send(Event::Ready).await.is_err() {
                return Ok(());
            }
            for message in incoming {
                if events.send(Event::Message(message)).await.is_err() {
                    return Ok(());
                }
            }
            if let Some(read) = read {
                last = read;
                if events.send(Event::Read(read)).await.is_err() {
                    return Ok(());
                }
            }
        }
    }
}

/// `text` in pieces of at most `max` characters, split at a line break
/// where it can.
pub fn pieces(text: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    while rest.chars().count() > max {
        let cut = rest.char_indices().nth(max).map_or(rest.len(), |(i, _)| i);
        let at = rest[..cut].rfind('\n').filter(|&i| i > 0).unwrap_or(cut);
        out.push(rest[..at].trim_end().to_owned());
        rest = rest[at..].trim_start();
    }
    if !rest.is_empty() {
        out.push(rest.to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_split_at_line_breaks() {
        let text = format!("{}\n{}", "a".repeat(8), "b".repeat(8));
        assert_eq!(pieces(&text, 10), vec!["a".repeat(8), "b".repeat(8)]);
        assert_eq!(pieces("abcdef", 4), vec!["abcd", "ef"]);
        assert!(pieces("  ", 4).is_empty());
    }

    #[test]
    fn only_email_keeps_settings() {
        let mut given = BTreeMap::new();
        given.insert("address".to_owned(), " ada@example.com ".to_owned());
        assert!(clean_settings("slack", given.clone()).unwrap().is_empty());
        assert!(clean_settings("email", given.clone()).is_err());
        given.insert("imap_host".into(), "imap.example.com".into());
        given.insert("smtp_host".into(), "smtp.example.com".into());
        given.insert("colour".into(), "blue".into());
        let kept = clean_settings("email", given).unwrap();
        assert_eq!(kept.get("address").unwrap(), "ada@example.com");
        assert!(!kept.contains_key("colour"));
    }
}
