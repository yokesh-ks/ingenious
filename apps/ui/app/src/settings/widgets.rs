//! Settings → Widgets (PRD 2.0 §7, #469): where weather and stock widgets
//! get their data. Calculations need nothing and always show.

use dioxus::prelude::*;
use protocol::types::{SaveWidgetSettings, WidgetSettings};

use super::{Failure, INPUT, Load, PRIMARY, use_load};
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;

// i18n: not translatable (API path)
const PATH: &str = "/api/settings/widgets";

/// What a save sends: the key only when one was typed or removed.
fn save_body(weather: bool, typed: &str, remove: bool) -> SaveWidgetSettings {
    let typed = typed.trim();
    SaveWidgetSettings {
        weather,
        stock_api_key: if remove {
            Some(String::new())
        } else {
            (!typed.is_empty()).then(|| typed.to_string())
        },
    }
}

/// The Widgets settings page.
#[component]
pub fn WidgetsSection() -> Element {
    let (saved, _) = use_load::<WidgetSettings>(PATH);
    match &*saved.read() {
        Load::Reading => rsx! {
            p { class: "text-sm text-muted-foreground", {t("common.loading")} }
        },
        Load::Failed(why) => rsx! { Failure { text: Some(why.clone()) } },
        Load::Ready(settings) => rsx! { WidgetsForm { settings: settings.clone() } },
    }
}

#[component]
fn WidgetsForm(settings: WidgetSettings) -> Element {
    let host = use_host();
    let mut weather = use_signal(|| settings.weather);
    let mut hint = use_signal(|| settings.stock_key_hint.clone());
    let mut key = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut note = use_signal(|| None::<Result<(), String>>);
    let send = use_callback(move |body: SaveWidgetSettings| {
        let host = host.clone();
        busy.set(true);
        spawn(async move {
            match host.put::<_, WidgetSettings>(PATH, &body).await {
                Ok(saved) => {
                    weather.set(saved.weather);
                    hint.set(saved.stock_key_hint);
                    key.set(String::new());
                    note.set(Some(Ok(())));
                }
                Err(err) => note.set(Some(Err(host_error(&err)))),
            }
            busy.set(false);
        });
    });
    rsx! {
        p { class: "text-sm text-muted-foreground", {t("settings.widgets.description")} }
        form {
            class: "flex flex-col gap-4",
            onsubmit: move |e: FormEvent| {
                e.prevent_default();
                send.call(save_body(weather(), &key(), false));
            },
            label { class: "flex items-start gap-2 text-sm",
                input {
                    r#type: "checkbox",
                    class: "mt-1",
                    checked: weather(),
                    onchange: move |e| weather.set(e.checked()),
                }
                span { class: "flex flex-col",
                    span { class: "font-medium", {t("settings.widgets.weather")} }
                    span { class: "text-xs text-muted-foreground", {t("settings.widgets.weatherHint")} }
                }
            }
            label { r#for: "widgets-stock-key", class: "flex flex-col gap-1 text-sm",
                span { class: "font-medium", {t("settings.widgets.stockKey")} }
                span { class: "text-xs text-muted-foreground",
                    match hint() {
                        Some(end) => tf("settings.widgets.stockKeySaved", &[("end", &end)]),
                        None => t("settings.widgets.stockKeyHint"),
                    }
                }
                input {
                    id: "widgets-stock-key",
                    r#type: "password",
                    class: INPUT,
                    autocomplete: "off",
                    value: "{key}",
                    oninput: move |e| key.set(e.value()),
                }
            }
            div { class: "flex items-center gap-2",
                button { r#type: "submit", class: PRIMARY, disabled: busy(), {t("common.save")} }
                if hint().is_some() {
                    button {
                        r#type: "button",
                        class: "text-sm text-muted-foreground underline",
                        disabled: busy(),
                        onclick: move |_| send.call(save_body(weather(), "", true)),
                        {t("settings.widgets.removeKey")}
                    }
                }
            }
            match note() {
                Some(Ok(())) => rsx! { p { role: "status", class: "text-sm text-muted-foreground", {t("settings.widgets.saved")} } },
                Some(Err(why)) => rsx! { Failure { text: Some(why) } },
                None => rsx! {},
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_sends_the_key_only_when_typed_or_removed() {
        assert_eq!(save_body(true, "  ", false).stock_api_key, None);
        assert_eq!(
            save_body(false, " ABC123 ", false).stock_api_key.as_deref(),
            Some("ABC123")
        );
        assert_eq!(
            save_body(true, "ABC", true).stock_api_key.as_deref(),
            Some("")
        );
        assert!(save_body(true, "", false).weather);
    }
}
