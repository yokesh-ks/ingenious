//! WhatsApp for the messaging gateway (#530), through Meta's WhatsApp
//! Business Cloud API. Replies go out through the Graph API with the
//! business account's access token. New messages come in on a webhook,
//! `/api/hooks/whatsapp/{gateway}`, which Meta must be able to reach: the
//! server's address on the internet, or a tunnel to it.
//!
//! The webhook needs no device token, since Meta cannot carry one; it is
//! guarded instead by the app secret. Every delivery must be signed with
//! it (`X-Hub-Signature-256`), and anything unsigned or wrongly signed is
//! refused. Meta's subscription check is answered only with the verify
//! token the gateway made.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Router,
};
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::gateway_platforms::{pieces, Event, Incoming, Link};
use crate::state::AppState;

/// Meta's Graph API.
pub const API: &str = "https://graph.facebook.com/v21.0";
/// The longest text message WhatsApp takes.
pub const MAX_TEXT: usize = 4096;
/// The settings a person gives a WhatsApp gateway; it makes its verify
/// token itself.
pub const SETTINGS: &[&str] = &["phone_number_id"];
/// Where Meta delivers a gateway's messages.
pub const HOOKS: &str = "/api/hooks/whatsapp/";

/// What is wrong with a WhatsApp gateway's settings, if anything.
pub fn check_settings(settings: &BTreeMap<String, String>) -> Result<(), String> {
    let id = settings.get("phone_number_id").map_or("", String::as_str);
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err("give the phone number ID from the WhatsApp API setup page".into());
    }
    Ok(())
}

/// A new verify token for Meta's subscription check.
pub fn new_verify_token() -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 16];
    let _ = SystemRandom::new().fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn number_id(link: &Link) -> Result<&str, String> {
    link.settings
        .get("phone_number_id")
        .map(String::as_str)
        .ok_or_else(|| "its phone number ID is missing".to_owned())
}

async fn call(
    link: &Link,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> Result<Value, String> {
    let url = format!("{}/{path}", link.api_base.trim_end_matches('/'));
    let mut request = reqwest::Client::new()
        .request(method, &url)
        .timeout(Duration::from_secs(20))
        .bearer_auth(&link.token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request
        .send()
        .await
        .map_err(|e| format!("cannot reach WhatsApp: {}", e.without_url()))?;
    let status = response.status();
    let value: Value = response.json().await.unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(value);
    }
    let why = value["error"]["message"]
        .as_str()
        .unwrap_or("no reason given");
    Err(format!("WhatsApp answered {status}: {why}"))
}

/// The business number the token and phone number ID belong to.
pub async fn account(link: &Link) -> Result<String, String> {
    if link.app_token.as_deref().is_none_or(str::is_empty) {
        return Err("its app secret is missing".into());
    }
    let id = number_id(link)?;
    let found = call(
        link,
        reqwest::Method::GET,
        &format!("{id}?fields=display_phone_number,verified_name"),
        None,
    )
    .await?;
    let number = found["display_phone_number"].as_str().unwrap_or(id);
    Ok(match found["verified_name"].as_str() {
        Some(name) if !name.is_empty() => format!("{name} ({number})"),
        _ => number.to_owned(),
    })
}

/// Sends `text` to WhatsApp user `to`, in as many messages as it needs.
pub async fn send(link: &Link, to: &str, text: &str) -> Result<(), String> {
    let id = number_id(link)?;
    for piece in pieces(text, MAX_TEXT) {
        let body = json!({
            "messaging_product": "whatsapp",
            "to": to,
            "type": "text",
            "text": { "body": piece },
        });
        call(
            link,
            reqwest::Method::POST,
            &format!("{id}/messages"),
            Some(body),
        )
        .await?;
    }
    Ok(())
}

/// Where each running WhatsApp gateway's messages go, by gateway.
fn listeners() -> &'static Mutex<HashMap<String, mpsc::Sender<Event>>> {
    static LISTENERS: OnceLock<Mutex<HashMap<String, mpsc::Sender<Event>>>> = OnceLock::new();
    LISTENERS.get_or_init(Default::default)
}

/// Whether gateway `id` is waiting for deliveries.
#[cfg(test)]
pub fn is_listening(id: &str) -> bool {
    listeners().lock().unwrap().contains_key(id)
}

/// Takes a gateway's listener out of the map when it stops, unless a
/// newer one has taken its place.
struct Listening {
    gateway: String,
    events: mpsc::Sender<Event>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        let mut all = listeners().lock().unwrap();
        if all
            .get(&self.gateway)
            .is_some_and(|s| s.same_channel(&self.events))
        {
            all.remove(&self.gateway);
        }
    }
}

/// Waits for the webhook's deliveries, which arrive from Meta, until the
/// gateway stops.
pub async fn listen(link: &Link, events: mpsc::Sender<Event>) -> Result<(), String> {
    let _listening = Listening {
        gateway: link.gateway.clone(),
        events: events.clone(),
    };
    listeners()
        .lock()
        .unwrap()
        .insert(link.gateway.clone(), events.clone());
    if events.send(Event::Ready).await.is_err() {
        return Ok(());
    }
    events.closed().await;
    Ok(())
}

/// The text messages a webhook delivery carries.
pub fn incoming(delivery: &Value) -> Vec<Incoming> {
    let mut out = Vec::new();
    let changes = delivery["entry"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|entry| entry["changes"].as_array().into_iter().flatten());
    for change in changes {
        let value = &change["value"];
        let names: HashMap<&str, &str> = value["contacts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| Some((c["wa_id"].as_str()?, c["profile"]["name"].as_str()?)))
            .collect();
        for message in value["messages"].as_array().into_iter().flatten() {
            if message["type"].as_str() != Some("text") {
                continue;
            }
            let (Some(from), Some(text)) =
                (message["from"].as_str(), message["text"]["body"].as_str())
            else {
                continue;
            };
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            let name = names.get(from).copied().unwrap_or(from).to_owned();
            out.push(Incoming {
                chat: from.to_owned(),
                title: name.clone(),
                sender: from.to_owned(),
                sender_name: name,
                text: text.to_owned(),
                ..Default::default()
            });
        }
    }
    out
}

/// Whether `signature` (`sha256=` and hex) signs `body` with `secret`.
pub fn signed(secret: &str, body: &[u8], signature: &str) -> bool {
    let Some(hex) = signature.strip_prefix("sha256=") else {
        return false;
    };
    let Some(tag) = (0..hex.len())
        .step_by(2)
        .map(|i| {
            hex.get(i..i + 2)
                .and_then(|b| u8::from_str_radix(b, 16).ok())
        })
        .collect::<Option<Vec<u8>>>()
    else {
        return false;
    };
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
    ring::hmac::verify(&key, body, &tag).is_ok()
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/hooks/whatsapp/{id}", get(subscribe).post(deliver))
}

/// The WhatsApp gateway `id`, if there is one.
async fn gateway(state: &AppState, id: &str) -> Option<db::gateways::GatewayRow> {
    db::gateways::get(&state.db, id)
        .await
        .ok()
        .flatten()
        .filter(|g| g.platform == "whatsapp")
}

/// Meta's subscription check: the challenge back, when the verify token
/// is the gateway's.
async fn subscribe(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<String, StatusCode> {
    let gateway = gateway(&state, &id).await.ok_or(StatusCode::NOT_FOUND)?;
    let settings: BTreeMap<String, String> =
        serde_json::from_str(&gateway.settings).unwrap_or_default();
    let expected = settings.get("verify_token").filter(|t| !t.is_empty());
    let given = query.get("hub.verify_token");
    if query.get("hub.mode").map(String::as_str) != Some("subscribe")
        || expected.is_none()
        || given != expected
    {
        return Err(StatusCode::FORBIDDEN);
    }
    query
        .get("hub.challenge")
        .cloned()
        .ok_or(StatusCode::BAD_REQUEST)
}

/// A delivery from Meta: refused unless signed with the app secret, and
/// passed to the gateway while it runs.
async fn deliver(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let Some(gateway) = gateway(&state, &id).await else {
        return StatusCode::NOT_FOUND;
    };
    let secret = match &state.settings.secrets {
        Some(store) => store
            .get(&crate::gateways::app_token_name(&gateway.id))
            .await
            .ok()
            .flatten(),
        None => None,
    };
    let signature = headers
        .get("x-hub-signature-256")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    match secret {
        Some(secret) if signed(&secret, &body, signature) => {}
        _ => return StatusCode::UNAUTHORIZED,
    }
    let Ok(delivery) = serde_json::from_slice::<Value>(&body) else {
        return StatusCode::BAD_REQUEST;
    };
    let messages = incoming(&delivery);
    if messages.is_empty() {
        return StatusCode::OK;
    }
    let events = listeners().lock().unwrap().get(&id).cloned();
    let Some(events) = events else {
        // Meta tries again for a while, so the messages wait for the
        // gateway to be switched on.
        return StatusCode::SERVICE_UNAVAILABLE;
    };
    for message in messages {
        if events.send(Event::Message(message)).await.is_err() {
            return StatusCode::SERVICE_UNAVAILABLE;
        }
    }
    StatusCode::OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delivery_gives_its_text_messages_with_names() {
        let delivery = json!({ "entry": [{ "changes": [{ "value": {
            "contacts": [{ "wa_id": "447700900001", "profile": { "name": "Grace" } }],
            "messages": [
                { "from": "447700900001", "type": "text", "text": { "body": " hi " } },
                { "from": "447700900001", "type": "image", "image": {} },
            ],
        } }] }] });
        let got = incoming(&delivery);
        assert_eq!(got.len(), 1);
        assert_eq!(
            (
                got[0].chat.as_str(),
                got[0].sender_name.as_str(),
                got[0].text.as_str()
            ),
            ("447700900001", "Grace", "hi")
        );
        assert!(incoming(&json!({ "entry": [] })).is_empty());
    }

    #[test]
    fn only_the_app_secret_signs_a_delivery() {
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, b"shh");
        let tag = ring::hmac::sign(&key, b"{}");
        let hex: String = tag.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        assert!(signed("shh", b"{}", &format!("sha256={hex}")));
        assert!(!signed("other", b"{}", &format!("sha256={hex}")));
        assert!(!signed("shh", b"{ }", &format!("sha256={hex}")));
        assert!(!signed("shh", b"{}", &hex));
        assert!(!signed("shh", b"{}", "sha256=zz"));
    }

    #[test]
    fn settings_need_a_phone_number_id() {
        let mut settings = BTreeMap::new();
        assert!(check_settings(&settings).is_err());
        settings.insert("phone_number_id".to_owned(), "1234".to_owned());
        assert!(check_settings(&settings).is_ok());
        assert_eq!(new_verify_token().len(), 32);
    }
}
