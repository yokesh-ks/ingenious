//! Messaging gateways (PRD 2.0 §9, #527, #529): a bot answers people in
//! Telegram, Discord, Slack or by email. The page lists the gateways,
//! adds and edits one (its name, bot, bot token and whether it is on), and
//! shows the chats it has answered, each with its own conversation that
//! can be forgotten so the next message starts a new one. Only paired people
//! are answered (#528): the People list approves or declines the pairing
//! codes strangers were given and removes paired people. Settings, under
//! Bots, shows how each gateway is doing (#529).

use std::collections::BTreeMap;

use dioxus::prelude::*;
use protocol::types::{Bot, Gateway, GatewayChat, GatewayPairing, GatewaySender, SaveGateway};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY, SELECT, use_load};
use crate::shell::encode;

// i18n: not translatable (host paths).
const GATEWAYS: &str = "/api/gateways";
// i18n: not translatable (host paths).
const BOTS: &str = "/api/bots";
// i18n: not translatable (access modes the host takes).
const PAIRING: &str = "pairing";
// i18n: not translatable (access modes the host takes).
const ALLOWLIST: &str = "allowlist";
// i18n: not translatable (platforms the host takes).
pub const PLATFORMS: [&str; 6] = [
    "telegram", "discord", "slack", "email", "whatsapp", "signal",
];
// i18n: not translatable (product names).
const TELEGRAM: &str = "Telegram";
// i18n: not translatable (product names).
const DISCORD: &str = "Discord";
// i18n: not translatable (product names).
const SLACK: &str = "Slack";
// i18n: not translatable (product names).
const WHATSAPP: &str = "WhatsApp";
// i18n: not translatable (product names).
const SIGNAL: &str = "Signal";
/// Where Meta delivers a WhatsApp gateway's messages, before its id.
// i18n: not translatable (a path the host serves).
const WHATSAPP_HOOKS: &str = "/api/hooks/whatsapp/";
/// The email settings the form shows, with their labels and whether each
/// is needed.
// i18n: not translatable (setting names the host takes; labels are keys).
const EMAIL_FIELDS: [(&str, &str, bool); 6] = [
    ("address", "bots.gateways.mail.address", true),
    ("username", "bots.gateways.mail.username", false),
    ("imap_host", "bots.gateways.mail.imapHost", true),
    ("imap_port", "bots.gateways.mail.imapPort", false),
    ("smtp_host", "bots.gateways.mail.smtpHost", true),
    ("smtp_port", "bots.gateways.mail.smtpPort", false),
];
/// The WhatsApp settings the form shows (#530).
// i18n: not translatable (setting names the host takes; labels are keys).
const WHATSAPP_FIELDS: [(&str, &str, bool); 1] = [(
    "phone_number_id",
    "bots.gateways.whatsapp.phoneNumberId",
    true,
)];
/// The Signal settings the form shows (#530).
// i18n: not translatable (setting names the host takes; labels are keys).
const SIGNAL_FIELDS: [(&str, &str, bool); 2] = [
    ("number", "bots.gateways.signal.number", true),
    ("service", "bots.gateways.signal.service", false),
];
// i18n: not translatable (HTML input types).
const INPUT_TYPES: [&str; 4] = ["text", "email", "url", "numeric"];
const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";

/// The path of gateway `id`.
pub fn gateway_path(id: &str) -> String {
    format!("{GATEWAYS}/{}", encode(id))
}

/// The path of chat `chat` of gateway `id`.
pub fn chat_path(id: &str, chat: &str) -> String {
    format!("{}/chats/{}", gateway_path(id), encode(chat))
}

/// The path of pairing code `code` of gateway `id`.
pub fn pairing_path(id: &str, code: &str) -> String {
    format!("{}/pairings/{}", gateway_path(id), encode(code))
}

/// The path of paired sender `sender` of gateway `id`.
pub fn sender_path(id: &str, sender: &str) -> String {
    format!("{}/senders/{}", gateway_path(id), encode(sender))
}

/// What access mode `access` is called.
pub fn access_label(access: &str) -> String {
    if access == ALLOWLIST {
        t("bots.gateways.allowlist")
    } else {
        t("bots.gateways.pairing")
    }
}

/// What platform `platform` is called.
pub fn platform_label(platform: &str) -> String {
    match platform {
        "discord" => DISCORD.to_owned(),
        "slack" => SLACK.to_owned(),
        "email" => t("bots.gateways.mail.name"),
        "whatsapp" => WHATSAPP.to_owned(),
        "signal" => SIGNAL.to_owned(),
        _ => TELEGRAM.to_owned(),
    }
}

/// The settings the form asks for on `platform`, with their labels and
/// whether each is needed.
pub fn setting_fields(platform: &str) -> &'static [(&'static str, &'static str, bool)] {
    match platform {
        "email" => &EMAIL_FIELDS,
        "whatsapp" => &WHATSAPP_FIELDS,
        "signal" => &SIGNAL_FIELDS,
        _ => &[],
    }
}

/// The input type and keyboard for setting `key`.
fn input_kind(key: &str) -> (&'static str, &'static str) {
    let [text, email, url, numeric] = INPUT_TYPES;
    match key {
        "address" => (email, text),
        "service" => (url, text),
        _ if key.ends_with("port") || key.ends_with("_id") => (text, numeric),
        _ => (text, text),
    }
}

/// Whether `platform` keeps a second secret: Slack's app-level token or
/// the WhatsApp app's secret.
pub fn has_app_token(platform: &str) -> bool {
    matches!(platform, "slack" | "whatsapp")
}

/// Where Meta must deliver WhatsApp gateway `id`'s messages, after the
/// server's public address.
pub fn whatsapp_hook(id: &str) -> String {
    format!("{WHATSAPP_HOOKS}{}", encode(id))
}

/// The settings the form sends for `platform`: the ones it asks for,
/// with empty ones left out; none for platforms that have none.
pub fn typed_settings(
    platform: &str,
    typed: &BTreeMap<String, String>,
) -> Option<BTreeMap<String, String>> {
    let fields = setting_fields(platform);
    (!fields.is_empty()).then(|| {
        typed
            .iter()
            .filter(|(k, _)| fields.iter().any(|(key, _, _)| key == k))
            .map(|(k, v)| (k.clone(), v.trim().to_owned()))
            .filter(|(_, v)| !v.is_empty())
            .collect()
    })
}

/// The token the form sends: a new one when typed, or none to keep the
/// stored one.
pub fn typed_token(typed: &str) -> Option<String> {
    Some(typed.trim().to_owned()).filter(|t| !t.is_empty())
}

/// The name of bot `id`, or the id when the bot is gone.
pub fn bot_name(id: &str, bots: &[Bot]) -> String {
    bots.iter()
        .find(|b| b.id == id)
        .map_or_else(|| id.to_owned(), |b| b.name.clone())
}

#[component]
pub fn GatewaysPage() -> Element {
    let (gateways, mut again) = use_load::<Vec<Gateway>>(GATEWAYS);
    let (bots, _) = use_load::<Vec<Bot>>(BOTS);
    let mut editing = use_signal(|| None::<Option<Gateway>>);
    let bots: Vec<Bot> = match bots() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    rsx! {
        div { class: "mx-auto flex w-full max-w-4xl flex-col gap-4 p-6",
            div { class: "flex items-start gap-3",
                div { class: "flex-1",
                    Link { to: Route::Bots {}, class: "text-sm text-muted-foreground hover:text-foreground",
                        {t("bots.chat.back")}
                    }
                    h1 { class: "text-2xl font-semibold", {t("bots.gateways.title")} }
                    p { class: NOTE, {t("bots.gateways.about")} }
                }
                if editing().is_none() {
                    button { class: PRIMARY, r#type: "button", onclick: move |_| editing.set(Some(None)),
                        {t("bots.gateways.new")}
                    }
                }
            }
            if let Some(gateway) = editing() {
                GatewayForm {
                    key: "{gateway.as_ref().map(|g| g.id.clone()).unwrap_or_default()}",
                    gateway,
                    bots: bots.clone(),
                    on_done: move |_| {
                        editing.set(None);
                        again += 1;
                    },
                }
            }
            match gateways() {
                Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
                Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                Load::Ready(all) if all.is_empty() => rsx! {
                    p { class: "rounded-md border border-dashed p-6 text-center text-sm text-muted-foreground",
                        {t("bots.gateways.empty")}
                    }
                },
                Load::Ready(all) => rsx! {
                    ul { "aria-label": t("bots.gateways.title"), class: "flex flex-col divide-y rounded-md border",
                        for gateway in all {
                            GatewayRow {
                                key: "{gateway.id}",
                                bot: bot_name(&gateway.bot_id, &bots),
                                gateway,
                                on_edit: move |g| editing.set(Some(Some(g))),
                                on_change: move |_| again += 1,
                            }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn GatewayRow(
    gateway: Gateway,
    bot: String,
    on_edit: EventHandler<Gateway>,
    on_change: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut confirming = use_signal(|| false);
    let mut showing = use_signal(|| false);
    let mut people = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let path = gateway_path(&gateway.id);
    let remove = move |_| {
        let host = host.clone();
        let path = path.clone();
        spawn(async move {
            error.set(None);
            match host.delete(&path).await {
                Ok(()) => on_change.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let edit = gateway.clone();
    let state = if !gateway.enabled {
        t("bots.gateways.off")
    } else if gateway.status.is_some() {
        t("bots.gateways.trouble")
    } else {
        t("bots.gateways.on")
    };
    rsx! {
        li { class: "flex flex-col gap-1.5 p-3",
            div { class: "flex flex-wrap items-center gap-2",
                span { class: "font-medium", {gateway.name.clone()} }
                span { class: "rounded-full border px-2 py-0.5 text-xs", {platform_label(&gateway.platform)} }
                span { class: SMALL, {tf("bots.gateways.answers", &[("bot", &bot), ("account", &gateway.account)])} }
                span { class: "rounded-full border px-2 py-0.5 text-xs", {state} }
                span { class: SMALL, {access_label(&gateway.access)} }
                div { class: "ml-auto flex items-center gap-2",
                    button { class: OUTLINE, r#type: "button", onclick: move |_| people.toggle(),
                        {t("bots.gateways.people")}
                    }
                    button { class: OUTLINE, r#type: "button", onclick: move |_| showing.toggle(),
                        {t("bots.gateways.chats")}
                    }
                    button { class: OUTLINE, r#type: "button", onclick: move |_| on_edit.call(edit.clone()),
                        {t("common.edit")}
                    }
                    if confirming() {
                        button { class: DANGER, r#type: "button", onclick: remove, {t("bots.gateways.confirmRemove")} }
                        button { class: GHOST, r#type: "button", onclick: move |_| confirming.set(false),
                            {t("common.cancel")}
                        }
                    } else {
                        button { class: GHOST, r#type: "button", onclick: move |_| confirming.set(true),
                            {t("common.remove")}
                        }
                    }
                }
            }
            if let Some(why) = gateway.status.clone() {
                p { class: "text-xs text-destructive", {why} }
            }
            if people() {
                People { id: gateway.id.clone() }
            }
            if showing() {
                Chats { id: gateway.id.clone() }
            }
            if let Some(why) = error() {
                Failure { text: Some(why) }
            }
        }
    }
}

#[component]
fn People(id: String) -> Element {
    let host = use_host();
    let (waiting, mut again_waiting) =
        use_load::<Vec<GatewayPairing>>(format!("{}/pairings", gateway_path(&id)));
    let (senders, mut again_senders) =
        use_load::<Vec<GatewaySender>>(format!("{}/senders", gateway_path(&id)));
    let mut error = use_signal(|| None::<String>);
    let act = move |approve: bool, path: String| {
        let host = host.clone();
        spawn(async move {
            error.set(None);
            let done = if approve {
                host.post::<_, GatewaySender>(&path, &()).await.map(|_| ())
            } else {
                host.delete(&path).await
            };
            match done {
                Ok(()) => {
                    again_waiting += 1;
                    again_senders += 1;
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        div { class: "flex flex-col gap-2 rounded-md bg-muted/40 p-2",
            p { class: SMALL, {t("bots.gateways.peopleAbout")} }
            match waiting() {
                Load::Ready(all) if !all.is_empty() => rsx! {
                    for pairing in all {
                        div { key: "{pairing.code}", class: "flex flex-wrap items-center gap-2 text-sm",
                            span { class: "flex-1",
                                {tf("bots.gateways.wants", &[("name", &pairing.name), ("code", &pairing.code)])}
                            }
                            button {
                                class: PRIMARY,
                                r#type: "button",
                                onclick: {
                                    let path = pairing_path(&id, &pairing.code);
                                    let act = act.clone();
                                    move |_| act(true, path.clone())
                                },
                                {t("bots.gateways.approve")}
                            }
                            button {
                                class: GHOST,
                                r#type: "button",
                                onclick: {
                                    let path = pairing_path(&id, &pairing.code);
                                    let act = act.clone();
                                    move |_| act(false, path.clone())
                                },
                                {t("bots.gateways.decline")}
                            }
                        }
                    }
                },
                Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                _ => rsx! {},
            }
            match senders() {
                Load::Reading => rsx! { p { class: SMALL, {t("common.loading")} } },
                Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                Load::Ready(all) if all.is_empty() => rsx! { p { class: SMALL, {t("bots.gateways.noPeople")} } },
                Load::Ready(all) => rsx! {
                    for sender in all {
                        div { key: "{sender.sender}", class: "flex items-center gap-2 text-sm",
                            span { class: "flex-1", {sender.name.clone()} }
                            button {
                                class: GHOST,
                                r#type: "button",
                                onclick: {
                                    let path = sender_path(&id, &sender.sender);
                                    let act = act.clone();
                                    move |_| act(false, path.clone())
                                },
                                {t("common.remove")}
                            }
                        }
                    }
                },
            }
            if let Some(why) = error() {
                Failure { text: Some(why) }
            }
        }
    }
}

#[component]
fn Chats(id: String) -> Element {
    let host = use_host();
    let (chats, mut again) = use_load::<Vec<GatewayChat>>(format!("{}/chats", gateway_path(&id)));
    let mut error = use_signal(|| None::<String>);
    rsx! {
        div { class: "flex flex-col gap-1 rounded-md bg-muted/40 p-2",
            match chats() {
                Load::Reading => rsx! { p { class: SMALL, {t("common.loading")} } },
                Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                Load::Ready(all) if all.is_empty() => rsx! { p { class: SMALL, {t("bots.gateways.noChats")} } },
                Load::Ready(all) => rsx! {
                    for chat in all {
                        div { key: "{chat.chat}", class: "flex items-center gap-2 text-sm",
                            span { class: "flex-1", {chat.title.clone()} }
                            button {
                                class: GHOST,
                                r#type: "button",
                                title: t("bots.gateways.forgetHint"),
                                onclick: {
                                    let host = host.clone();
                                    let path = chat_path(&id, &chat.chat);
                                    move |_| {
                                        let host = host.clone();
                                        let path = path.clone();
                                        spawn(async move {
                                            error.set(None);
                                            match host.delete(&path).await {
                                                Ok(()) => again += 1,
                                                Err(e) => error.set(Some(host_error(&e))),
                                            }
                                        });
                                    }
                                },
                                {t("bots.gateways.forget")}
                            }
                        }
                    }
                },
            }
            if let Some(why) = error() {
                Failure { text: Some(why) }
            }
        }
    }
}

#[component]
fn GatewayForm(gateway: Option<Gateway>, bots: Vec<Bot>, on_done: EventHandler<()>) -> Element {
    let host = use_host();
    let existing = gateway.as_ref().map(|g| g.id.clone());
    let mut name = use_signal(|| gateway.as_ref().map(|g| g.name.clone()).unwrap_or_default());
    let first_bot = bots.first().map(|b| b.id.clone()).unwrap_or_default();
    let mut bot = use_signal(|| gateway.as_ref().map_or(first_bot, |g| g.bot_id.clone()));
    let mut token = use_signal(String::new);
    let mut app_token = use_signal(String::new);
    let mut platform = use_signal(|| {
        gateway
            .as_ref()
            .map_or_else(|| PLATFORMS[0].to_owned(), |g| g.platform.clone())
    });
    let mut settings = use_signal(|| {
        gateway
            .as_ref()
            .map(|g| g.settings.clone())
            .unwrap_or_default()
    });
    let mut enabled = use_signal(|| gateway.as_ref().is_none_or(|g| g.enabled));
    let mut access = use_signal(|| {
        gateway
            .as_ref()
            .map_or_else(|| PAIRING.to_owned(), |g| g.access.clone())
    });
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let save = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let body = SaveGateway {
            platform: Some(platform()),
            name: name(),
            bot_id: bot(),
            token: typed_token(&token()),
            enabled: enabled(),
            access: Some(access()),
            app_token: typed_token(&app_token()).filter(|_| has_app_token(&platform())),
            settings: typed_settings(&platform(), &settings()),
        };
        let editing = existing.clone();
        spawn(async move {
            busy.set(true);
            error.set(None);
            let saved = match &editing {
                Some(id) => host.put::<_, Gateway>(&gateway_path(id), &body).await,
                None => host.post::<_, Gateway>(GATEWAYS, &body).await,
            };
            match saved {
                Ok(_) => on_done.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let title = if gateway.is_some() {
        t("bots.gateways.edit")
    } else {
        t("bots.gateways.new")
    };
    let creating = gateway.is_none();
    let kind = platform();
    let fields = setting_fields(&kind);
    let about = match kind.as_str() {
        "email" => Some(t("bots.gateways.mail.about")),
        "whatsapp" => Some(t("bots.gateways.whatsapp.about")),
        "signal" => Some(t("bots.gateways.signal.about")),
        _ => None,
    };
    let second_secret = has_app_token(&kind);
    let token_needed = creating && kind != "signal";
    let token_hint = if !creating {
        t("bots.gateways.tokenKeep")
    } else {
        match kind.as_str() {
            "discord" => t("bots.gateways.tokenHintDiscord"),
            "slack" => t("bots.gateways.tokenHintSlack"),
            "email" => t("bots.gateways.mail.passwordHint"),
            "whatsapp" => t("bots.gateways.whatsapp.tokenHint"),
            "signal" => t("bots.gateways.signal.tokenHint"),
            _ => t("bots.gateways.tokenHint"),
        }
    };
    let token_label = match kind.as_str() {
        "discord" => t("bots.gateways.tokenDiscord"),
        "slack" => t("bots.gateways.tokenSlack"),
        "email" => t("bots.gateways.mail.password"),
        "whatsapp" => t("bots.gateways.whatsapp.token"),
        "signal" => t("bots.gateways.signal.token"),
        _ => t("bots.gateways.token"),
    };
    let (app_token_label, app_token_hint) = if kind == "whatsapp" {
        (
            t("bots.gateways.whatsapp.appSecret"),
            t("bots.gateways.whatsapp.appSecretHint"),
        )
    } else {
        (t("bots.gateways.appToken"), t("bots.gateways.appTokenHint"))
    };
    // Meta's webhook needs the gateway's address and verify token.
    let hook = gateway
        .as_ref()
        .filter(|g| g.platform == "whatsapp")
        .map(|g| {
            let verify = g.settings.get("verify_token").cloned().unwrap_or_default();
            (whatsapp_hook(&g.id), verify)
        });
    rsx! {
        form { class: "flex flex-col gap-3 rounded-md border p-4", onsubmit: save,
            h2 { class: "font-medium", {title} }
            if creating {
                label { class: "flex flex-col gap-1 text-sm",
                    {t("bots.gateways.platform")}
                    select { class: SELECT, value: "{platform}", onchange: move |e| platform.set(e.value()),
                        for each in PLATFORMS {
                            option { key: "{each}", value: each, selected: platform() == each, {platform_label(each)} }
                        }
                    }
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("common.name")}
                input { class: INPUT, required: true, maxlength: 60, value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.gateways.bot")}
                select { class: SELECT, required: true, value: "{bot}", onchange: move |e| bot.set(e.value()),
                    for each in bots.clone() {
                        option { key: "{each.id}", value: "{each.id}", selected: bot() == each.id, {each.name.clone()} }
                    }
                }
            }
            if let Some(about) = about {
                p { class: SMALL, {about} }
            }
            if !fields.is_empty() {
                div { class: "grid gap-3 sm:grid-cols-2",
                    for (key, label, needed) in fields.iter().copied() {
                        label { key: "{key}", class: "flex flex-col gap-1 text-sm",
                            {t(label)}
                            input {
                                class: INPUT,
                                required: needed,
                                r#type: input_kind(key).0,
                                inputmode: input_kind(key).1,
                                value: settings().get(key).cloned().unwrap_or_default(),
                                oninput: move |e| {
                                    settings.write().insert(key.to_owned(), e.value());
                                },
                            }
                        }
                    }
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {token_label}
                input {
                    class: INPUT,
                    r#type: "password",
                    autocomplete: "off",
                    required: token_needed,
                    value: "{token}",
                    oninput: move |e| token.set(e.value()),
                }
                span { class: SMALL, {token_hint} }
            }
            if second_secret {
                label { class: "flex flex-col gap-1 text-sm",
                    {app_token_label}
                    input {
                        class: INPUT,
                        r#type: "password",
                        autocomplete: "off",
                        required: creating,
                        value: "{app_token}",
                        oninput: move |e| app_token.set(e.value()),
                    }
                    span { class: SMALL,
                        if creating { {app_token_hint} } else { {t("bots.gateways.tokenKeep")} }
                    }
                }
            }
            if let Some((path, verify)) = hook {
                div { class: "flex flex-col gap-1 rounded-md border p-3 text-sm",
                    span { class: "font-medium", {t("bots.gateways.whatsapp.webhook")} }
                    span { class: SMALL, {t("bots.gateways.whatsapp.webhookHint")} }
                    code { class: "break-all text-xs", {path} }
                    span { class: "font-medium", {t("bots.gateways.whatsapp.verifyToken")} }
                    code { class: "break-all text-xs", {verify} }
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.gateways.access")}
                select { class: SELECT, value: "{access}", onchange: move |e| access.set(e.value()),
                    option { value: PAIRING, selected: access() == PAIRING, {t("bots.gateways.pairing")} }
                    option { value: ALLOWLIST, selected: access() == ALLOWLIST, {t("bots.gateways.allowlist")} }
                }
                span { class: SMALL,
                    if access() == ALLOWLIST { {t("bots.gateways.allowlistHint")} } else { {t("bots.gateways.pairingHint")} }
                }
            }
            label { class: "flex items-center gap-2 text-sm",
                input { r#type: "checkbox", checked: enabled(), onchange: move |e| enabled.set(e.checked()) }
                {t("bots.gateways.enabled")}
            }
            if let Some(why) = error() {
                Failure { text: Some(why) }
            }
            div { class: "flex gap-2",
                button { class: PRIMARY, r#type: "submit", disabled: busy(), {t("common.save")} }
                button { class: GHOST, r#type: "button", onclick: move |_| on_done.call(()), {t("common.cancel")} }
            }
        }
    }
}

/// How each gateway is doing, for Settings (#529): on, off or with the
/// problem it last had, with a way to the gateways page.
#[component]
pub fn GatewayStatus() -> Element {
    let (gateways, _) = use_load::<Vec<Gateway>>(GATEWAYS);
    rsx! {
        section { class: "flex flex-col gap-3 rounded-lg border p-4",
            div { class: "flex items-start gap-3",
                div { class: "flex-1",
                    h2 { class: "font-medium", {t("bots.gateways.title")} }
                    p { class: NOTE, {t("bots.gateways.statusAbout")} }
                }
                Link { class: OUTLINE, to: Route::BotGateways {}, {t("bots.gateways.manage")} }
            }
            match gateways() {
                Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
                Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                Load::Ready(all) if all.is_empty() => rsx! { p { class: NOTE, {t("bots.gateways.empty")} } },
                Load::Ready(all) => rsx! {
                    ul { class: "flex flex-col divide-y rounded-md border",
                        for gateway in all {
                            li { key: "{gateway.id}", class: "flex flex-col gap-1 p-3",
                                div { class: "flex flex-wrap items-center gap-2",
                                    span { class: "font-medium", {gateway.name.clone()} }
                                    span { class: SMALL, {platform_label(&gateway.platform)} }
                                    span { class: SMALL, {gateway.account.clone()} }
                                    span { class: "ml-auto rounded-full border px-2 py-0.5 text-xs",
                                        if !gateway.enabled {
                                            {t("bots.gateways.off")}
                                        } else if gateway.status.is_some() {
                                            {t("bots.gateways.trouble")}
                                        } else {
                                            {t("bots.gateways.on")}
                                        }
                                    }
                                }
                                if let Some(why) = gateway.status.clone() {
                                    p { class: "text-xs text-destructive", {why} }
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_encode_their_parts() {
        assert_eq!(gateway_path("g 1"), "/api/gateways/g%201");
        assert_eq!(chat_path("g1", "-100 2"), "/api/gateways/g1/chats/-100%202");
        assert_eq!(
            pairing_path("g1", "123456"),
            "/api/gateways/g1/pairings/123456"
        );
        assert_eq!(sender_path("g1", "7 8"), "/api/gateways/g1/senders/7%208");
    }

    #[test]
    fn each_platform_sends_its_own_settings_without_empty_ones() {
        let mut typed = BTreeMap::new();
        typed.insert("address".to_owned(), " ada@example.com ".to_owned());
        typed.insert("username".to_owned(), " ".to_owned());
        assert_eq!(typed_settings("slack", &typed), None);
        let sent = typed_settings("email", &typed).unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent["address"], "ada@example.com");
        assert_eq!(platform_label("discord"), "Discord");

        let mut typed = BTreeMap::new();
        typed.insert("phone_number_id".to_owned(), "1234".to_owned());
        typed.insert("verify_token".to_owned(), "made".to_owned());
        let sent = typed_settings("whatsapp", &typed).unwrap();
        assert_eq!(sent.keys().collect::<Vec<_>>(), ["phone_number_id"]);
        assert!(has_app_token("whatsapp") && !has_app_token("signal"));
        assert_eq!(whatsapp_hook("g 1"), "/api/hooks/whatsapp/g%201");
        assert_eq!(platform_label("signal"), "Signal");
    }

    #[test]
    fn an_empty_token_keeps_the_stored_one() {
        assert_eq!(typed_token("  "), None);
        assert_eq!(typed_token(" 123:abc "), Some("123:abc".into()));
    }
}
