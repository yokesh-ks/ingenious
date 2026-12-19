//! The Local API playground (Issue #480): pick an endpoint from the host's
//! OpenAPI document, paste a key, send a request and read the answer as
//! the host gave it, error or not.

use dioxus::prelude::*;
use serde_json::Value;

use super::{Failure, INPUT, PRIMARY, SELECT};
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;

// i18n: not translatable (API path)
const SPEC: &str = "/api/openapi.json";

/// One operation the document describes.
#[derive(Clone, Debug, PartialEq)]
pub struct Endpoint {
    pub method: String,
    pub path: String,
    pub summary: String,
    pub scope: Option<String>,
    /// The request body's example, pretty-printed; none for a request
    /// without a body.
    pub example: Option<String>,
}

impl Endpoint {
    fn label(&self) -> String {
        // i18n: not translatable (HTTP method and path)
        format!("{} {}", self.method, self.path)
    }
}

const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

/// Every operation in an OpenAPI document, in its paths' order.
pub fn endpoints(spec: &Value) -> Vec<Endpoint> {
    let Some(paths) = spec.get("paths").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (path, item) in paths {
        for method in METHODS {
            let Some(op) = item.get(method) else { continue };
            let example = op
                .pointer("/requestBody/content/application~1json/example")
                .and_then(|e| serde_json::to_string_pretty(e).ok());
            found.push(Endpoint {
                method: method.to_uppercase(),
                path: path.clone(),
                summary: op
                    .get("summary")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                scope: op
                    .get("x-ingenious-scope")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                example,
            });
        }
    }
    found
}

/// The answer's body, pretty-printed when it is JSON.
pub fn shown_body(body: &str) -> String {
    match serde_json::from_str::<Value>(body) {
        Ok(json) => serde_json::to_string_pretty(&json).unwrap_or_else(|_| body.to_string()),
        Err(_) => body.to_string(),
    }
}

#[derive(Clone, PartialEq)]
struct Answer {
    status: u16,
    body: String,
}

#[component]
pub fn Playground(fresh_key: Option<String>) -> Element {
    let host = use_host();
    let mut spec = use_signal(|| None::<Result<Vec<Endpoint>, String>>);
    let mut picked = use_signal(|| 0usize);
    let mut key = use_signal(String::new);
    let mut body = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut answer = use_signal(|| None::<Result<Answer, String>>);
    let reader = host.clone();
    let _read = use_resource(move || {
        let host = reader.clone();
        async move {
            let found = host.get::<Value>(SPEC).await;
            let found = found.map(|doc| endpoints(&doc)).map_err(|e| host_error(&e));
            if let Ok(list) = &found {
                body.set(
                    list.first()
                        .and_then(|e| e.example.clone())
                        .unwrap_or_default(),
                );
            }
            spec.set(Some(found));
        }
    });
    // A key made just now fills the field, so it can be tried at once.
    use_effect(use_reactive!(|fresh_key| {
        if let Some(fresh) = fresh_key {
            key.set(fresh);
        }
    }));
    let list = match spec() {
        None => return rsx! { p { class: "text-sm text-muted-foreground", {t("common.loading")} } },
        Some(Err(e)) => return rsx! { Failure { text: Some(e) } },
        Some(Ok(list)) => list,
    };
    let current = list.get(picked()).cloned();
    let send = move |e: FormEvent| {
        e.prevent_default();
        let Some(endpoint) = current.clone() else {
            return;
        };
        let host = host.clone();
        let sent = endpoint.example.as_ref().map(|_| body());
        busy.set(true);
        answer.set(None);
        spawn(async move {
            let got = host
                .try_with_key(&endpoint.method, &endpoint.path, key().trim(), sent)
                .await
                .map(|(status, body)| Answer {
                    status,
                    body: shown_body(&body),
                })
                .map_err(|e| host_error(&e));
            answer.set(Some(got));
            busy.set(false);
        });
    };
    let endpoint = list.get(picked()).cloned();
    let has_body = endpoint.as_ref().is_some_and(|e| e.example.is_some());
    let choices = list.clone();
    rsx! {
        form { "data-playground": "", class: "flex flex-col gap-3 rounded-md border p-4", onsubmit: send,
            div { class: "flex flex-col gap-1",
                h3 { class: "text-sm font-medium", {t("settings.localApi.playground.title")} }
                p { class: "text-sm text-muted-foreground", {t("settings.localApi.playground.intro")} }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("settings.localApi.playground.endpoint")}
                select {
                    class: SELECT,
                    onchange: move |e| {
                        let index = e.value().parse().unwrap_or(0);
                        picked.set(index);
                        body.set(choices.get(index).and_then(|c| c.example.clone()).unwrap_or_default());
                        answer.set(None);
                    },
                    for (index , choice) in list.iter().enumerate() {
                        option { key: "{index}", value: "{index}", selected: index == picked(),
                            "{choice.label()}"
                        }
                    }
                }
            }
            if let Some(endpoint) = &endpoint {
                p { class: "flex flex-wrap gap-x-2 text-xs text-muted-foreground",
                    span { "{endpoint.summary}" }
                    if let Some(scope) = &endpoint.scope {
                        span { {tf("settings.localApi.playground.needsScope", &[("scope", scope)])} }
                    }
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("settings.localApi.playground.key")}
                input {
                    class: "{INPUT} font-mono",
                    r#type: "password",
                    autocomplete: "off",
                    placeholder: t("settings.localApi.playground.keyHint"),
                    value: "{key}",
                    oninput: move |e| key.set(e.value()),
                }
            }
            if has_body {
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.localApi.playground.body")}
                    textarea {
                        class: "{INPUT} min-h-32 py-2 font-mono text-xs",
                        spellcheck: false,
                        value: "{body}",
                        oninput: move |e| body.set(e.value()),
                    }
                }
            }
            div {
                button {
                    r#type: "submit",
                    class: PRIMARY,
                    disabled: busy() || key().trim().is_empty() || endpoint.is_none(),
                    if busy() {
                        {t("settings.localApi.playground.sending")}
                    } else {
                        {t("settings.localApi.playground.send")}
                    }
                }
            }
            match answer() {
                None => rsx! {},
                Some(Err(e)) => rsx! { Failure { text: Some(e) } },
                Some(Ok(got)) => rsx! {
                    div { "data-playground-answer": "", class: "flex flex-col gap-1 text-sm",
                        span { class: if got.status < 400 { "font-medium text-green-700 dark:text-green-400" } else { "font-medium text-destructive" },
                            {tf("settings.localApi.playground.status", &[("status", &got.status.to_string())])}
                        }
                        pre { class: "max-h-80 overflow-auto rounded-md bg-muted p-3 font-mono text-xs whitespace-pre-wrap", "{got.body}" }
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn endpoints_come_from_the_document_with_their_scope_and_example() {
        let spec = json!({"paths": {
            "/v1/models": {"get": {"summary": "List the models", "x-ingenious-scope": "models"}},
            "/v1/chat/completions": {"post": {
                "summary": "Chat",
                "x-ingenious-scope": "chat",
                "requestBody": {"content": {"application/json": {"example": {"model": "m"}}}}
            }}
        }});
        let found = endpoints(&spec);
        assert_eq!(found.len(), 2);
        let models = found.iter().find(|e| e.path == "/v1/models").unwrap();
        assert_eq!(models.method, "GET");
        assert_eq!(models.scope.as_deref(), Some("models"));
        assert_eq!(models.example, None);
        let chat = found
            .iter()
            .find(|e| e.path == "/v1/chat/completions")
            .unwrap();
        assert_eq!(chat.method, "POST");
        assert_eq!(chat.example.as_deref(), Some("{\n  \"model\": \"m\"\n}"));
    }

    #[test]
    fn a_document_without_paths_lists_nothing() {
        assert!(endpoints(&json!({})).is_empty());
    }

    #[test]
    fn json_answers_are_pretty_printed_and_the_rest_kept() {
        assert_eq!(shown_body("{\"a\":1}"), "{\n  \"a\": 1\n}");
        assert_eq!(shown_body("data: x\n\n"), "data: x\n\n");
    }
}
