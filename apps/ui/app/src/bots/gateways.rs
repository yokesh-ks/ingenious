//! Messaging gateways (PRD 2.0 §9, #527): a bot answers people in a
//! messaging app, starting with Telegram. The page lists the gateways,
//! adds and edits one (its name, bot, bot token and whether it is on), and
//! shows the chats it has answered, each with its own conversation that
//! can be forgotten so the next message starts a new one. Only paired people
//! are answered (#528): the People list approves or declines the pairing
//! codes strangers were given and removes paired people.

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
            platform: Some("telegram".into()),
            name: name(),
            bot_id: bot(),
            token: typed_token(&token()),
            enabled: enabled(),
            access: Some(access()),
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
    let token_hint = if gateway.is_some() {
        t("bots.gateways.tokenKeep")
    } else {
        t("bots.gateways.tokenHint")
    };
    rsx! {
        form { class: "flex flex-col gap-3 rounded-md border p-4", onsubmit: save,
            h2 { class: "font-medium", {title} }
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
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.gateways.token")}
                input {
                    class: INPUT,
                    r#type: "password",
                    autocomplete: "off",
                    required: gateway.is_none(),
                    value: "{token}",
                    oninput: move |e| token.set(e.value()),
                }
                span { class: SMALL, {token_hint} }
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
    fn an_empty_token_keeps_the_stored_one() {
        assert_eq!(typed_token("  "), None);
        assert_eq!(typed_token(" 123:abc "), Some("123:abc".into()));
    }
}
