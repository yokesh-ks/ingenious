//! Signal for the messaging gateway (#530). Signal has no bot API, so the
//! gateway talks to a signal-cli REST service (bbernhard's
//! signal-cli-rest-api) that runs beside the server, with a number
//! registered or linked to it. Messages are read by polling the service,
//! or from its live stream when it runs in json-rpc mode, and replies go
//! out through it. Only direct messages are answered.

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use crate::gateway_net::is_local;
use crate::gateway_platforms::{pieces, Event, Incoming, Link};

/// Where the signal-cli REST service usually listens.
pub const API: &str = "http://localhost:8080";
/// Signal sends longer text as a file, so replies are split before that.
pub const MAX_TEXT: usize = 2000;
/// The settings a Signal gateway keeps.
pub const SETTINGS: &[&str] = &["number", "service"];

/// How long one read of the service waits for messages.
#[cfg(not(test))]
const WAIT: u64 = 10;
#[cfg(test)]
const WAIT: u64 = 1;
/// The pause between reads.
#[cfg(not(test))]
const PAUSE: Duration = Duration::from_secs(1);
#[cfg(test)]
const PAUSE: Duration = Duration::from_millis(100);

/// What is wrong with a Signal gateway's settings, if anything.
pub fn check_settings(settings: &BTreeMap<String, String>) -> Result<(), String> {
    let number = settings.get("number").map_or("", String::as_str);
    let digits = number.strip_prefix('+').unwrap_or("");
    if digits.len() < 6 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err("give the Signal number in international form, such as +447700900123".into());
    }
    if let Some(service) = settings.get("service") {
        base_of(service)?;
    }
    Ok(())
}

/// `service` as the base of the REST service, refused unless it is
/// HTTPS or on this computer.
fn base_of(service: &str) -> Result<String, String> {
    let url = reqwest::Url::parse(service.trim())
        .map_err(|_| "the Signal service address is not a web address".to_owned())?;
    let host = url.host_str().unwrap_or_default();
    match url.scheme() {
        "https" => {}
        "http" if is_local(host) => {}
        _ => {
            return Err("the Signal service must use https, unless it runs on this computer".into())
        }
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

fn base(link: &Link) -> Result<String, String> {
    match link.settings.get("service") {
        Some(service) => base_of(service),
        None => base_of(&link.api_base),
    }
}

fn number(link: &Link) -> Result<&str, String> {
    link.settings
        .get("number")
        .map(String::as_str)
        .ok_or_else(|| "its Signal number is missing".to_owned())
}

fn request(link: &Link, method: reqwest::Method, url: &str) -> reqwest::RequestBuilder {
    let request = reqwest::Client::new()
        .request(method, url)
        .timeout(Duration::from_secs(WAIT + 20));
    if link.token.is_empty() {
        request
    } else {
        request.bearer_auth(&link.token)
    }
}

async fn answer(response: reqwest::Response) -> Result<Value, String> {
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(value);
    }
    let why = value["error"].as_str().unwrap_or("no reason given");
    Err(format!("the Signal service answered {status}: {why}"))
}

fn unreachable(e: reqwest::Error) -> String {
    format!("cannot reach the Signal service: {}", e.without_url())
}

/// The number, once the service shows it is registered there.
pub async fn account(link: &Link) -> Result<String, String> {
    let base = base(link)?;
    let number = number(link)?;
    let accounts = answer(
        request(link, reqwest::Method::GET, &format!("{base}/v1/accounts"))
            .send()
            .await
            .map_err(unreachable)?,
    )
    .await?;
    let known = accounts
        .as_array()
        .into_iter()
        .flatten()
        .any(|a| a.as_str() == Some(number));
    if !known {
        return Err(format!(
            "{number} is not registered or linked in the Signal service"
        ));
    }
    Ok(number.to_owned())
}

/// Sends `text` to Signal user `to`, in as many messages as it needs.
pub async fn send(link: &Link, to: &str, text: &str) -> Result<(), String> {
    let base = base(link)?;
    let number = number(link)?;
    for piece in pieces(text, MAX_TEXT) {
        let body = json!({ "message": piece, "number": number, "recipients": [to] });
        answer(
            request(link, reqwest::Method::POST, &format!("{base}/v2/send"))
                .json(&body)
                .send()
                .await
                .map_err(unreachable)?,
        )
        .await?;
    }
    Ok(())
}

/// The direct text message a received envelope carries, if any.
pub fn incoming(received: &Value) -> Option<Incoming> {
    let envelope = &received["envelope"];
    let data = &envelope["dataMessage"];
    if !data["groupInfo"].is_null() || !data["groupV2"].is_null() {
        return None;
    }
    let text = data["message"].as_str()?.trim();
    if text.is_empty() {
        return None;
    }
    let from = envelope["sourceNumber"]
        .as_str()
        .or_else(|| envelope["source"].as_str())
        .or_else(|| envelope["sourceUuid"].as_str())?;
    let name = envelope["sourceName"]
        .as_str()
        .filter(|n| !n.is_empty())
        .unwrap_or(from);
    Some(Incoming {
        chat: from.to_owned(),
        title: name.to_owned(),
        sender: from.to_owned(),
        sender_name: name.to_owned(),
        text: text.to_owned(),
        ..Default::default()
    })
}

/// Reads the service's messages, reporting them to `events`, until the
/// gateway stops or the service cannot be reached.
pub async fn listen(link: &Link, events: mpsc::Sender<Event>) -> Result<(), String> {
    let base = base(link)?;
    let number = number(link)?;
    let url = format!("{base}/v1/receive/{}", urlencode(number));
    loop {
        let response = request(link, reqwest::Method::GET, &format!("{url}?timeout={WAIT}"))
            .send()
            .await
            .map_err(unreachable)?;
        if response.status() == reqwest::StatusCode::BAD_REQUEST {
            let why = answer(response).await.err().unwrap_or_default();
            if why.contains("websocket") {
                return stream(link, &url, events).await;
            }
            return Err(why);
        }
        let received = answer(response).await?;
        if events.send(Event::Ready).await.is_err() {
            return Ok(());
        }
        for message in received
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(incoming)
        {
            if events.send(Event::Message(message)).await.is_err() {
                return Ok(());
            }
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// Reads the live stream of a service in json-rpc mode.
async fn stream(link: &Link, url: &str, events: mpsc::Sender<Event>) -> Result<(), String> {
    if !link.token.is_empty() {
        return Err(
            "the Signal service's live stream cannot carry a token; use its normal mode".into(),
        );
    }
    let url = url
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1);
    let mut socket = crate::gateway_net::websocket(&url).await?;
    if events.send(Event::Ready).await.is_err() {
        return Ok(());
    }
    while let Some(frame) = socket.next().await {
        let frame = frame.map_err(|e| format!("the Signal service's stream broke: {e}"))?;
        let Message::Text(text) = frame else {
            continue;
        };
        let Ok(received) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if let Some(message) = incoming(&received) {
            if events.send(Event::Message(message)).await.is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_direct_text_messages_are_taken() {
        let direct = json!({ "envelope": {
            "sourceNumber": "+447700900001", "sourceName": "Grace",
            "dataMessage": { "message": " hi " } } });
        let got = incoming(&direct).unwrap();
        assert_eq!(
            (got.chat.as_str(), got.title.as_str(), got.text.as_str()),
            ("+447700900001", "Grace", "hi")
        );
        let group = json!({ "envelope": { "sourceNumber": "+1",
            "dataMessage": { "message": "hi", "groupInfo": { "groupId": "x" } } } });
        assert!(incoming(&group).is_none());
        let receipt = json!({ "envelope": { "sourceNumber": "+1", "receiptMessage": {} } });
        assert!(incoming(&receipt).is_none());
    }

    #[test]
    fn settings_need_a_number_and_a_safe_service() {
        let mut settings = BTreeMap::new();
        assert!(check_settings(&settings).is_err());
        settings.insert("number".to_owned(), "+447700900123".to_owned());
        assert!(check_settings(&settings).is_ok());
        settings.insert("service".to_owned(), "http://signal.example.com".to_owned());
        assert!(check_settings(&settings).is_err());
        settings.insert("service".to_owned(), "http://localhost:9922/".to_owned());
        assert!(check_settings(&settings).is_ok());
        assert_eq!(urlencode("+44 7"), "%2B44%207");
    }
}
