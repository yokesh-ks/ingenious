//! Talking to a bot by voice (PRD 2.0 §9, #535). Speech goes through a
//! speech provider the user sets up, named wherever voice is offered:
//! OpenAI with its saved key, or any OpenAI-compatible speech server, such
//! as one running on this machine. Push-to-talk sends a recording here; it
//! is turned into text, sent to the bot's chat, and the bot's reply comes
//! back to be spoken.

use base64::Engine;
use std::sync::Arc;

use api_types::{BotVoiceReply, SaveSpeechSettings, SpeechSettings, SpeechText};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{projects::ApiFailure, state::AppState};

/// The setting the provider is kept under.
const SETTING: &str = "speech";
/// The secret a custom provider's key is kept under.
const KEY_SECRET: &str = "speech:key";
/// The largest recording taken, as OpenAI's own limit.
const MOST_AUDIO: usize = 25 * 1024 * 1024;
/// The longest reply spoken.
const MOST_SPOKEN: usize = 4096;
const OPENAI_BASE: &str = "https://api.openai.com/v1";

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/speech", get(read).put(save))
        .route(
            "/speech/transcribe",
            put(transcribe_upload)
                .post(transcribe_upload)
                .layer(DefaultBodyLimit::max(MOST_AUDIO)),
        )
        .route("/speech/speak", get(speak))
        .route(
            "/bots/{id}/voice",
            put(voice_turn)
                .post(voice_turn)
                .layer(DefaultBodyLimit::max(MOST_AUDIO)),
        )
}

/// The provider as kept.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
struct Kept {
    provider: Option<String>,
    base_url: String,
    transcribe_model: String,
    speak_model: String,
    voice: String,
}

/// A provider ready to use.
struct Ready {
    name: String,
    base: String,
    key: Option<String>,
    kept: Kept,
}

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn not_configured() -> ApiFailure {
    ApiFailure::new(
        StatusCode::BAD_REQUEST,
        "set up a speech provider in Settings → Voice first".to_string(),
    )
    .code("speech_not_configured")
}

fn bad_request(text: impl Into<String>) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text.into())
}

/// The default model and voice for `provider` where the user left them
/// blank.
fn filled(mut kept: Kept) -> Kept {
    let blank = |text: &str| text.trim().is_empty();
    if kept.provider.as_deref() == Some("openai") {
        if blank(&kept.transcribe_model) {
            kept.transcribe_model = "gpt-4o-mini-transcribe".into();
        }
        if blank(&kept.speak_model) {
            kept.speak_model = "gpt-4o-mini-tts".into();
        }
    } else {
        if blank(&kept.transcribe_model) {
            kept.transcribe_model = "whisper-1".into();
        }
        if blank(&kept.speak_model) {
            kept.speak_model = "tts-1".into();
        }
    }
    if blank(&kept.voice) {
        kept.voice = "alloy".into();
    }
    kept
}

async fn kept(state: &AppState) -> Kept {
    let text = db::get_setting(&state.db, SETTING).await.ok().flatten();
    text.and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

async fn custom_key(state: &AppState) -> Option<String> {
    let store = state.settings.secrets.as_ref()?;
    store
        .get(KEY_SECRET)
        .await
        .ok()
        .flatten()
        .filter(|k| !k.is_empty())
}

/// The host part of `url`, to name a custom provider by.
fn host_of(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|u| {
            let host = u.host_str()?.to_string();
            Some(match u.port() {
                Some(port) => format!("{host}:{port}"),
                None => host,
            })
        })
        .unwrap_or_else(|| url.to_string())
}

/// The provider set up now, ready to use, or why it is not.
async fn ready(state: &AppState) -> Result<Ready, ApiFailure> {
    let kept = filled(kept(state).await);
    match kept.provider.as_deref() {
        Some("openai") => {
            let key = state.settings.key("openai").ok_or_else(|| {
                ApiFailure::new(
                    StatusCode::BAD_REQUEST,
                    "save an OpenAI key in Settings → Providers to use OpenAI for voice"
                        .to_string(),
                )
                .code("speech_needs_key")
            })?;
            let base = state
                .settings
                .base_url("openai")
                .unwrap_or_else(|| OPENAI_BASE.to_string());
            Ok(Ready {
                name: "OpenAI".into(),
                base,
                key: Some(key),
                kept,
            })
        }
        Some("custom") if !kept.base_url.trim().is_empty() => Ok(Ready {
            name: host_of(&kept.base_url),
            base: kept.base_url.trim().to_string(),
            key: custom_key(state).await,
            kept,
        }),
        _ => Err(not_configured()),
    }
}

async fn settings_of(state: &AppState) -> SpeechSettings {
    let kept = kept(state).await;
    let (name, key_saved) = match kept.provider.as_deref() {
        Some("openai") => (
            Some("OpenAI".to_string()),
            state.settings.key("openai").is_some(),
        ),
        Some("custom") if !kept.base_url.trim().is_empty() => (
            Some(host_of(&kept.base_url)),
            custom_key(state).await.is_some(),
        ),
        _ => (None, false),
    };
    SpeechSettings {
        provider: name.as_ref().and(kept.provider.clone()),
        name,
        base_url: kept.base_url,
        transcribe_model: kept.transcribe_model,
        speak_model: kept.speak_model,
        voice: kept.voice,
        key_saved,
    }
}

/// `GET /api/speech`.
async fn read(State(state): State<Arc<AppState>>) -> Json<SpeechSettings> {
    Json(settings_of(&state).await)
}

/// `PUT /api/speech`: sets up, changes or turns off the speech provider.
async fn save(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SaveSpeechSettings>,
) -> Result<Json<SpeechSettings>, ApiFailure> {
    let provider = body
        .provider
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty());
    let base_url = body.base_url.trim().trim_end_matches('/').to_string();
    match provider.as_deref() {
        None | Some("openai") => {}
        Some("custom") => {
            let url = reqwest::Url::parse(&base_url).map_err(|_| {
                bad_request("give the speech server's address, such as http://127.0.0.1:8000/v1")
            })?;
            if !matches!(url.scheme(), "http" | "https") {
                return Err(bad_request(
                    "the speech server's address must be http or https",
                ));
            }
        }
        Some(other) => return Err(bad_request(format!("{other:?} is not a speech provider"))),
    }
    let kept = Kept {
        provider,
        base_url,
        transcribe_model: body.transcribe_model.trim().to_string(),
        speak_model: body.speak_model.trim().to_string(),
        voice: body.voice.trim().to_string(),
    };
    let text = serde_json::to_string(&kept).map_err(internal)?;
    db::set_setting(&state.db, SETTING, &text)
        .await
        .map_err(internal)?;
    if let Some(key) = body.key {
        let store = state
            .settings
            .secrets
            .as_ref()
            .ok_or_else(|| internal("the secret store is not available"))?;
        let key = key.trim();
        if key.is_empty() {
            store.remove(KEY_SECRET).await.map_err(internal)?;
        } else {
            store.set(KEY_SECRET, key).await.map_err(internal)?;
        }
    }
    Ok(Json(settings_of(&state).await))
}

#[derive(Debug, Deserialize)]
struct AudioQuery {
    /// The recording's format, such as `webm`.
    format: Option<String>,
}

/// The file name and type to send a recording in `format` under.
fn audio_file(format: Option<&str>) -> (&'static str, &'static str) {
    match format.unwrap_or("webm") {
        "ogg" => ("speech.ogg", "audio/ogg"),
        "mp4" | "m4a" => ("speech.m4a", "audio/mp4"),
        "wav" => ("speech.wav", "audio/wav"),
        "mp3" | "mpeg" => ("speech.mp3", "audio/mpeg"),
        _ => ("speech.webm", "audio/webm"),
    }
}

/// A multipart form with `model` and the recording as `file`.
fn transcription_form(model: &str, audio: &[u8], format: Option<&str>) -> (String, Vec<u8>) {
    let boundary = "ingenious-speech-boundary-7d1f";
    let (file, kind) = audio_file(format);
    let mut body = Vec::with_capacity(audio.len() + 512);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\n{model}\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file}\"\r\n\
             Content-Type: {kind}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(audio);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .unwrap_or_default()
}

/// What the provider heard in `audio`.
async fn transcribe(
    ready: &Ready,
    audio: &[u8],
    format: Option<&str>,
) -> Result<String, ApiFailure> {
    if audio.is_empty() {
        return Err(bad_request("the recording was empty"));
    }
    let (kind, body) = transcription_form(&ready.kept.transcribe_model, audio, format);
    let mut request = http()
        .post(format!("{}/audio/transcriptions", ready.base))
        .header(header::CONTENT_TYPE, kind)
        .body(body);
    if let Some(key) = &ready.key {
        request = request.bearer_auth(key);
    }
    let res = request
        .send()
        .await
        .map_err(|e| provider_failed(ready, e))?;
    let status = res.status();
    let answer: Value = res.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(provider_failed(ready, answer_error(&answer, status)));
    }
    let text = answer["text"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    if text.is_empty() {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "no words were heard in the recording".to_string(),
        )
        .code("speech_heard_nothing"));
    }
    Ok(text)
}

fn answer_error(answer: &Value, status: reqwest::StatusCode) -> String {
    answer["error"]["message"]
        .as_str()
        .or_else(|| answer["error"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("it answered {status}"))
}

fn provider_failed(ready: &Ready, why: impl std::fmt::Display) -> ApiFailure {
    ApiFailure::new(
        StatusCode::BAD_GATEWAY,
        format!("{} could not do it: {why}", ready.name),
    )
}

/// `PUT /api/speech/transcribe?format=webm`: a recording, as text.
async fn transcribe_upload(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AudioQuery>,
    audio: Bytes,
) -> Result<Json<SpeechText>, ApiFailure> {
    let ready = ready(&state).await?;
    let text = transcribe(&ready, &audio, q.format.as_deref()).await?;
    Ok(Json(SpeechText { text }))
}

#[derive(Debug, Deserialize)]
struct SpeakQuery {
    text: String,
}

/// `GET /api/speech/speak?text=…`: `text` spoken, as MP3, for an audio
/// player to play.
async fn speak(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SpeakQuery>,
) -> Result<Response, ApiFailure> {
    let ready = ready(&state).await?;
    let audio = spoken(&ready, &q.text).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "audio/mpeg"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        audio,
    )
        .into_response())
}

/// `text` spoken by the provider, as MP3. Text past [`MOST_SPOKEN`]
/// bytes is cut.
async fn spoken(ready: &Ready, text: &str) -> Result<Bytes, ApiFailure> {
    let mut text = text.trim().to_string();
    if text.is_empty() {
        return Err(bad_request("give the text to speak"));
    }
    if text.len() > MOST_SPOKEN {
        let mut end = MOST_SPOKEN;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    let mut request = http()
        .post(format!("{}/audio/speech", ready.base))
        .json(&json!({
            "model": ready.kept.speak_model,
            "voice": ready.kept.voice,
            "input": text,
            "response_format": "mp3",
        }));
    if let Some(key) = &ready.key {
        request = request.bearer_auth(key);
    }
    let res = request
        .send()
        .await
        .map_err(|e| provider_failed(ready, e))?;
    let status = res.status();
    if !status.is_success() {
        let answer: Value = res.json().await.unwrap_or(Value::Null);
        return Err(provider_failed(ready, answer_error(&answer, status)));
    }
    res.bytes().await.map_err(|e| provider_failed(ready, e))
}

#[derive(Debug, Deserialize)]
struct VoiceQuery {
    format: Option<String>,
    /// Whether to speak the reply too.
    #[serde(default)]
    speak: bool,
}

/// `PUT /api/bots/{id}/voice?format=webm&speak=true`: a spoken turn. The
/// recording is turned into text and sent in the bot's chat, and the bot's
/// reply comes back once its turn ends, spoken too when `speak` is set.
async fn voice_turn(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(q): Query<VoiceQuery>,
    audio: Bytes,
) -> Result<Json<BotVoiceReply>, ApiFailure> {
    crate::bots::found(&state, &id).await?;
    let ready = ready(&state).await?;
    let heard = transcribe(&ready, &audio, q.format.as_deref()).await?;
    let Json(session) = crate::bot_chat::open_chat(State(state.clone()), Path(id)).await?;
    let reply = crate::bot_channels::run_turn(&state, &session.id, &heard)
        .await
        .map_err(|why| {
            ApiFailure::new(
                StatusCode::BAD_GATEWAY,
                format!("the bot could not answer: {why}"),
            )
        })?;
    let (audio, speak_error) = if q.speak && !reply.trim().is_empty() {
        match spoken(&ready, &reply).await {
            Ok(mp3) => (
                Some(base64::engine::general_purpose::STANDARD.encode(mp3)),
                None,
            ),
            Err(failure) => (None, Some(failure.message().to_string())),
        }
    } else {
        (None, None)
    };
    Ok(Json(BotVoiceReply {
        heard,
        reply,
        provider: ready.name,
        audio,
        speak_error,
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use agent::{
        model::{ModelClient, ModelError, ModelEvent, ModelRequest},
        Agent,
    };
    use services::{log::SessionLog, EventService};
    use tokio::sync::mpsc;

    use super::*;

    /// Replies "Aye" to every request, keeping what it was sent.
    #[derive(Default)]
    struct Model(Mutex<Vec<String>>);

    impl ModelClient for Model {
        fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            self.0
                .lock()
                .unwrap()
                .push(format!("{:?}", request.messages));
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("Aye".into()))).await;
            });
            rx
        }
    }

    /// A stand-in speech server that hears "hello there" and speaks
    /// "MP3:" and the text.
    async fn fake_speech() -> String {
        let app = Router::new()
            .route(
                "/v1/audio/transcriptions",
                axum::routing::post(|headers: axum::http::HeaderMap, body: Bytes| async move {
                    let kind = headers[header::CONTENT_TYPE].to_str().unwrap().to_string();
                    let body = String::from_utf8_lossy(&body).into_owned();
                    assert!(kind.starts_with("multipart/form-data; boundary="));
                    assert!(
                        body.contains("name=\"model\"\r\n\r\nwhisper-1\r\n"),
                        "{body}"
                    );
                    assert!(body.contains("filename=\"speech.ogg\""), "{body}");
                    let heard = if body.contains("SILENCE") {
                        ""
                    } else {
                        "hello there"
                    };
                    Json(json!({ "text": heard }))
                }),
            )
            .route(
                "/v1/audio/speech",
                axum::routing::post(|Json(body): Json<Value>| async move {
                    assert_eq!(body["voice"], "nova");
                    format!("MP3:{}", body["input"].as_str().unwrap())
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}/v1")
    }

    #[test]
    fn a_recording_goes_in_a_multipart_form() {
        let (kind, body) = transcription_form("m", b"AUDIO", Some("wav"));
        let text = String::from_utf8(body).unwrap();
        let boundary = kind.split("boundary=").nth(1).unwrap();
        assert!(text.starts_with(&format!("--{boundary}\r\n")));
        assert!(
            text.contains("filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\nAUDIO\r\n")
        );
        assert!(text.ends_with(&format!("--{boundary}--\r\n")));
        assert_eq!(audio_file(None), ("speech.webm", "audio/webm"));
    }

    #[test]
    fn a_custom_provider_is_named_by_its_host() {
        assert_eq!(host_of("http://127.0.0.1:8000/v1"), "127.0.0.1:8000");
        assert_eq!(
            host_of("https://speech.example.com/v1"),
            "speech.example.com"
        );
    }

    #[tokio::test]
    async fn speech_needs_a_provider_then_a_spoken_turn_reaches_the_bot() {
        crate::test_support::chat_data_dir();
        let logs = std::env::temp_dir().join(format!("ig-speech-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&logs);
        let model = Arc::new(Model::default());
        let events = EventService::with_log(Arc::new(SessionLog::open(logs).unwrap()));
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(model.clone(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new()
            .nest(
                "/api",
                crate::projects::router()
                    .merge(crate::bots::router())
                    .merge(router()),
            )
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let api = format!("http://{addr}/api");
        let client = reqwest::Client::new();

        let folder = std::env::temp_dir().join(format!("ig-speech-bot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let bot: Value = client
            .post(format!("{api}/bots"))
            .json(&json!({"name": "Ada", "persona": "", "folder": folder, "approval_mode": "auto_edit"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let bot_id = bot["id"].as_str().expect("the bot is made").to_string();

        // With no provider, voice is refused and says so.
        let none: Value = client
            .get(format!("{api}/speech"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(none["provider"], Value::Null);
        let res = client
            .put(format!("{api}/bots/{bot_id}/voice?format=ogg"))
            .body("AUDIO")
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), reqwest::StatusCode::BAD_REQUEST);
        assert!(res.text().await.unwrap().contains("speech_not_configured"));
        // OpenAI needs its key saved.
        let saved: Value = client
            .put(format!("{api}/speech"))
            .json(&json!({"provider": "openai"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(saved["name"], "OpenAI");
        assert_eq!(saved["key_saved"], false);
        let res = client
            .put(format!("{api}/speech/transcribe"))
            .body("AUDIO")
            .send()
            .await
            .unwrap();
        assert!(res.text().await.unwrap().contains("speech_needs_key"));

        // A speech server of the user's own, named by its address.
        let base = fake_speech().await;
        let res = client
            .put(format!("{api}/speech"))
            .json(&json!({"provider": "custom", "base_url": "ftp://nope"}))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), reqwest::StatusCode::BAD_REQUEST);
        let saved: Value = client
            .put(format!("{api}/speech"))
            .json(&json!({"provider": "custom", "base_url": format!("{base}/"), "voice": "nova"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(saved["provider"], "custom");
        assert_eq!(saved["name"], host_of(&base));

        let heard: Value = client
            .put(format!("{api}/speech/transcribe?format=ogg"))
            .body("AUDIO")
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(heard["text"], "hello there");
        let res = client
            .put(format!("{api}/speech/transcribe?format=ogg"))
            .body("SILENCE")
            .send()
            .await
            .unwrap();
        assert!(res.text().await.unwrap().contains("speech_heard_nothing"));

        // Push-to-talk: heard, sent to the bot, answered.
        let res = client
            .put(format!("{api}/bots/{bot_id}/voice?format=ogg"))
            .body("AUDIO")
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), reqwest::StatusCode::OK);
        let turn: Value = res.json().await.unwrap();
        assert_eq!(turn["heard"], "hello there");
        assert_eq!(turn["reply"], "Aye");
        assert_eq!(turn["provider"], host_of(&base));
        assert!(model
            .0
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .contains("hello there"));

        // The reply is spoken.
        let res = client
            .get(format!("{api}/speech/speak?text=Aye"))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), reqwest::StatusCode::OK);
        assert_eq!(res.headers()[header::CONTENT_TYPE], "audio/mpeg");
        assert_eq!(res.text().await.unwrap(), "MP3:Aye");

        // Asked to, the turn comes back spoken.
        let turn: Value = client
            .put(format!("{api}/bots/{bot_id}/voice?format=ogg&speak=true"))
            .body("AUDIO")
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(turn["reply"], "Aye");
        let mp3 = base64::engine::general_purpose::STANDARD
            .decode(turn["audio"].as_str().unwrap())
            .unwrap();
        assert_eq!(mp3, b"MP3:Aye");
        assert!(turn["speak_error"].is_null());
    }
}
