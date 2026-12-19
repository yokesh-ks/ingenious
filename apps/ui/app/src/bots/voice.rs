//! Talking to a bot by voice (PRD 2.0 §9, #535): hold the button to speak,
//! let go to send. What was heard goes to the bot's chat, and its reply is
//! spoken back through the speech provider, which is named here. With no
//! provider set up, the bar says where to set one up.

use dioxus::prelude::*;
use protocol::types::{BotVoiceReply, SpeechSettings};
use serde::Deserialize;

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{Failure, GHOST, Load, PRIMARY, Toggle, use_load};
use crate::shell::encode;

/// Records from the microphone until Rust sends a message, then sends the
/// recording back as bytes with its format.
// i18n: not translatable (a script).
const RECORD: &str = r#"
const stop = dioxus.recv();
try {
  const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  const kinds = ['audio/webm', 'audio/ogg', 'audio/mp4'];
  const kind = kinds.find((k) => MediaRecorder.isTypeSupported(k)) || '';
  const recorder = new MediaRecorder(stream, kind ? { mimeType: kind } : {});
  const parts = [];
  recorder.ondataavailable = (e) => { if (e.data.size) parts.push(e.data); };
  const stopped = new Promise((done) => { recorder.onstop = done; });
  recorder.start();
  dioxus.send({ started: true });
  await stop;
  recorder.stop();
  await stopped;
  stream.getTracks().forEach((track) => track.stop());
  const blob = new Blob(parts, { type: recorder.mimeType });
  const format = (recorder.mimeType.split('/')[1] || 'webm').split(';')[0];
  const bytes = Array.from(new Uint8Array(await blob.arrayBuffer()));
  dioxus.send({ format, bytes });
} catch (e) {
  dioxus.send({ error: String((e && e.message) || e) });
}
"#;

/// One message from the recording script.
#[derive(Debug, Default, Deserialize)]
struct Heard {
    #[serde(default)]
    started: bool,
    format: Option<String>,
    bytes: Option<Vec<u8>>,
    error: Option<String>,
}

/// Where a spoken turn with bot `id` goes: the recording's `format`, and
/// whether the reply should come back spoken.
pub fn voice_path(id: &str, format: &str, speak: bool) -> String {
    // i18n: not translatable (host path).
    format!(
        "/api/bots/{}/voice?format={}&speak={speak}",
        encode(id),
        encode(format)
    )
}

/// A spoken reply as an address an audio player can play.
pub fn audio_source(mp3_base64: &str) -> String {
    // i18n: not translatable (a data address).
    format!("data:audio/mpeg;base64,{mp3_base64}")
}

#[derive(Clone, PartialEq)]
enum Talk {
    Idle,
    Listening,
    Sending,
}

/// The voice bar above a bot's chat.
#[component]
pub fn BotVoice(bot_id: String) -> Element {
    let (speech, _) = use_load::<SpeechSettings>(crate::settings::voice::PATH);
    match &*speech.read() {
        Load::Ready(SpeechSettings {
            name: Some(name), ..
        }) => rsx! { VoiceBar { bot_id: bot_id.clone(), provider: name.clone() } },
        Load::Ready(_) => rsx! {
            p { class: "border-b px-4 py-2 text-xs text-muted-foreground",
                {t("bots.voice.notSetUp")}
            }
        },
        _ => rsx! {},
    }
}

#[component]
fn VoiceBar(bot_id: String, provider: String) -> Element {
    let host = use_host();
    let mut talk = use_signal(|| Talk::Idle);
    let mut recorder = use_signal(|| None::<document::Eval>);
    let mut speak = use_signal(|| true);
    let mut turn = use_signal(|| None::<BotVoiceReply>);
    let mut error = use_signal(|| None::<String>);

    let start = {
        let bot_id = bot_id.clone();
        move |_| {
            if talk() != Talk::Idle {
                return;
            }
            let host = host.clone();
            let bot_id = bot_id.clone();
            let mut eval = document::eval(RECORD);
            recorder.set(Some(eval));
            talk.set(Talk::Listening);
            error.set(None);
            spawn(async move {
                let recording = loop {
                    match eval.recv::<Heard>().await {
                        Ok(Heard { started: true, .. }) => continue,
                        Ok(heard) => break heard,
                        Err(e) => {
                            break Heard {
                                error: Some(format!("{e:?}")),
                                ..Heard::default()
                            };
                        }
                    }
                };
                recorder.set(None);
                let (Some(format), Some(bytes)) = (recording.format, recording.bytes) else {
                    let why = recording.error.unwrap_or_default();
                    error.set(Some(tf("bots.voice.micFailed", &[("why", &why)])));
                    talk.set(Talk::Idle);
                    return;
                };
                if bytes.is_empty() {
                    talk.set(Talk::Idle);
                    return;
                }
                talk.set(Talk::Sending);
                let path = voice_path(&bot_id, &format, speak());
                match host.put_bytes::<BotVoiceReply>(&path, bytes).await {
                    Ok(reply) => turn.set(Some(reply)),
                    Err(e) => error.set(Some(host_error(&e))),
                }
                talk.set(Talk::Idle);
            });
        }
    };
    let mut finish = move || {
        if let Some(eval) = recorder.take() {
            let _ = eval.send(true);
        }
    };

    let state = talk();
    let label = match state {
        Talk::Idle => t("bots.voice.hold"),
        Talk::Listening => t("bots.voice.listening"),
        Talk::Sending => t("bots.voice.sending"),
    };
    let shown = turn();
    rsx! {
        div { class: "flex flex-col gap-2 border-b px-4 py-2 text-sm",
            div { class: "flex flex-wrap items-center gap-3",
                button {
                    r#type: "button",
                    class: if state == Talk::Listening { PRIMARY } else { GHOST },
                    aria_pressed: "{state == Talk::Listening}",
                    disabled: state == Talk::Sending,
                    onpointerdown: start,
                    onpointerup: move |_| finish(),
                    onpointerleave: move |_| finish(),
                    {label}
                }
                Toggle {
                    checked: speak(),
                    label: t("bots.voice.speakReplies"),
                    onchange: move |on| speak.set(on),
                }
                span { class: "text-xs text-muted-foreground",
                    {tf("bots.voice.provider", &[("name", &provider)])}
                }
            }
            Failure { text: error() }
            if let Some(reply) = shown {
                p { class: "text-xs text-muted-foreground",
                    {tf("bots.voice.heard", &[("text", &reply.heard)])}
                }
                if let Some(why) = reply.speak_error.clone() {
                    p { class: "text-xs text-destructive",
                        {tf("bots.voice.speakFailed", &[("why", &why)])}
                    }
                }
                if let Some(mp3) = reply.audio.clone() {
                    audio { autoplay: true, controls: true, class: "h-8", src: audio_source(&mp3) }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spoken_turn_names_the_bot_format_and_speaking() {
        assert_eq!(
            voice_path("b 1", "webm", true),
            "/api/bots/b%201/voice?format=webm&speak=true"
        );
        assert_eq!(
            voice_path("b", "ogg", false),
            "/api/bots/b/voice?format=ogg&speak=false"
        );
    }

    #[test]
    fn a_reply_plays_from_a_data_address() {
        assert_eq!(audio_source("QUJD"), "data:audio/mpeg;base64,QUJD");
    }

    #[test]
    fn the_script_says_when_it_started_and_what_it_heard() {
        let heard: Heard = serde_json::from_str(r#"{"format":"webm","bytes":[1,2]}"#).unwrap();
        assert_eq!(heard.bytes, Some(vec![1, 2]));
        let started: Heard = serde_json::from_str(r#"{"started":true}"#).unwrap();
        assert!(started.started);
    }
}
