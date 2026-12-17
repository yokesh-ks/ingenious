//! Model providers, connected ones first, each opened beside the list on a
//! wide screen or in place of it on a narrow one.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    AddCustomProviderRequest, ApiProtocol, FetchCustomModelsRequest, FetchModelsRequest, KeySource,
    ProviderKeyStatus, ProviderKeyTest, ProviderModel, SetProviderCustomizationRequest,
    SetProviderKeyRequest,
};

use super::details::ModelDetailsEditor;
use super::logos::logo;
use super::{Failure, GHOST, INPUT, OUTLINE, PRIMARY, SELECT};
use crate::host::use_host;
use crate::i18n::{t, tf, tn};
use crate::messages::host_error;
use crate::shell::encode;
use crate::views::modal::Modal;

/// Where to get an API key for each built-in provider, by provider id.
pub fn key_page(provider: &str) -> Option<&'static str> {
    Some(match provider {
        "anthropic" => "https://platform.claude.com/settings/keys",
        "deepseek" => "https://platform.deepseek.com/api_keys",
        "google" => "https://aistudio.google.com/apikey",
        "nvidia" => "https://build.nvidia.com/settings/api-keys",
        "openai" => "https://platform.openai.com/api-keys",
        "openrouter" => "https://openrouter.ai/settings/keys",
        "vercel" => "https://vercel.com/docs/ai-gateway/authentication-and-byok",
        _ => return None,
    })
}

const PROTOCOLS: [(ApiProtocol, &str, &str); 3] = [
    (
        ApiProtocol::OpenaiChat,
        "openai_chat",
        "settings.protocol.openaiChatCompletions",
    ),
    (
        ApiProtocol::OpenaiResponses,
        "openai_responses",
        "settings.protocol.openaiResponses",
    ),
    (
        ApiProtocol::AnthropicMessages,
        "anthropic_messages",
        "settings.protocol.anthropicMessages",
    ),
];

/// The look of a model row already in the list, and of one to tick.
const ADDED: &str = "text-muted-foreground";
const ADDABLE: &str = "cursor-pointer hover:bg-muted/50";

const PANEL_SECTION: &str = "flex flex-col gap-4 py-6";
const PANEL_FOOTER: &str = "flex justify-end gap-2 border-t pt-6";

/// What is being configured.
#[derive(Clone, PartialEq)]
enum Panel {
    Provider(Box<ProviderKeyStatus>),
    Custom,
}

/// Where the add-model sheet asks for the models a provider serves.
#[derive(Clone, PartialEq)]
pub enum Fetch {
    Provider {
        id: String,
        form: FetchModelsRequest,
    },
    Custom(FetchCustomModelsRequest),
}

/// A provider's logo in the text colour; a provider the user added gets a
/// generic mark.
#[component]
pub fn ProviderLogo(provider: String) -> Element {
    match logo(&provider) {
        None => rsx! { Icon { icon: IconType::Sparkles, class: "size-5 shrink-0" } },
        Some(paths) => rsx! {
            svg {
                xmlns: "http://www.w3.org/2000/svg",
                "aria-hidden": "true",
                "data-provider-logo": "{provider}",
                view_box: "0 0 24 24",
                fill: "currentColor",
                class: "size-5 shrink-0",
                for path in paths {
                    path {
                        d: path.d,
                        "fill-rule": path.fill_rule,
                        "clip-rule": path.clip_rule,
                        opacity: path.opacity,
                    }
                }
            }
        },
    }
}

#[component]
pub fn ProviderKeys() -> Element {
    let host = use_host();
    let mut providers = use_signal(|| None::<Result<Vec<ProviderKeyStatus>, String>>);
    let mut panel = use_signal(|| None::<Panel>);
    let mut saves = use_signal(|| 0u32);
    let _read = use_resource(move || {
        let host = host.clone();
        async move {
            let found = host
                .get::<Vec<ProviderKeyStatus>>("/api/settings/providers")
                .await;
            providers.set(Some(found.map_err(|e| host_error(&e))));
        }
    });
    let mut update = move |status: ProviderKeyStatus| {
        if let Some(Ok(list)) = providers.write().as_mut() {
            for p in list.iter_mut().filter(|p| p.provider == status.provider) {
                *p = status.clone();
            }
        }
    };
    let editing = match panel() {
        Some(Panel::Provider(p)) => Some(p.provider),
        _ => None,
    };
    let list = providers();
    let (connected, available): (Vec<_>, Vec<_>) = match &list {
        Some(Ok(all)) => all.iter().cloned().partition(|p| p.source.is_some()),
        _ => (vec![], vec![]),
    };
    let row = |status: ProviderKeyStatus| {
        let editing = editing.clone();
        let also = editing.clone();
        let selected = editing.as_deref() == Some(status.provider.as_str());
        let key = format!(
            "{}:{:?}:{:?}:{}",
            status.provider,
            status.source,
            status.hint,
            saves()
        );
        let open = status.clone();
        rsx! {
            ProviderRow {
                key: "{key}",
                status,
                selected,
                onenter: move |_| panel.set(Some(Panel::Provider(Box::new(open.clone())))),
                onchanged: move |status: ProviderKeyStatus| {
                    if editing.as_deref() == Some(status.provider.as_str()) {
                        panel.set(None);
                    }
                    update(status);
                },
                onremoved: move |id: String| {
                    if let Some(Ok(list)) = providers.write().as_mut() {
                        list.retain(|p| p.provider != id);
                    }
                    if also.as_deref() == Some(id.as_str()) {
                        panel.set(None);
                    }
                },
            }
        }
    };
    let connected: Vec<Element> = connected.into_iter().map(row).collect();
    let available: Vec<Element> = available.into_iter().map(row).collect();
    let list_class = if panel().is_some() { "hidden" } else { "flex" };
    rsx! {
        section {
            aria_label: t("settings.providerKeys.modelProviders"),
            class: "@container/providers flex min-h-0 flex-1 flex-col",
            div { class: "flex min-h-0 flex-1 flex-col @2xl/providers:flex-row",
                div { class: "min-h-0 min-w-0 flex-1 flex-col gap-6 @2xl/providers:flex @2xl/providers:overflow-y-auto {list_class}",
                    match &list {
                        None => rsx! { p { class: "text-sm text-muted-foreground", {t("common.loading")} } },
                        Some(Err(e)) => rsx! { Failure { text: Some(e.clone()) } },
                        Some(Ok(_)) => rsx! {
                            ProviderGroup { title: t("settings.providerKeys.connectedProviders"),
                                if connected.is_empty() {
                                    li { class: "py-3 text-sm text-muted-foreground",
                                        {t("settings.providerKeys.noConnectedProviders")}
                                    }
                                }
                                {connected.iter().cloned()}
                            }
                            ProviderGroup { title: t("settings.providerKeys.popularProviders"),
                                {available.iter().cloned()}
                                CustomRow {
                                    selected: panel() == Some(Panel::Custom),
                                    onopen: move |_| panel.set(Some(Panel::Custom)),
                                }
                            }
                            ProviderGroup { title: t("settings.providerKeys.localModels"),
                                super::ollama::OllamaRow {}
                            }
                        },
                    }
                }
                if let Some(open) = panel() {
                    div { class: "min-h-0 min-w-0 @2xl/providers:ml-6 @2xl/providers:flex-[1.4] @2xl/providers:overflow-y-auto @2xl/providers:border-l @2xl/providers:pl-6",
                        match open {
                            Panel::Custom => rsx! {
                                CustomProviderPanel {
                                    onclose: move |_| panel.set(None),
                                    onadded: move |status: ProviderKeyStatus| {
                                        if let Some(Ok(list)) = providers.write().as_mut() {
                                            list.push(status);
                                        }
                                        panel.set(None);
                                    },
                                }
                            },
                            Panel::Provider(provider) => rsx! {
                                ProviderKeyPanel {
                                    key: "{provider.provider}",
                                    provider: *provider,
                                    onclose: move |_| panel.set(None),
                                    onsaved: move |status: ProviderKeyStatus| {
                                        update(status);
                                        *saves.write() += 1;
                                        panel.set(None);
                                    },
                                }
                            },
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ProviderGroup(#[props(into)] title: String, children: Element) -> Element {
    rsx! {
        div { class: "flex flex-col gap-1",
            h3 { class: "text-sm font-medium text-muted-foreground", "{title}" }
            ul { aria_label: "{title}", class: "flex flex-col divide-y border-b", {children} }
        }
    }
}

#[component]
fn CustomRow(selected: bool, onopen: EventHandler<()>) -> Element {
    let shade = if selected { "bg-muted" } else { "" };
    rsx! {
        li {
            aria_label: t("settings.providerKeys.customProvider"),
            aria_current: selected.then_some("true"),
            class: "-mx-2 rounded px-2 py-3 {shade}",
            div { class: "flex flex-wrap items-center gap-x-3 gap-y-2",
                ProviderLogo { provider: "custom" }
                div { class: "min-w-0 flex-1",
                    div { class: "flex flex-wrap items-center gap-2",
                        span { class: "font-medium", {t("settings.providerKeys.customProvider")} }
                        Badge { {t("settings.providerKeys.custom")} }
                    }
                    p { class: "text-sm text-muted-foreground", {t("settings.providerKeys.addACustomProviderBy")} }
                }
                button {
                    class: GHOST,
                    aria_label: t("settings.providerKeys.connectACustomProvider"),
                    onclick: move |_| onopen.call(()),
                    Icon { icon: IconType::Plus, class: "size-4" }
                    {t("settings.providerKeys.connect")}
                }
            }
        }
    }
}

#[component]
fn Badge(children: Element) -> Element {
    rsx! {
        span { class: "rounded-md bg-secondary px-1.5 py-0.5 text-xs text-secondary-foreground", {children} }
    }
}

/// Green once a key is saved or passes a test, red when a test fails, and
/// grey for a key from the environment that has not been tested.
#[component]
fn KeyDot(valid: Option<bool>) -> Element {
    let (label, colour) = match valid {
        None => (
            "settings.providerKeys.keyNotTested",
            "bg-muted-foreground/50",
        ),
        Some(true) => ("settings.providerKeys.keyValid", "bg-green-500"),
        Some(false) => ("settings.providerKeys.keyNotValid", "bg-destructive"),
    };
    rsx! {
        span { role: "img", aria_label: t(label), title: t(label), class: "size-2.5 shrink-0 rounded-full {colour}" }
    }
}

#[component]
fn ProviderRow(
    status: ProviderKeyStatus,
    selected: bool,
    onenter: EventHandler<()>,
    onchanged: EventHandler<ProviderKeyStatus>,
    onremoved: EventHandler<String>,
) -> Element {
    let host = use_host();
    let mut busy = use_signal(|| false);
    let mut failure = use_signal(|| None::<String>);
    let mut tested = use_signal(|| None::<ProviderKeyTest>);
    let mut valid = use_signal(|| status.key_valid);
    let id = status.provider.clone();
    let test = {
        let host = host.clone();
        let id = id.clone();
        move |_| {
            let host = host.clone();
            let path = format!("/api/settings/providers/{}/key/test", encode(&id));
            busy.set(true);
            failure.set(None);
            tested.set(None);
            spawn(async move {
                match host.post_for::<ProviderKeyTest>(&path).await {
                    Ok(result) => {
                        valid.set(Some(result.ok));
                        tested.set(Some(result));
                    }
                    Err(e) => failure.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let disconnect = {
        let custom = status.custom;
        move |_| {
            let host = host.clone();
            let id = id.clone();
            busy.set(true);
            failure.set(None);
            spawn(async move {
                let done = if custom {
                    host.delete(&format!("/api/settings/custom-providers/{}", encode(&id)))
                        .await
                        .map(|()| onremoved.call(id.clone()))
                } else {
                    host.delete_json::<ProviderKeyStatus>(&format!(
                        "/api/settings/providers/{}/key",
                        encode(&id)
                    ))
                    .await
                    .map(|s| onchanged.call(s))
                };
                if let Err(e) = done {
                    failure.set(Some(host_error(&e)));
                }
                busy.set(false);
            });
        }
    };
    let hint = status.hint.clone().unwrap_or_else(|| "…".into());
    let shade = if selected { "bg-muted" } else { "" };
    let name = status.name.clone();
    rsx! {
        li {
            aria_label: "{status.name}",
            aria_current: selected.then_some("true"),
            class: "-mx-2 flex flex-col gap-1 rounded px-2 py-3 {shade}",
            div { class: "flex flex-wrap items-center gap-x-3 gap-y-2",
                ProviderLogo { provider: status.provider.clone() }
                div { class: "min-w-0 flex-1",
                    div { class: "flex flex-wrap items-center gap-2",
                        span { class: "font-medium", "{status.name}" }
                        if status.source.is_some() {
                            KeyDot { valid: valid() }
                        }
                        if status.custom {
                            Badge { {t("settings.providerKeys.custom")} }
                        }
                        if status.source == Some(KeySource::Environment) {
                            Badge { {t("settings.providerKeys.environment")} }
                        }
                    }
                    p { class: "text-sm text-muted-foreground",
                        if status.source == Some(KeySource::Environment) {
                            {tf("settings.providerKeys.using", &[("env", &status.env_var), ("hint", &hint)])}
                        } else if status.source.is_none() {
                            "{status.description}"
                        }
                    }
                }
                div { class: "flex flex-wrap items-center gap-1",
                    if status.source.is_some() {
                        button { class: GHOST, disabled: busy(), onclick: test,
                            if busy() {
                                {t("settings.providerKeys.working")}
                            } else {
                                {t("settings.providerKeys.testKey")}
                            }
                        }
                        button { class: GHOST, disabled: busy(), onclick: move |_| onenter.call(()), {t("common.edit")} }
                        if status.source == Some(KeySource::Settings) {
                            button {
                                class: "{GHOST} text-destructive hover:text-destructive",
                                disabled: busy(),
                                onclick: disconnect,
                                {t("settings.providerKeys.disconnect")}
                            }
                        }
                    } else {
                        button {
                            class: GHOST,
                            aria_label: tf("settings.providerKeys.connect2", &[("name", &status.name)]),
                            onclick: move |_| onenter.call(()),
                            Icon { icon: IconType::Plus, class: "size-4" }
                            {t("settings.providerKeys.connect")}
                        }
                    }
                }
            }
            match tested() {
                Some(ProviderKeyTest { ok: true, .. }) => rsx! {
                    p { role: "status", class: "text-sm text-muted-foreground",
                        {tf("settings.providerKeys.acceptedThisKey", &[("name", &name)])}
                    }
                },
                Some(ProviderKeyTest { ok: false, message }) => rsx! {
                    p { role: "alert", class: "text-sm text-destructive",
                        {message.unwrap_or_else(|| tf("settings.providerKeys.didNotAccept", &[("name", &name)]))}
                    }
                },
                None => rsx! {},
            }
            Failure { text: failure() }
        }
    }
}

#[component]
fn PanelHeader(
    #[props(into)] title: String,
    #[props(into)] description: String,
    onback: EventHandler<()>,
) -> Element {
    rsx! {
        header { class: "flex flex-col items-start gap-3 border-b pb-6",
            button { r#type: "button", class: "{GHOST} -ml-2 @2xl/providers:hidden", onclick: move |_| onback.call(()),
                Icon { icon: IconType::ArrowLeft, class: "size-4" }
                {t("settings.providerPanel.backToProviders")}
            }
            div { class: "flex w-full items-start gap-2",
                div { class: "min-w-0 flex-1",
                    h3 { class: "text-lg font-semibold", "{title}" }
                    p { class: "mt-1 text-sm text-muted-foreground", "{description}" }
                }
                button {
                    r#type: "button",
                    class: "{GHOST} hidden px-2 @2xl/providers:inline-flex",
                    aria_label: t("common.close"),
                    onclick: move |_| onback.call(()),
                    Icon { icon: IconType::X, class: "size-4" }
                }
            }
        }
    }
}

/// The text around a `<link>` in a translated sentence.
pub fn link_parts(text: &str) -> (String, String, String) {
    match (text.find("<link>"), text.find("</link>")) {
        (Some(a), Some(b)) if a < b => (
            text[..a].to_owned(),
            text[a + 6..b].to_owned(),
            text[b + 7..].to_owned(),
        ),
        _ => (text.to_owned(), String::new(), String::new()),
    }
}

/// The customization a form shows, as it is saved.
pub fn customization(
    use_url: bool,
    base_url: &str,
    models: &Option<Vec<ProviderModel>>,
) -> SetProviderCustomizationRequest {
    let base_url = base_url.trim();
    SetProviderCustomizationRequest {
        base_url: (use_url && !base_url.is_empty()).then(|| base_url.to_owned()),
        models: models
            .clone()
            .filter(|m| m.iter().any(|m| !m.id.trim().is_empty())),
        key: None,
    }
}

/// Connects a provider, or changes its key, base URL or model list.
#[component]
pub fn ProviderKeyPanel(
    provider: ProviderKeyStatus,
    onclose: EventHandler<()>,
    onsaved: EventHandler<ProviderKeyStatus>,
) -> Element {
    let host = use_host();
    let mut key = use_signal(String::new);
    let mut use_url = use_signal(|| provider.base_url.is_some());
    let mut base_url = use_signal(|| provider.base_url.clone().unwrap_or_default());
    let mut models = use_signal(|| provider.models.clone());
    let mut busy = use_signal(|| false);
    let mut failure = use_signal(|| None::<String>);
    let typed = !key().trim().is_empty();
    let wanted = customization(use_url(), &base_url(), &models());
    let customized = wanted.base_url != provider.base_url || wanted.models != provider.models;
    let save = {
        let provider = provider.clone();
        let wanted = wanted.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let host = host.clone();
            let provider = provider.clone();
            let mut wanted = wanted.clone();
            let typed_key = key().trim().to_owned();
            busy.set(true);
            failure.set(None);
            spawn(async move {
                let id = encode(&provider.provider);
                let mut status = Ok(provider.clone());
                // A failed key leaves the rest saved; a rejected base URL
                // saves neither.
                if customized {
                    if !typed_key.is_empty() {
                        wanted.key = Some(typed_key.clone());
                    }
                    status = host
                        .put(
                            &format!("/api/settings/providers/{id}/customization"),
                            &wanted,
                        )
                        .await;
                }
                if status.is_ok() && !typed_key.is_empty() {
                    status = host
                        .put(
                            &format!("/api/settings/providers/{id}/key"),
                            &SetProviderKeyRequest { key: typed_key },
                        )
                        .await;
                }
                match status {
                    Ok(status) => onsaved.call(status),
                    Err(e) => {
                        failure.set(Some(host_error(&e)));
                        busy.set(false);
                    }
                }
            });
        }
    };
    let title = if provider.source.is_some() {
        tf(
            "settings.providerKeyPanel.editName",
            &[("name", &provider.name)],
        )
    } else {
        tf(
            "settings.providerKeyPanel.connectName",
            &[("name", &provider.name)],
        )
    };
    let can_save = !busy()
        && if provider.source.is_some() {
            typed || customized
        } else {
            typed
        };
    let fetch = Fetch::Provider {
        id: provider.provider.clone(),
        form: FetchModelsRequest {
            base_url: wanted.base_url.clone(),
            key: typed.then(|| key().trim().to_owned()),
        },
    };
    rsx! {
        form { "data-provider-config": "true", class: "flex flex-col", onsubmit: save,
            PanelHeader {
                title,
                description: t("settings.providerKeyPanel.thisKeyIsEncryptedStored"),
                onback: move |_| onclose.call(()),
            }
            div { class: "flex flex-col divide-y",
                div { class: PANEL_SECTION,
                    KeyField { provider: provider.clone(), value: key(), onchange: move |v| key.set(v) }
                }
                div { class: PANEL_SECTION,
                    label { class: "flex items-center gap-2 text-sm",
                        input {
                            r#type: "checkbox",
                            class: "size-4 accent-primary",
                            checked: use_url(),
                            onchange: move |e| use_url.set(e.checked()),
                        }
                        {t("settings.providerKeyPanel.useCustomBaseUrl")}
                    }
                    p { class: "break-all text-sm text-muted-foreground",
                        {tf("settings.providerKeyPanel.default", &[("default_base_url", &provider.default_base_url)])}
                    }
                    if use_url() {
                        input {
                            class: INPUT,
                            r#type: "url",
                            aria_label: t("settings.providerKeyPanel.baseUrl"),
                            value: "{base_url}",
                            oninput: move |e| base_url.set(e.value()),
                        }
                    }
                }
                div { class: PANEL_SECTION,
                    ModelList {
                        models: models(),
                        defaults: Some(provider.default_models.clone()),
                        edit_details: provider.custom,
                        fetch,
                        onchange: move |m| models.set(m),
                    }
                }
            }
            Failure { text: failure() }
            footer { class: PANEL_FOOTER,
                button { r#type: "button", class: OUTLINE, onclick: move |_| onclose.call(()), {t("common.cancel")} }
                button { r#type: "submit", class: PRIMARY, disabled: !can_save,
                    if provider.source.is_some() {
                        {t("common.save")}
                    } else {
                        {t("settings.providerKeyPanel.connect")}
                    }
                }
            }
        }
    }
}

/// The API key, saying whether the provider's environment variable was
/// found.
#[component]
fn KeyField(provider: ProviderKeyStatus, value: String, onchange: EventHandler<String>) -> Element {
    let env = provider.env_var.clone();
    let from_env = provider.source == Some(KeySource::Environment);
    let placeholder = if from_env {
        tf(
            "settings.providerKeyPanel.leaveBlankToUse",
            &[("env", &env)],
        )
    } else if provider.source.is_some() {
        t("settings.providerKeyPanel.enterANewKey")
    } else {
        t("settings.providerKeyPanel.pasteYourApiKey")
    };
    let get_key = key_page(&provider.provider).map(|page| {
        let (before, link, after) = link_parts(&tf(
            "settings.providerKeyPanel.getYourKey",
            &[("provider", &provider.name)],
        ));
        (page, before, link, after)
    });
    rsx! {
        div { class: "flex flex-col gap-1",
            label { r#for: "provider-key", class: "text-sm",
                {tf("settings.providerKeyPanel.apiKey", &[("name", &provider.name)])}
            }
            input {
                id: "provider-key",
                class: INPUT,
                r#type: "password",
                autocomplete: "off",
                placeholder,
                value: "{value}",
                oninput: move |e| onchange.call(e.value()),
            }
            if let Some((page, before, link, after)) = get_key {
                p { class: "text-sm text-muted-foreground",
                    "{before}"
                    a { href: page, target: "_blank", rel: "noreferrer", class: "underline", "{link}" }
                    "{after}"
                }
            }
            if from_env {
                p { class: "text-sm text-muted-foreground", {tf("settings.providerKeyPanel.detected", &[("env", &env)])} }
            }
            if provider.source.is_none() && !env.is_empty() {
                p { class: "text-sm text-amber-700 dark:text-amber-500",
                    {tf("settings.providerKeyPanel.envVarNotDetectedEnter", &[("env", &env)])}
                }
            }
        }
    }
}

/// Adds an API by its base URL, protocol and models.
#[component]
fn CustomProviderPanel(
    onclose: EventHandler<()>,
    onadded: EventHandler<ProviderKeyStatus>,
) -> Element {
    let host = use_host();
    let mut id = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut base_url = use_signal(String::new);
    let mut protocol = use_signal(|| ApiProtocol::OpenaiChat);
    let mut key = use_signal(String::new);
    let mut models = use_signal(|| None::<Vec<ProviderModel>>);
    let mut busy = use_signal(|| false);
    let mut failure = use_signal(|| None::<String>);
    let listed: Vec<ProviderModel> = models()
        .unwrap_or_default()
        .into_iter()
        .filter(|m| !m.id.trim().is_empty())
        .collect();
    let ready = [id(), name(), base_url(), key()]
        .iter()
        .all(|v| !v.trim().is_empty())
        && !listed.is_empty();
    let create = {
        let listed = listed.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let host = host.clone();
            let body = AddCustomProviderRequest {
                id: id(),
                name: name(),
                base_url: base_url(),
                protocol: protocol(),
                key: key(),
                models: listed.clone(),
            };
            busy.set(true);
            failure.set(None);
            spawn(async move {
                match host
                    .post::<_, ProviderKeyStatus>("/api/settings/custom-providers", &body)
                    .await
                {
                    Ok(status) => onadded.call(status),
                    Err(e) => {
                        failure.set(Some(host_error(&e)));
                        busy.set(false);
                    }
                }
            });
        }
    };
    let current = PROTOCOLS
        .iter()
        .find(|(p, ..)| *p == protocol())
        .map_or("openai_chat", |(_, v, _)| *v);
    let field = |label: &str, input: Element| {
        rsx! {
            label { class: "flex flex-col gap-1 text-sm", {t(label)} {input} }
        }
    };
    rsx! {
        form { "data-provider-config": "true", class: "flex flex-col", onsubmit: create,
            PanelHeader {
                title: t("settings.customProviderPanel.customProvider"),
                description: t("settings.customProviderPanel.connectARelayASelf"),
                onback: move |_| onclose.call(()),
            }
            div { class: "flex flex-col divide-y",
                div { class: PANEL_SECTION,
                    div { class: "flex flex-col gap-1",
                        {field("settings.customProviderPanel.providerId", rsx! {
                            input { class: INPUT, placeholder: t("settings.customProviderPanel.acmeGateway"), value: "{id}", oninput: move |e| id.set(e.value()) }
                        })}
                        p { class: "text-sm text-muted-foreground", {t("settings.customProviderPanel.lowercaseIdentifierStartingWithA")} }
                    }
                    {field("settings.customProviderPanel.displayName", rsx! {
                        input { class: INPUT, placeholder: t("settings.customProviderPanel.displayName"), value: "{name}", oninput: move |e| name.set(e.value()) }
                    })}
                }
                div { class: PANEL_SECTION,
                    {field("settings.customProviderPanel.baseUrl", rsx! {
                        input { class: INPUT, r#type: "url", placeholder: t("settings.customProviderPanel.httpsGatewayExampleV1"), value: "{base_url}", oninput: move |e| base_url.set(e.value()) }
                    })}
                    {field("settings.customProviderPanel.apiProtocol", rsx! {
                        select {
                            class: "{SELECT} sm:max-w-xs",
                            value: current,
                            onchange: move |e| {
                                if let Some((p, ..)) = PROTOCOLS.iter().find(|(_, v, _)| *v == e.value()) {
                                    protocol.set(*p);
                                }
                            },
                            for (_ , value , label) in PROTOCOLS {
                                option { value, selected: value == current, {t(label)} }
                            }
                        }
                    })}
                    {field("settings.customProviderPanel.apiKey", rsx! {
                        input { class: INPUT, r#type: "password", autocomplete: "off", placeholder: t("settings.customProviderPanel.enterYourApiKey"), value: "{key}", oninput: move |e| key.set(e.value()) }
                    })}
                }
                div { class: PANEL_SECTION,
                    ModelList {
                        models: models(),
                        defaults: None,
                        edit_details: true,
                        fetch: Fetch::Custom(FetchCustomModelsRequest { base_url: base_url(), protocol: protocol(), key: key() }),
                        onchange: move |m| models.set(m),
                    }
                    Failure { text: failure() }
                }
            }
            footer { class: PANEL_FOOTER,
                button { r#type: "button", class: OUTLINE, onclick: move |_| onclose.call(()), {t("common.cancel")} }
                button { r#type: "submit", class: PRIMARY, disabled: busy() || !ready,
                    {t("settings.customProviderPanel.createProvider")}
                }
            }
        }
    }
}

/// The models moved: the one at `index` shifted by `by`.
pub fn moved(models: &[ProviderModel], index: usize, by: isize) -> Vec<ProviderModel> {
    let mut next = models.to_vec();
    let to = index as isize + by;
    if to >= 0 && (to as usize) < next.len() {
        let model = next.remove(index);
        next.insert(to as usize, model);
    }
    next
}

/// The provider's own models, or the list the user edits. The first is the
/// default.
#[component]
fn ModelList(
    models: Option<Vec<ProviderModel>>,
    defaults: Option<Vec<ProviderModel>>,
    edit_details: bool,
    fetch: Fetch,
    onchange: EventHandler<Option<Vec<ProviderModel>>>,
) -> Element {
    let mut adding = use_signal(|| false);
    let mut open = use_signal(Vec::<usize>::new);
    let current = models.clone().or(defaults.clone()).unwrap_or_default();
    let count = current.len();
    let rows = current.iter().cloned().enumerate().map(|(index, model)| {
        let number = (index + 1).to_string();
        let value = [("value", number.as_str())];
        let all = current.clone();
        let update = move |change: ProviderModel| {
            let mut next = all.clone();
            next[index] = change;
            onchange.call(Some(next));
        };
        let all = current.clone();
        let shown = open.read().contains(&index);
        let can_delete = !(defaults.is_some() && count == 1);
        let details_label = tf("settings.providerKeyPanel.detailsOfModel", &value);
        rsx! {
            li { key: "{index}", class: "flex flex-col gap-2 rounded-lg border p-1.5",
                div { class: "flex items-start gap-1",
                    div { class: "flex min-w-0 flex-1 flex-col gap-1 @lg:flex-row",
                        input {
                            class: INPUT,
                            aria_label: tf("settings.providerKeyPanel.modelId", &value),
                            placeholder: t("settings.providerKeyPanel.modelId2"),
                            value: "{model.id}",
                            oninput: {
                                let model = model.clone();
                                let update = update.clone();
                                move |e: FormEvent| update(ProviderModel { id: e.value(), ..model.clone() })
                            },
                        }
                        input {
                            class: INPUT,
                            aria_label: tf("settings.providerKeyPanel.displayName", &value),
                            placeholder: t("settings.providerKeyPanel.displayName2"),
                            value: "{model.name}",
                            oninput: {
                                let model = model.clone();
                                let update = update.clone();
                                move |e: FormEvent| update(ProviderModel { name: e.value(), ..model.clone() })
                            },
                        }
                    }
                    IconButton {
                        icon: IconType::ArrowUp,
                        label: tf("settings.providerKeyPanel.moveModelUp", &value),
                        disabled: index == 0,
                        onclick: {
                            let all = all.clone();
                            move |_| {
                                open.set(vec![]);
                                onchange.call(Some(moved(&all, index, -1)));
                            }
                        },
                    }
                    IconButton {
                        icon: IconType::ArrowDown,
                        label: tf("settings.providerKeyPanel.moveModelDown", &value),
                        disabled: index + 1 == count,
                        onclick: {
                            let all = all.clone();
                            move |_| {
                                open.set(vec![]);
                                onchange.call(Some(moved(&all, index, 1)));
                            }
                        },
                    }
                    IconButton {
                        icon: IconType::Trash2,
                        label: tf("settings.providerKeyPanel.deleteModel", &value),
                        disabled: !can_delete,
                        onclick: {
                            let all = all.clone();
                            move |_| {
                                open.set(vec![]);
                                let mut next = all.clone();
                                next.remove(index);
                                onchange.call(Some(next));
                            }
                        },
                    }
                    if edit_details {
                        button {
                            r#type: "button",
                            class: "{GHOST} px-2",
                            aria_label: "{details_label}",
                            aria_expanded: shown,
                            onclick: move |_| {
                                let mut list = open.write();
                                if let Some(at) = list.iter().position(|i| *i == index) {
                                    list.remove(at);
                                } else {
                                    list.push(index);
                                }
                            },
                            Icon { icon: IconType::SlidersHorizontal, class: "size-4" }
                        }
                    }
                }
                if edit_details && shown {
                    ModelDetailsEditor {
                        label: details_label.clone(),
                        details: model.details.clone(),
                        onchange: {
                            let model = model.clone();
                            let update = update.clone();
                            move |details| update(ProviderModel { details, ..model.clone() })
                        },
                    }
                }
            }
        }
    });
    rsx! {
        section { aria_label: t("settings.providerKeyPanel.models"), class: "flex flex-col gap-2",
            div {
                div { class: "flex flex-wrap items-center gap-1",
                    p { class: "mr-auto text-sm", {t("settings.providerKeyPanel.models")} }
                    if models.is_some() && defaults.is_some() {
                        button { r#type: "button", class: GHOST, onclick: move |_| onchange.call(None),
                            {t("settings.providerKeyPanel.restoreDefaults")}
                        }
                    }
                }
                if models.is_some() || defaults.is_some() {
                    p { class: "text-sm text-muted-foreground",
                        if models.is_some() {
                            {t("settings.providerKeyPanel.customizedModelListTheFirst")}
                        } else {
                            {t("settings.providerKeyPanel.usingTheBuiltInList")}
                        }
                    }
                }
            }
            if current.is_empty() {
                p { class: "rounded-lg border border-dashed p-4 text-center text-sm text-muted-foreground",
                    {t("settings.providerKeyPanel.addAtLeastOneModel")}
                }
            } else {
                ul { class: "flex flex-col gap-2", {rows} }
            }
            button { r#type: "button", class: "{OUTLINE} self-start", onclick: move |_| adding.set(true),
                Icon { icon: IconType::Plus, class: "size-4" }
                {t("settings.providerKeyPanel.addModel")}
            }
            if adding() {
                AddModelSheet {
                    existing: current.clone(),
                    fetch,
                    onclose: move |_| adding.set(false),
                    onadd: move |added: Vec<ProviderModel>| {
                        // Added at the end: the first model is the default.
                        let mut next = current.clone();
                        next.extend(added);
                        onchange.call(Some(next));
                        adding.set(false);
                    },
                }
            }
        }
    }
}

#[component]
fn IconButton(
    icon: IconType,
    #[props(into)] label: String,
    disabled: bool,
    onclick: EventHandler<()>,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "{GHOST} px-2",
            aria_label: "{label}",
            disabled,
            onclick: move |_| onclick.call(()),
            Icon { icon, class: "size-4" }
        }
    }
}

/// Adds models: picked from what the provider serves, or entered by hand.
#[component]
fn AddModelSheet(
    existing: Vec<ProviderModel>,
    fetch: Fetch,
    onclose: EventHandler<()>,
    onadd: EventHandler<Vec<ProviderModel>>,
) -> Element {
    let mut manual = use_signal(|| false);
    let tab = |on: bool| {
        if on {
            "flex-1 rounded-md bg-background px-3 py-1 text-sm font-medium shadow-sm"
        } else {
            "flex-1 rounded-md px-3 py-1 text-sm text-muted-foreground"
        }
    };
    rsx! {
        Modal {
            title: t("settings.providerKeyPanel.addModel"),
            description: Some(t("settings.providerKeyPanel.pickFromTheModelsThis")),
            onclose: move |_| onclose.call(()),
            footer: rsx! {},
            div { role: "tablist", class: "mb-3 flex gap-1 rounded-lg bg-muted p-1",
                button { r#type: "button", role: "tab", aria_selected: !manual(), class: tab(!manual()), onclick: move |_| manual.set(false),
                    {t("settings.providerKeyPanel.fromProvider")}
                }
                button { r#type: "button", role: "tab", aria_selected: manual(), class: tab(manual()), onclick: move |_| manual.set(true),
                    {t("settings.providerKeyPanel.enterManually")}
                }
            }
            // Both stay mounted so switching tabs keeps the list and the ticks.
            div { hidden: manual(),
                PickFromProvider { existing: existing.clone(), fetch, onclose, onadd, onmanual: move |_| manual.set(true) }
            }
            div { hidden: !manual(),
                EnterManually { existing, onclose, onadd }
            }
        }
    }
}

async fn fetch_models(host: &transport::Host, fetch: &Fetch) -> Result<Vec<ProviderModel>, String> {
    let found = match fetch {
        Fetch::Provider { id, form } => {
            host.post(
                &format!("/api/settings/providers/{}/models/fetch", encode(id)),
                form,
            )
            .await
        }
        Fetch::Custom(form) => {
            if form.base_url.trim().is_empty() || form.key.trim().is_empty() {
                return Err(t("settings.customProviderPanel.enterBaseUrlAndKey"));
            }
            host.post("/api/settings/custom-providers/models", form)
                .await
        }
    };
    match found {
        Ok(models) if Vec::<ProviderModel>::is_empty(&models) => {
            Err(t("settings.providerKeyPanel.noModelsListed"))
        }
        Ok(models) => Ok(models),
        Err(e) => Err(host_error(&e)),
    }
}

#[component]
fn PickFromProvider(
    existing: Vec<ProviderModel>,
    fetch: Fetch,
    onclose: EventHandler<()>,
    onadd: EventHandler<Vec<ProviderModel>>,
    onmanual: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut attempt = use_signal(|| 0u32);
    let mut found = use_signal(|| None::<Result<Vec<ProviderModel>, String>>);
    let mut search = use_signal(String::new);
    let mut ticked = use_signal(Vec::<String>::new);
    let asked = fetch.clone();
    let _read = use_resource(move || {
        let _ = attempt();
        let host = host.clone();
        let fetch = asked.clone();
        async move {
            found.set(None);
            found.set(Some(fetch_models(&host, &fetch).await));
        }
    });
    let added: Vec<String> = existing.iter().map(|m| m.id.trim().to_owned()).collect();
    let all = match found() {
        Some(Ok(all)) => all,
        _ => vec![],
    };
    let query = search().trim().to_lowercase();
    let shown: Vec<ProviderModel> = all
        .iter()
        .filter(|m| {
            format!("{} {}", m.id, m.name)
                .to_lowercase()
                .contains(&query)
        })
        .cloned()
        .collect();
    let addable: Vec<String> = shown
        .iter()
        .filter(|m| !added.contains(&m.id))
        .map(|m| m.id.clone())
        .collect();
    let all_ticked = !addable.is_empty() && addable.iter().all(|id| ticked.read().contains(id));
    let chosen: Vec<ProviderModel> = all
        .iter()
        .filter(|m| ticked.read().contains(&m.id) && !added.contains(&m.id))
        .cloned()
        .collect();
    let total = all.len().to_string();
    rsx! {
        div { class: "flex max-h-[60vh] min-h-0 flex-col gap-3",
            match found() {
                None => rsx! {
                    p { role: "status", class: "py-6 text-center text-sm text-muted-foreground", {t("settings.providerKeyPanel.loadingModels")} }
                },
                Some(Err(error)) => rsx! {
                    div { class: "flex flex-col items-start gap-3 rounded-lg border p-3",
                        p { role: "alert", class: "text-sm text-destructive", "{error}" }
                        div { class: "flex gap-2",
                            button { r#type: "button", class: OUTLINE, onclick: move |_| *attempt.write() += 1, {t("settings.providerKeyPanel.tryAgain")} }
                            button { r#type: "button", class: GHOST, onclick: move |_| onmanual.call(()), {t("settings.providerKeyPanel.enterAModelIdInstead")} }
                        }
                    }
                },
                Some(Ok(_)) => rsx! {
                    div { class: "flex items-center gap-2",
                        div { class: "relative min-w-0 flex-1",
                            Icon { icon: IconType::Search, class: "absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" }
                            input {
                                class: "{INPUT} pl-8",
                                aria_label: t("settings.providerKeyPanel.searchModels"),
                                placeholder: tf("settings.providerKeyPanel.searchModels2", &[("count", &total)]),
                                value: "{search}",
                                oninput: move |e| search.set(e.value()),
                            }
                        }
                        button {
                            r#type: "button",
                            class: GHOST,
                            disabled: addable.is_empty(),
                            onclick: {
                                let addable = addable.clone();
                                move |_| {
                                    let mut list = ticked.write();
                                    list.retain(|id| !addable.contains(id));
                                    if !all_ticked {
                                        list.extend(addable.iter().cloned());
                                    }
                                }
                            },
                            if all_ticked {
                                {t("settings.providerKeyPanel.deselectAll")}
                            } else {
                                {t("settings.providerKeyPanel.selectAll")}
                            }
                        }
                    }
                    ul { class: "flex min-h-0 flex-1 flex-col overflow-y-auto",
                        if shown.is_empty() {
                            li { class: "py-6 text-center text-sm text-muted-foreground", {t("settings.providerKeyPanel.noModelsMatchYourSearch")} }
                        }
                        for model in shown {
                            {
                                let already = added.contains(&model.id);
                                let on = already || ticked.read().contains(&model.id);
                                let look = if already { ADDED } else { ADDABLE };
                                let id = model.id.clone();
                                rsx! {
                                    li { key: "{model.id}",
                                        label { class: "flex items-center gap-3 rounded px-1 py-2 text-sm {look}",
                                            input {
                                                r#type: "checkbox",
                                                class: "size-4 accent-primary",
                                                disabled: already,
                                                checked: on,
                                                onchange: move |e| {
                                                    let mut list = ticked.write();
                                                    list.retain(|t| *t != id);
                                                    if e.checked() {
                                                        list.push(id.clone());
                                                    }
                                                },
                                            }
                                            span { class: "min-w-0 flex-1",
                                                span { class: "block truncate", "{model.name}" }
                                                if model.name != model.id {
                                                    span { class: "block truncate font-mono text-xs text-muted-foreground", "{model.id}" }
                                                }
                                            }
                                            if already {
                                                span { class: "shrink-0 text-xs", {t("settings.providerKeyPanel.added")} }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
            }
        }
        div { class: "mt-4 flex justify-end gap-2 border-t pt-4",
            button { r#type: "button", class: OUTLINE, onclick: move |_| onclose.call(()), {t("common.cancel")} }
            button {
                r#type: "button",
                class: PRIMARY,
                disabled: chosen.is_empty(),
                onclick: {
                    let chosen = chosen.clone();
                    move |_| onadd.call(chosen.clone())
                },
                if chosen.is_empty() {
                    {t("settings.providerKeyPanel.addModels")}
                } else {
                    {tn("settings.providerKeyPanel.addCount", chosen.len() as i64, &[])}
                }
            }
        }
    }
}

/// The model a hand-entered id and name add, or `None` when the id is blank
/// or already listed.
pub fn entered_model(existing: &[ProviderModel], id: &str, name: &str) -> Option<ProviderModel> {
    let id = id.trim();
    if id.is_empty() || existing.iter().any(|m| m.id.trim() == id) {
        return None;
    }
    let name = name.trim();
    Some(ProviderModel {
        id: id.to_owned(),
        name: if name.is_empty() { id } else { name }.to_owned(),
        context_window: None,
        details: None,
    })
}

#[component]
fn EnterManually(
    existing: Vec<ProviderModel>,
    onclose: EventHandler<()>,
    onadd: EventHandler<Vec<ProviderModel>>,
) -> Element {
    let mut id = use_signal(String::new);
    let mut name = use_signal(String::new);
    let trimmed = id().trim().to_owned();
    let duplicate = existing.iter().any(|m| m.id.trim() == trimmed);
    let model = entered_model(&existing, &id(), &name());
    let name_hint = if trimmed.is_empty() {
        t("settings.providerKeyPanel.optional")
    } else {
        trimmed.clone()
    };
    rsx! {
        form {
            class: "flex flex-col",
            onsubmit: {
                let model = model.clone();
                move |event: FormEvent| {
                    event.prevent_default();
                    event.stop_propagation();
                    if let Some(model) = model.clone() {
                        onadd.call(vec![model]);
                    }
                }
            },
            div { class: "flex flex-col gap-4",
                div { class: "flex flex-col gap-1",
                    label { r#for: "add-model-id", class: "text-sm", {t("settings.providerKeyPanel.modelId2")} }
                    input { id: "add-model-id", class: INPUT, placeholder: t("settings.providerKeyPanel.modelId3"), value: "{id}", oninput: move |e| id.set(e.value()) }
                    if !trimmed.is_empty() && duplicate {
                        p { role: "alert", class: "text-sm text-destructive", {t("settings.providerKeyPanel.thisModelIsAlreadyIn")} }
                    } else {
                        p { class: "text-sm text-muted-foreground", {t("settings.providerKeyPanel.useTheIdTheProvider")} }
                    }
                }
                div { class: "flex flex-col gap-1",
                    label { r#for: "add-model-name", class: "text-sm", {t("settings.providerKeyPanel.displayName2")} }
                    input { id: "add-model-name", class: INPUT, placeholder: "{name_hint}", value: "{name}", oninput: move |e| name.set(e.value()) }
                    p { class: "text-sm text-muted-foreground", {t("settings.providerKeyPanel.whatTheModelPickerShows")} }
                }
            }
            div { class: "mt-4 flex justify-end gap-2 border-t pt-4",
                button { r#type: "button", class: OUTLINE, onclick: move |_| onclose.call(()), {t("common.cancel")} }
                button { r#type: "submit", class: PRIMARY, disabled: model.is_none(), {t("settings.providerKeyPanel.addModel")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str) -> ProviderModel {
        ProviderModel {
            id: id.into(),
            name: id.into(),
            context_window: None,
            details: None,
        }
    }

    #[test]
    fn models_move_and_hand_entered_ones_are_checked() {
        let list = [model("a"), model("b"), model("c")];
        let ids = |l: Vec<ProviderModel>| l.into_iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(ids(moved(&list, 2, -1)), ["a", "c", "b"]);
        assert_eq!(ids(moved(&list, 0, -1)), ["a", "b", "c"]);
        assert_eq!(entered_model(&list, " b ", ""), None);
        assert_eq!(entered_model(&list, "d", "").unwrap().name, "d");
        assert_eq!(entered_model(&list, "", "x"), None);
    }

    #[test]
    fn a_link_is_cut_out_of_its_sentence() {
        let (a, b, c) = link_parts("Get it <link>here</link>.");
        assert_eq!(
            (a.as_str(), b.as_str(), c.as_str()),
            ("Get it ", "here", ".")
        );
    }

    #[test]
    fn an_unchanged_form_saves_no_customization() {
        let saved = customization(false, "https://x", &Some(vec![model(" ")]));
        assert_eq!((saved.base_url, saved.models), (None, None));
        let saved = customization(true, " https://x ", &None);
        assert_eq!(saved.base_url.as_deref(), Some("https://x"));
    }
}
