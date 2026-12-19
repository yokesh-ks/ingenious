//! Settings → Local API (Issue #479): keys that let scripts and other apps
//! use the host's OpenAI-compatible API, each with scopes and a rate limit.
//! A new key is shown once; only its first characters are kept to show.

use dioxus::prelude::*;
use protocol::types::{ApiKey, ApiKeyScope, CreateApiKeyRequest, CreatedApiKey};

use super::{DANGER, Failure, GHOST, INPUT, OUTLINE, PRIMARY};
use crate::host::use_host;
use crate::i18n::{relative, t, tf};
use crate::messages::host_error;
use crate::shell::encode;
use crate::views::copy_button::CopyButton;

// i18n: not translatable (API path)
const PATH: &str = "/api/settings/api-keys";
const DEFAULT_RATE: u32 = 60;
const SCOPES: [(ApiKeyScope, &str); 3] = [
    (ApiKeyScope::Chat, "settings.localApi.scopeChat"),
    (ApiKeyScope::Models, "settings.localApi.scopeModels"),
    (ApiKeyScope::Mcp, "settings.localApi.scopeMcp"),
];

/// Where clients point their OpenAI base URL.
pub fn api_base(host_base: &str) -> String {
    format!("{}/v1", host_base.trim_end_matches('/'))
}

/// Where MCP clients connect over Streamable HTTP (#481).
pub fn mcp_url(host_base: &str) -> String {
    format!("{}/mcp", host_base.trim_end_matches('/'))
}

fn scope_label(scope: ApiKeyScope) -> String {
    let key = SCOPES
        .iter()
        .find(|(s, _)| *s == scope)
        .map(|(_, k)| *k)
        .unwrap_or_default();
    t(key)
}

#[component]
pub fn LocalApiSection() -> Element {
    let host = use_host();
    let base = api_base(host.base());
    let mcp = mcp_url(host.base());
    let mut keys = use_signal(|| None::<Result<Vec<ApiKey>, String>>);
    let mut shown = use_signal(|| None::<CreatedApiKey>);
    let reader = host.clone();
    let _read = use_resource(move || {
        let host = reader.clone();
        async move {
            let found = host.get::<Vec<ApiKey>>(PATH).await;
            keys.set(Some(found.map_err(|e| host_error(&e))));
        }
    });
    rsx! {
        section { class: "flex flex-col gap-6",
            div { class: "flex flex-col gap-1 text-sm",
                p { class: "text-muted-foreground", {t("settings.localApi.intro")} }
                div { class: "flex flex-wrap items-center gap-2",
                    span { class: "text-muted-foreground", {t("settings.localApi.baseUrl")} }
                    code { "data-api-base": "", class: "rounded bg-muted px-1.5 py-0.5 font-mono text-xs", "{base}" }
                    CopyButton { text: base.clone() }
                }
                div { class: "flex flex-wrap items-center gap-2",
                    span { class: "text-muted-foreground", {t("settings.localApi.mcpUrl")} }
                    code { "data-mcp-url": "", class: "rounded bg-muted px-1.5 py-0.5 font-mono text-xs", "{mcp}" }
                    CopyButton { text: mcp.clone() }
                }
            }
            NewKeyForm {
                oncreated: move |created: CreatedApiKey| {
                    if let Some(Ok(list)) = keys.write().as_mut() {
                        list.insert(0, created.record.clone());
                    }
                    shown.set(Some(created));
                },
            }
            if let Some(created) = shown() {
                NewKeyShown { created, ondone: move |_| shown.set(None) }
            }
            match keys() {
                None => rsx! { p { class: "text-sm text-muted-foreground", {t("common.loading")} } },
                Some(Err(e)) => rsx! { Failure { text: Some(e) } },
                Some(Ok(list)) => rsx! {
                    KeyList {
                        keys: list,
                        onrevoked: move |id: String| {
                            if let Some(Ok(list)) = keys.write().as_mut() {
                                list.retain(|k| k.id != id);
                            }
                            if shown().is_some_and(|s| s.record.id == id) {
                                shown.set(None);
                            }
                        },
                    }
                },
            }
            super::api_playground::Playground { fresh_key: shown().map(|s| s.key) }
        }
    }
}

#[component]
fn NewKeyForm(oncreated: EventHandler<CreatedApiKey>) -> Element {
    let host = use_host();
    let mut name = use_signal(String::new);
    let mut chat = use_signal(|| true);
    let mut models = use_signal(|| true);
    let mut mcp = use_signal(|| false);
    let mut rate = use_signal(|| DEFAULT_RATE.to_string());
    let mut busy = use_signal(|| false);
    let mut failure = use_signal(|| None::<String>);
    let submit = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let mut scopes = Vec::new();
        if chat() {
            scopes.push(ApiKeyScope::Chat);
        }
        if models() {
            scopes.push(ApiKeyScope::Models);
        }
        if mcp() {
            scopes.push(ApiKeyScope::Mcp);
        }
        let body = CreateApiKeyRequest {
            name: name().trim().to_string(),
            scopes,
            rate_limit_per_minute: rate().trim().parse().unwrap_or(0),
        };
        busy.set(true);
        failure.set(None);
        spawn(async move {
            match host.post::<_, CreatedApiKey>(PATH, &body).await {
                Ok(created) => {
                    name.set(String::new());
                    oncreated.call(created);
                }
                Err(e) => failure.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let ready = !name().trim().is_empty() && (chat() || models() || mcp()) && !busy();
    rsx! {
        form {
            aria_label: t("settings.localApi.newKey"),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            onsubmit: submit,
            h3 { class: "text-sm font-medium", {t("settings.localApi.newKey")} }
            div { class: "flex flex-wrap gap-3",
                label { class: "flex min-w-48 flex-1 flex-col gap-1 text-sm",
                    {t("settings.localApi.name")}
                    input {
                        class: INPUT,
                        value: "{name}",
                        placeholder: t("settings.localApi.namePlaceholder"),
                        oninput: move |e| name.set(e.value()),
                    }
                }
                label { class: "flex w-40 flex-col gap-1 text-sm",
                    {t("settings.localApi.rateLimit")}
                    input {
                        class: INPUT,
                        r#type: "number",
                        min: "1",
                        max: "10000",
                        value: "{rate}",
                        oninput: move |e| rate.set(e.value()),
                    }
                }
            }
            fieldset { class: "flex flex-wrap gap-4 text-sm",
                legend { class: "sr-only", {t("settings.localApi.scopes")} }
                label { class: "flex items-center gap-2",
                    input { r#type: "checkbox", checked: chat(), onchange: move |e| chat.set(e.checked()) }
                    {t("settings.localApi.scopeChat")}
                }
                label { class: "flex items-center gap-2",
                    input { r#type: "checkbox", checked: models(), onchange: move |e| models.set(e.checked()) }
                    {t("settings.localApi.scopeModels")}
                }
                label { class: "flex items-center gap-2",
                    input { r#type: "checkbox", checked: mcp(), onchange: move |e| mcp.set(e.checked()) }
                    {t("settings.localApi.scopeMcp")}
                }
            }
            if let Some(e) = failure() {
                Failure { text: Some(e) }
            }
            div { class: "flex justify-end",
                button { class: PRIMARY, r#type: "submit", disabled: !ready, {t("settings.localApi.create")} }
            }
        }
    }
}

/// The new key, shown this once.
#[component]
fn NewKeyShown(created: CreatedApiKey, ondone: EventHandler<()>) -> Element {
    rsx! {
        div { role: "status", "data-new-key": "", class: "flex flex-col gap-2 rounded-lg border border-primary/40 bg-primary/5 p-4 text-sm",
            p { class: "font-medium", {tf("settings.localApi.copyNow", &[("name", &created.record.name)])} }
            div { class: "flex flex-wrap items-center gap-2",
                code { class: "break-all rounded bg-muted px-1.5 py-0.5 font-mono text-xs", "{created.key}" }
                CopyButton { text: created.key.clone() }
            }
            div { class: "flex justify-end",
                button { class: GHOST, r#type: "button", onclick: move |_| ondone.call(()), {t("settings.localApi.done")} }
            }
        }
    }
}

#[component]
fn KeyList(keys: Vec<ApiKey>, onrevoked: EventHandler<String>) -> Element {
    if keys.is_empty() {
        return rsx! { p { class: "text-sm text-muted-foreground", {t("settings.localApi.noKeys")} } };
    }
    rsx! {
        ul { aria_label: t("settings.localApi.keys"), class: "flex flex-col divide-y border-y",
            for key in keys {
                KeyRow { key: "{key.id}", api_key: key, onrevoked }
            }
        }
    }
}

#[component]
fn KeyRow(api_key: ApiKey, onrevoked: EventHandler<String>) -> Element {
    let host = use_host();
    let mut confirming = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut failure = use_signal(|| None::<String>);
    let scopes: Vec<String> = api_key.scopes.iter().map(|s| scope_label(*s)).collect();
    let scopes = scopes.join(", ");
    let used = match api_key.last_used_at {
        Some(at) => tf("settings.localApi.lastUsed", &[("when", &relative(at))]),
        None => t("settings.localApi.neverUsed"),
    };
    let rate = tf(
        "settings.localApi.perMinute",
        &[("count", &api_key.rate_limit_per_minute.to_string())],
    );
    let id = api_key.id.clone();
    let revoke = move |_| {
        let host = host.clone();
        let id = id.clone();
        busy.set(true);
        failure.set(None);
        spawn(async move {
            match host.delete(&format!("{PATH}/{}", encode(&id))).await {
                Ok(()) => onrevoked.call(id),
                Err(e) => failure.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    rsx! {
        li { "data-api-key": "{api_key.id}", class: "flex flex-col gap-1 py-3 text-sm",
            div { class: "flex flex-wrap items-center gap-x-3 gap-y-2",
                div { class: "min-w-0 flex-1",
                    div { class: "flex flex-wrap items-center gap-2",
                        span { class: "font-medium", "{api_key.name}" }
                        code { class: "font-mono text-xs text-muted-foreground", "{api_key.prefix}…" }
                    }
                    p { class: "text-muted-foreground", "{scopes} · {rate} · {used}" }
                }
                if confirming() {
                    button { class: OUTLINE, r#type: "button", onclick: move |_| confirming.set(false), {t("common.cancel")} }
                    button { class: DANGER, r#type: "button", disabled: busy(), onclick: revoke, {t("settings.localApi.confirmRevoke")} }
                } else {
                    button { class: GHOST, r#type: "button", onclick: move |_| confirming.set(true), {t("settings.localApi.revoke")} }
                }
            }
            if let Some(e) = failure() {
                Failure { text: Some(e) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(keys: Vec<ApiKey>) -> String {
        let mut dom = VirtualDom::new_with_props(
            move |keys: Vec<ApiKey>| {
                crate::capabilities::use_platform_provider();
                crate::i18n::use_language_provider();
                use_context_provider(crate::host::offline_host);
                rsx! { KeyList { keys, onrevoked: |_| {} } }
            },
            keys,
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_key_shows_its_prefix_scopes_and_limit_but_never_itself() {
        let html = render(vec![ApiKey {
            id: "k1".into(),
            name: "Editor plugin".into(),
            prefix: "ing_ab12".into(),
            scopes: vec![ApiKeyScope::Chat],
            rate_limit_per_minute: 30,
            created_at: 0,
            last_used_at: None,
        }]);
        assert!(html.contains("Editor plugin"), "{html}");
        assert!(html.contains("ing_ab12…"), "{html}");
        assert!(html.contains("Chat"), "{html}");
        assert!(html.contains("30 a minute"), "{html}");
        assert!(html.contains("Never used"), "{html}");
        assert!(render(vec![]).contains("No keys yet"));
    }

    #[test]
    fn mcp_clients_point_at_the_mcp_path() {
        assert_eq!(
            mcp_url("http://127.0.0.1:3000/"),
            "http://127.0.0.1:3000/mcp"
        );
    }

    #[test]
    fn clients_point_at_the_v1_path() {
        assert_eq!(
            api_base("http://127.0.0.1:3000/"),
            "http://127.0.0.1:3000/v1"
        );
    }
}
