//! Settings: local models through Ollama (Issue #476). Shows where Ollama
//! is, whether it answers and which models are pulled, and lets the user
//! point at another address.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{OllamaStatus, UpdateOllamaRequest};

use super::{Failure, GHOST, INPUT};
use crate::host::use_host;
use crate::i18n::{t, tf, tn};
use crate::messages::host_error;

// i18n: not translatable (API path)
const PATH: &str = "/api/settings/ollama";

/// A row for Ollama, in the providers list.
#[component]
pub fn OllamaRow() -> Element {
    let host = use_host();
    let mut status = use_signal(|| None::<Result<OllamaStatus, String>>);
    let mut address = use_signal(String::new);
    let mut busy = use_signal(|| true);
    let reader = host.clone();
    let _read = use_resource(move || {
        let host = reader.clone();
        async move {
            let found = host.get::<OllamaStatus>(PATH).await;
            if let Ok(found) = &found {
                address.set(found.base_url.clone());
            }
            status.set(Some(found.map_err(|e| host_error(&e))));
            busy.set(false);
        }
    });
    let check = move |_| {
        let host = host.clone();
        let body = UpdateOllamaRequest {
            base_url: address(),
        };
        busy.set(true);
        spawn(async move {
            let found = host.put::<_, OllamaStatus>(PATH, &body).await;
            if let Ok(found) = &found {
                address.set(found.base_url.clone());
            }
            status.set(Some(found.map_err(|e| host_error(&e))));
            busy.set(false);
        });
    };
    rsx! {
        li {
            aria_label: t("settings.ollama.name"),
            "data-provider": "ollama",
            class: "-mx-2 flex flex-col gap-3 rounded px-2 py-3",
            div { class: "flex flex-wrap items-center gap-x-3 gap-y-2",
                Icon { icon: IconType::Server, class: "size-5 shrink-0" }
                div { class: "min-w-0 flex-1",
                    span { class: "font-medium", {t("settings.ollama.name")} }
                    p { class: "text-sm text-muted-foreground", {t("settings.ollama.description")} }
                }
            }
            form {
                class: "flex flex-wrap items-center gap-2",
                onsubmit: check,
                label { class: "sr-only", r#for: "ollama-address", {t("settings.ollama.address")} }
                input {
                    id: "ollama-address",
                    class: "{INPUT} min-w-0 flex-1",
                    r#type: "url",
                    value: "{address}",
                    oninput: move |e| address.set(e.value()),
                }
                button { class: GHOST, r#type: "submit", disabled: busy(), {t("settings.ollama.check")} }
            }
            match status() {
                None => rsx! { p { class: "text-sm text-muted-foreground", {t("common.loading")} } },
                Some(Err(e)) => rsx! { Failure { text: Some(e) } },
                Some(Ok(found)) => rsx! { OllamaState { status: found } },
            }
        }
    }
}

#[component]
fn OllamaState(status: OllamaStatus) -> Element {
    if !status.reachable {
        return rsx! {
            p { role: "status", "data-ollama": "unreachable", class: "text-sm text-destructive",
                {tf("settings.ollama.unreachable", &[("address", &status.base_url)])}
            }
        };
    }
    if status.models.is_empty() {
        return rsx! {
            p { role: "status", "data-ollama": "empty", class: "text-sm text-muted-foreground",
                {t("settings.ollama.noModels")}
            }
        };
    }
    let count = status.models.len();
    rsx! {
        div { role: "status", "data-ollama": "ready", class: "flex flex-col gap-1 text-sm",
            p { class: "text-muted-foreground", {tn("settings.ollama.models", count as i64, &[])} }
            ul { class: "flex flex-wrap gap-1",
                for model in status.models {
                    li { key: "{model}", class: "rounded-md bg-secondary px-1.5 py-0.5 font-mono text-xs", "{model}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(status: OllamaStatus) -> String {
        let mut dom = VirtualDom::new_with_props(
            move |status: OllamaStatus| {
                crate::capabilities::use_platform_provider();
                crate::i18n::use_language_provider();
                rsx! { OllamaState { status } }
            },
            status,
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn ollama_shows_its_models_or_why_it_has_none() {
        let ready = render(OllamaStatus {
            base_url: "http://localhost:11434".into(),
            reachable: true,
            models: vec!["llama3.2:latest".into(), "qwen2.5-coder:7b".into()],
        });
        assert!(ready.contains(r#"data-ollama="ready""#), "{ready}");
        assert!(ready.contains("2 models"), "{ready}");
        assert!(ready.contains("qwen2.5-coder:7b"), "{ready}");

        let down = render(OllamaStatus {
            base_url: "http://gpu.lan:11434".into(),
            reachable: false,
            models: vec![],
        });
        assert!(down.contains(r#"data-ollama="unreachable""#), "{down}");
        assert!(down.contains("http://gpu.lan:11434"), "{down}");

        let empty = render(OllamaStatus {
            base_url: "http://localhost:11434".into(),
            reachable: true,
            models: vec![],
        });
        assert!(empty.contains(r#"data-ollama="empty""#), "{empty}");
    }
}
