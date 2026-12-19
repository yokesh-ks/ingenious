//! Bot channels (PRD 2.0 §9, #521): places such as Work, Personal or one
//! per project, each with its transcript, instructions, folder, roster and
//! responder rules. The list adds, edits and removes channels; a channel's
//! page shows its transcript and sends a message, which the bot the rules
//! pick answers. Bots hand off to each other by @mention, and in Auto mode
//! they take turns until one is done or the turn limit is reached (#522).

use dioxus::prelude::*;
use protocol::types::{
    Bot, BotChannel, BotChannelMessage, PostBotChannelMessage, ResponderRule, SaveBotChannel,
};
use transport::{Connector, DefaultConnector};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY, SELECT, use_load};
use crate::shell::encode;

// i18n: not translatable (host paths).
const CHANNELS: &str = "/api/bot-channels";
// i18n: not translatable (host paths).
const BOTS: &str = "/api/bots";
const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const POLL: std::time::Duration = std::time::Duration::from_secs(2);
/// The turn limit a new channel starts with, as the host sets it.
const TURN_LIMIT: i64 = 6;
/// The highest turn limit the host takes.
const MAX_TURNS: i64 = 20;

/// The turn limit typed in the form, kept from 1 to the host's highest.
pub fn turn_limit(typed: &str) -> i64 {
    typed
        .trim()
        .parse::<i64>()
        .map_or(TURN_LIMIT, |n| n.clamp(1, MAX_TURNS))
}

/// The path of channel `id`.
pub fn channel_path(id: &str) -> String {
    format!("{CHANNELS}/{}", encode(id))
}

/// The names of the bots `ids` names, in order, skipping bots that are gone.
pub fn bot_names(ids: &[String], bots: &[Bot]) -> Vec<String> {
    ids.iter()
        .filter_map(|id| bots.iter().find(|b| &b.id == id))
        .map(|b| b.name.clone())
        .collect()
}

/// The rules the form keeps: rows with a keyword and a bot in the roster.
pub fn kept_rules(rows: &[(String, String)], roster: &[String]) -> Vec<ResponderRule> {
    rows.iter()
        .filter(|(keyword, bot)| !keyword.trim().is_empty() && roster.contains(bot))
        .map(|(keyword, bot)| ResponderRule {
            keyword: keyword.trim().to_owned(),
            bot_id: bot.clone(),
        })
        .collect()
}

#[component]
pub fn ChannelsPage() -> Element {
    let (channels, mut again) = use_load::<Vec<BotChannel>>(CHANNELS);
    let (bots, _) = use_load::<Vec<Bot>>(BOTS);
    let mut editing = use_signal(|| None::<Option<BotChannel>>);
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
                    h1 { class: "text-2xl font-semibold", {t("bots.channels.title")} }
                    p { class: NOTE, {t("bots.channels.about")} }
                }
                if editing().is_none() {
                    button { class: PRIMARY, r#type: "button", onclick: move |_| editing.set(Some(None)),
                        {t("bots.channels.new")}
                    }
                }
            }
            if let Some(channel) = editing() {
                ChannelForm {
                    key: "{channel.as_ref().map(|c| c.id.clone()).unwrap_or_default()}",
                    channel,
                    bots: bots.clone(),
                    on_done: move |_| {
                        editing.set(None);
                        again += 1;
                    },
                }
            }
            match channels() {
                Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
                Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                Load::Ready(all) if all.is_empty() => rsx! {
                    p { class: "rounded-md border border-dashed p-6 text-center text-sm text-muted-foreground",
                        {t("bots.channels.empty")}
                    }
                },
                Load::Ready(all) => rsx! {
                    ul { "aria-label": t("bots.channels.title"), class: "flex flex-col divide-y rounded-md border",
                        for channel in all {
                            ChannelRow {
                                key: "{channel.id}",
                                members: bot_names(&channel.roster, &bots).join(", "),
                                channel,
                                on_edit: move |c| editing.set(Some(Some(c))),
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
fn ChannelRow(
    channel: BotChannel,
    members: String,
    on_edit: EventHandler<BotChannel>,
    on_change: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut confirming = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let path = channel_path(&channel.id);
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
    let edit = channel.clone();
    rsx! {
        li { class: "flex flex-col gap-1.5 p-3",
            div { class: "flex flex-wrap items-center gap-2",
                span { class: "font-medium", {channel.name.clone()} }
                if !members.is_empty() {
                    span { class: SMALL, {members} }
                }
                div { class: "ml-auto flex items-center gap-2",
                    Link { class: PRIMARY, to: Route::BotChannel { id: channel.id.clone() },
                        {t("common.open")}
                    }
                    button { class: OUTLINE, r#type: "button", onclick: move |_| on_edit.call(edit.clone()),
                        {t("common.edit")}
                    }
                    if confirming() {
                        button { class: DANGER, r#type: "button", onclick: remove, {t("bots.channels.confirmRemove")} }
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
            p { class: SMALL, {channel.folder.clone()} }
            if let Some(why) = error() {
                Failure { text: Some(why) }
            }
        }
    }
}

#[component]
fn ChannelForm(channel: Option<BotChannel>, bots: Vec<Bot>, on_done: EventHandler<()>) -> Element {
    let host = use_host();
    let existing = channel.as_ref().map(|c| c.id.clone());
    let mut name = use_signal(|| channel.as_ref().map(|c| c.name.clone()).unwrap_or_default());
    let mut instructions = use_signal(|| {
        channel
            .as_ref()
            .map(|c| c.instructions.clone())
            .unwrap_or_default()
    });
    let mut folder = use_signal(|| {
        channel
            .as_ref()
            .map(|c| c.folder.clone())
            .unwrap_or_default()
    });
    let mut roster = use_signal(|| {
        channel
            .as_ref()
            .map(|c| c.roster.clone())
            .unwrap_or_default()
    });
    let mut default_bot = use_signal(|| {
        channel
            .as_ref()
            .and_then(|c| c.default_bot.clone())
            .unwrap_or_default()
    });
    let mut rules = use_signal(|| {
        channel
            .as_ref()
            .map(|c| {
                c.rules
                    .iter()
                    .map(|r| (r.keyword.clone(), r.bot_id.clone()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    let mut auto = use_signal(|| channel.as_ref().is_some_and(|c| c.auto));
    let mut limit = use_signal(|| {
        channel
            .as_ref()
            .map_or(TURN_LIMIT, |c| c.turn_limit)
            .to_string()
    });
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let save = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let roster_now = roster();
        let body = SaveBotChannel {
            name: name(),
            instructions: instructions(),
            folder: Some(folder()).filter(|f| !f.trim().is_empty()),
            rules: kept_rules(&rules(), &roster_now),
            default_bot: Some(default_bot()).filter(|b| roster_now.contains(b)),
            roster: roster_now,
            auto: auto(),
            turn_limit: Some(turn_limit(&limit())),
        };
        let editing = existing.clone();
        spawn(async move {
            busy.set(true);
            error.set(None);
            let saved = match &editing {
                Some(id) => host.put::<_, BotChannel>(&channel_path(id), &body).await,
                None => host.post::<_, BotChannel>(CHANNELS, &body).await,
            };
            match saved {
                Ok(_) => on_done.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let members: Vec<Bot> = bots
        .iter()
        .filter(|b| roster().contains(&b.id))
        .cloned()
        .collect();
    let title = if channel.is_some() {
        t("bots.channels.edit")
    } else {
        t("bots.channels.new")
    };
    rsx! {
        form { class: "flex flex-col gap-3 rounded-md border p-4", onsubmit: save,
            h2 { class: "font-medium", {title} }
            label { class: "flex flex-col gap-1 text-sm",
                {t("common.name")}
                input { class: INPUT, required: true, maxlength: 60, value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.channels.instructions")}
                textarea {
                    class: INPUT,
                    rows: 3,
                    value: "{instructions}",
                    placeholder: t("bots.channels.instructionsHint"),
                    oninput: move |e| instructions.set(e.value()),
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.folder")}
                input { class: INPUT, value: "{folder}", oninput: move |e| folder.set(e.value()) }
                span { class: SMALL, {t("bots.channels.folderHint")} }
            }
            fieldset { class: "flex flex-col gap-1 text-sm",
                legend { {t("bots.channels.roster")} }
                if bots.is_empty() {
                    p { class: SMALL, {t("bots.empty")} }
                }
                for bot in bots.clone() {
                    label { key: "{bot.id}", class: "flex items-center gap-2",
                        input {
                            r#type: "checkbox",
                            checked: roster().contains(&bot.id),
                            onchange: {
                                let id = bot.id.clone();
                                move |e: FormEvent| {
                                    let mut now = roster();
                                    now.retain(|b| b != &id);
                                    if e.checked() {
                                        now.push(id.clone());
                                    }
                                    roster.set(now);
                                }
                            },
                        }
                        {bot.name.clone()}
                    }
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.channels.defaultBot")}
                select { class: SELECT, value: "{default_bot}", onchange: move |e| default_bot.set(e.value()),
                    option { value: "", {t("bots.channels.firstBot")} }
                    for bot in members.clone() {
                        option { key: "{bot.id}", value: "{bot.id}", selected: default_bot() == bot.id, {bot.name.clone()} }
                    }
                }
            }
            fieldset { class: "flex flex-col gap-2 text-sm",
                legend { {t("bots.channels.rules")} }
                p { class: SMALL, {t("bots.channels.rulesHint")} }
                for (at, (keyword, bot_id)) in rules().into_iter().enumerate() {
                    div { key: "{at}", class: "flex items-center gap-2",
                        input {
                            class: INPUT,
                            value: "{keyword}",
                            placeholder: t("bots.channels.keyword"),
                            oninput: move |e| rules.with_mut(|r| r[at].0 = e.value()),
                        }
                        select {
                            class: SELECT,
                            value: "{bot_id}",
                            onchange: move |e| rules.with_mut(|r| r[at].1 = e.value()),
                            option { value: "", {t("bots.channels.pickBot")} }
                            for bot in members.clone() {
                                option { key: "{bot.id}", value: "{bot.id}", selected: bot_id == bot.id, {bot.name.clone()} }
                            }
                        }
                        button { class: GHOST, r#type: "button", onclick: move |_| { rules.with_mut(|r| { r.remove(at); }); },
                            {t("common.remove")}
                        }
                    }
                }
                div {
                    button {
                        class: OUTLINE,
                        r#type: "button",
                        onclick: move |_| rules.with_mut(|r| r.push((String::new(), String::new()))),
                        {t("bots.channels.addRule")}
                    }
                }
            }
            label { class: "flex items-center gap-2 text-sm",
                input { r#type: "checkbox", checked: auto(), onchange: move |e| auto.set(e.checked()) }
                {t("bots.channels.auto")}
            }
            p { class: SMALL, {t("bots.channels.autoHint")} }
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.channels.turnLimit")}
                input {
                    class: INPUT,
                    r#type: "number",
                    min: 1,
                    max: MAX_TURNS,
                    value: "{limit}",
                    oninput: move |e| limit.set(e.value()),
                }
                span { class: SMALL, {t("bots.channels.turnLimitHint")} }
            }
            if let Some(why) = error() {
                Failure { text: Some(why) }
            }
            div { class: "flex gap-2",
                button { class: PRIMARY, r#type: "submit", disabled: busy(),
                    if busy() { {t("common.saving")} } else { {t("common.save")} }
                }
                button { class: GHOST, r#type: "button", onclick: move |_| on_done.call(()), {t("common.cancel")} }
            }
        }
    }
}

#[component]
pub fn BotChannelPage(id: ReadSignal<String>) -> Element {
    let host = use_host();
    let host_stop = host.clone();
    let (channel, mut channel_again) = use_load::<BotChannel>(channel_path(&id()));
    let (messages, mut again) =
        use_load::<Vec<BotChannelMessage>>(format!("{}/messages", channel_path(&id())));
    let (bots, _) = use_load::<Vec<Bot>>(BOTS);
    let mut text = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let answering = match channel() {
        Load::Ready(c) => c.answering.clone(),
        _ => None,
    };
    // Re-read while a bot answers, so its reply shows when it comes.
    let _live = use_resource(move || async move {
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(POLL).await;
            if matches!(&*channel.peek(), Load::Ready(c) if c.answering.is_some()) {
                channel_again += 1;
                again += 1;
            }
        }
    });
    let send = move |e: FormEvent| {
        e.prevent_default();
        let said = text().trim().to_owned();
        if said.is_empty() {
            return;
        }
        let host = host.clone();
        let path = format!("{}/messages", channel_path(&id()));
        spawn(async move {
            error.set(None);
            let body = PostBotChannelMessage { text: said };
            match host.post::<_, BotChannelMessage>(&path, &body).await {
                Ok(_) => {
                    text.set(String::new());
                    channel_again += 1;
                    again += 1;
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let stop = move |_| {
        let host = host_stop.clone();
        let path = format!("{}/stop", channel_path(&id()));
        spawn(async move {
            if let Err(e) = host.post_empty(&path).await {
                error.set(Some(host_error(&e)));
            }
            channel_again += 1;
            again += 1;
        });
    };
    let bots: Vec<Bot> = match bots() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    let answering_name = answering
        .as_ref()
        .and_then(|id| bots.iter().find(|b| &b.id == id))
        .map(|b| b.name.clone());
    rsx! {
        div { class: "mx-auto flex h-full min-h-0 w-full max-w-3xl flex-col",
            div { class: "flex items-center gap-3 border-b px-4 py-2 text-sm",
                Link { to: Route::BotChannels {}, class: "text-muted-foreground hover:text-foreground",
                    {t("bots.channels.back")}
                }
                if let Load::Ready(c) = channel() {
                    span { class: "font-medium", {c.name.clone()} }
                    span { class: SMALL, {bot_names(&c.roster, &bots).join(", ")} }
                    if c.auto {
                        span { class: "rounded-md bg-secondary px-1.5 py-0.5 text-[11px] text-secondary-foreground",
                            {tf("bots.channels.autoBadge", &[("count", &c.turn_limit.to_string())])}
                        }
                    }
                }
            }
            div { class: "flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4", role: "log",
                match messages() {
                    Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
                    Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                    Load::Ready(all) if all.is_empty() => rsx! { p { class: NOTE, {t("bots.channels.quiet")} } },
                    Load::Ready(all) => rsx! {
                        for message in all {
                            ChannelMessage { key: "{message.id}", message }
                        }
                    },
                }
                if let Some(name) = answering_name {
                    p { class: NOTE, role: "status", {tf("bots.channels.answering", &[("name", &name)])} }
                }
            }
            form { class: "flex flex-col gap-2 border-t p-3", onsubmit: send,
                textarea {
                    class: INPUT,
                    rows: 2,
                    value: "{text}",
                    placeholder: t("bots.channels.placeholder"),
                    "aria-label": t("bots.channels.placeholder"),
                    oninput: move |e| text.set(e.value()),
                }
                if let Some(why) = error() {
                    Failure { text: Some(why) }
                }
                div { class: "flex justify-end gap-2",
                    if answering.is_some() {
                        button { class: OUTLINE, r#type: "button", onclick: stop, {t("bots.channels.stop")} }
                    }
                    button { class: PRIMARY, r#type: "submit", disabled: answering.is_some() || text().trim().is_empty(),
                        {t("bots.channels.send")}
                    }
                }
            }
        }
    }
}

#[component]
fn ChannelMessage(message: BotChannelMessage) -> Element {
    // i18n: not translatable (authors the host reports)
    let who = match message.author.as_str() {
        "user" => t("bots.channels.you"),
        _ => message
            .bot_name
            .clone()
            .unwrap_or_else(|| t("bots.channels.goneBot")),
    };
    // i18n: not translatable (authors the host reports)
    let notice = message.author == "notice";
    let box_class = if notice {
        "rounded-md border border-dashed p-2 text-sm text-muted-foreground"
    } else {
        "rounded-md border p-2 text-sm"
    };
    rsx! {
        div { class: box_class,
            div { class: "mb-1 flex items-center gap-2",
                span { class: "font-medium", {who} }
                if let Some(session) = message.session_id.clone() {
                    Link { class: "text-xs text-muted-foreground underline", to: Route::Chat { session_id: session },
                        {t("bots.channels.session")}
                    }
                }
            }
            p { class: "whitespace-pre-wrap", {message.text.clone()} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bot(id: &str, name: &str) -> Bot {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": name, "persona": "", "model": null, "folder": "/tmp",
            "approval_mode": "ask", "engine": "ingenious", "connected_apps": [],
            "state": "idle", "session_id": null, "created_at": 0, "updated_at": 0,
        }))
        .unwrap()
    }

    #[test]
    fn a_channel_names_its_bots_and_keeps_rules_for_them() {
        let bots = [bot("b1", "Ada"), bot("b2", "Finn")];
        assert_eq!(
            bot_names(&["b2".into(), "gone".into(), "b1".into()], &bots),
            ["Finn", "Ada"]
        );
        let rows = [
            ("bill".to_owned(), "b2".to_owned()),
            ("  ".to_owned(), "b1".to_owned()),
            ("docs".to_owned(), "gone".to_owned()),
        ];
        let kept = kept_rules(&rows, &["b1".into(), "b2".into()]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].keyword, "bill");
        assert_eq!(channel_path("a b"), "/api/bot-channels/a%20b");
        assert_eq!(turn_limit(" 4 "), 4);
        assert_eq!(turn_limit("0"), 1);
        assert_eq!(turn_limit("99"), 20);
        assert_eq!(turn_limit("lots"), 6);
    }
}
