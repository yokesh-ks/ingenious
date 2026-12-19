//! Settings → Voice (PRD 2.0 §9, #535): the speech provider that hears
//! what is said to a bot and speaks its replies, named wherever voice is
//! offered.

use dioxus::prelude::*;
use protocol::types::{SaveSpeechSettings, SpeechSettings};

use super::{Failure, INPUT, Load, PRIMARY, SELECT, use_load};
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;

// i18n: not translatable (API path)
pub const PATH: &str = "/api/speech";
// i18n: not translatable (provider ids)
const OPENAI: &str = "openai";
// i18n: not translatable (provider ids)
const CUSTOM: &str = "custom";

/// What saving the form sends: the provider, or none, with its fields
/// trimmed. A key is sent only when one was typed.
pub fn to_save(
    provider: &str,
    base_url: &str,
    transcribe_model: &str,
    speak_model: &str,
    voice: &str,
    key: &str,
) -> SaveSpeechSettings {
    let provider = provider.trim();
    let key = key.trim();
    SaveSpeechSettings {
        provider: (!provider.is_empty()).then(|| provider.to_owned()),
        base_url: base_url.trim().to_owned(),
        transcribe_model: transcribe_model.trim().to_owned(),
        speak_model: speak_model.trim().to_owned(),
        voice: voice.trim().to_owned(),
        key: (!key.is_empty()).then(|| key.to_owned()),
    }
}

/// The Voice settings page.
#[component]
pub fn VoiceSection() -> Element {
    let (saved, _) = use_load::<SpeechSettings>(PATH);
    match &*saved.read() {
        Load::Reading => rsx! {
            p { class: "text-sm text-muted-foreground", {t("common.loading")} }
        },
        Load::Failed(why) => rsx! { Failure { text: Some(why.clone()) } },
        Load::Ready(speech) => rsx! { VoiceForm { speech: speech.clone() } },
    }
}

#[component]
fn VoiceForm(speech: SpeechSettings) -> Element {
    let host = use_host();
    let mut current = use_signal(|| speech.clone());
    let mut provider = use_signal(|| speech.provider.clone().unwrap_or_default());
    let mut base_url = use_signal(|| speech.base_url.clone());
    let mut transcribe_model = use_signal(|| speech.transcribe_model.clone());
    let mut speak_model = use_signal(|| speech.speak_model.clone());
    let mut voice = use_signal(|| speech.voice.clone());
    let mut key = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let mut save = move |_: ()| {
        let host = host.clone();
        let body = to_save(
            &provider(),
            &base_url(),
            &transcribe_model(),
            &speak_model(),
            &voice(),
            &key(),
        );
        busy.set(true);
        spawn(async move {
            match host.put::<_, SpeechSettings>(PATH, &body).await {
                Ok(saved) => {
                    provider.set(saved.provider.clone().unwrap_or_default());
                    base_url.set(saved.base_url.clone());
                    transcribe_model.set(saved.transcribe_model.clone());
                    speak_model.set(saved.speak_model.clone());
                    voice.set(saved.voice.clone());
                    key.set(String::new());
                    current.set(saved);
                    error.set(None);
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };

    let now = current();
    let chosen = provider();
    rsx! {
        p { class: "text-sm text-muted-foreground", {t("settings.voice.description")} }
        form {
            class: "flex max-w-lg flex-col gap-3",
            onsubmit: move |e: FormEvent| {
                e.prevent_default();
                save(());
            },
            label { class: "flex flex-col gap-1 text-sm",
                {t("settings.voice.provider")}
                select {
                    class: SELECT,
                    onchange: move |e| provider.set(e.value()),
                    option { value: "", selected: chosen.is_empty(), {t("settings.voice.none")} }
                    option { value: OPENAI, selected: chosen == OPENAI, {t("settings.voice.openai")} }
                    option { value: CUSTOM, selected: chosen == CUSTOM, {t("settings.voice.custom")} }
                }
            }
            if chosen == OPENAI {
                p { class: "text-xs text-muted-foreground", {t("settings.voice.openaiHint")} }
            }
            if chosen == CUSTOM {
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.voice.baseUrl")}
                    input {
                        class: INPUT,
                        r#type: "url",
                        // i18n: not translatable (an address).
                        placeholder: "http://127.0.0.1:8000/v1",
                        value: "{base_url}",
                        oninput: move |e| base_url.set(e.value()),
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.voice.key")}
                    input {
                        class: INPUT,
                        r#type: "password",
                        autocomplete: "off",
                        placeholder: if now.key_saved && now.provider.as_deref() == Some(CUSTOM) { t("settings.voice.keySaved") } else { t("settings.voice.keyOptional") },
                        value: "{key}",
                        oninput: move |e| key.set(e.value()),
                    }
                }
            }
            if !chosen.is_empty() {
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.voice.transcribeModel")}
                    input {
                        class: INPUT,
                        value: "{transcribe_model}",
                        oninput: move |e| transcribe_model.set(e.value()),
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.voice.speakModel")}
                    input {
                        class: INPUT,
                        value: "{speak_model}",
                        oninput: move |e| speak_model.set(e.value()),
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.voice.voice")}
                    input {
                        class: INPUT,
                        value: "{voice}",
                        oninput: move |e| voice.set(e.value()),
                    }
                }
            }
            div {
                button { r#type: "submit", class: PRIMARY, disabled: busy(), {t("common.save")} }
            }
        }
        Failure { text: error() }
        p { class: "text-sm",
            match now.name.clone() {
                Some(name) => tf("settings.voice.inUse", &[("name", &name)]),
                None => t("settings.voice.off"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_trims_and_sends_a_key_only_when_typed() {
        let off = to_save(" ", "", "", "", "", "");
        assert_eq!(off.provider, None);
        assert_eq!(off.key, None);
        let custom = to_save("custom", " http://x/v1 ", "w", "t", "alloy", " k ");
        assert_eq!(custom.provider.as_deref(), Some("custom"));
        assert_eq!(custom.base_url, "http://x/v1");
        assert_eq!(custom.key.as_deref(), Some("k"));
    }
}
