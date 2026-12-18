//! A bot's chat (#519): opens the bot's own chat, made the first time with
//! its persona, model, folder and approval mode, and shows it like any
//! chat, with streaming replies, tool rows and approval cards. A Security
//! Bot's chat on Free or Starter shows the upgrade banner and keeps its
//! input disabled (#553). The bot's routines (#523), what it has learned
//! (#531) and its audit log (#533) show above its chat, with push-to-talk
//! (#535) just above it.

use dioxus::prelude::*;
use protocol::types::{Bot, SecurityBotAccess, Session};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::session::page::SessionPage;
use crate::settings::{Failure, Load, use_load};
use crate::shell::encode;

// i18n: not translatable (host paths).
const BOTS: &str = "/api/bots";

/// What opening the chat came to.
#[derive(Clone, PartialEq)]
enum Opening {
    Waiting,
    Open(String),
    Failed(String),
}

/// The path that opens bot `id`'s chat.
pub fn chat_path(id: &str) -> String {
    format!("{BOTS}/{}/chat", encode(id))
}

#[component]
pub fn BotChatPage(id: ReadSignal<String>) -> Element {
    let host = use_host();
    let (bot, _) = use_load::<Bot>(&format!("{BOTS}/{}", encode(&id())));
    let mut opening = use_signal(|| Opening::Waiting);
    let mut session_id = use_signal(String::new);
    use_effect(move || {
        let host = host.clone();
        let path = chat_path(&id());
        opening.set(Opening::Waiting);
        spawn(async move {
            match host.post::<_, Session>(&path, &serde_json::json!({})).await {
                Ok(session) => {
                    session_id.set(session.id.clone());
                    opening.set(Opening::Open(session.id));
                }
                Err(e) => opening.set(Opening::Failed(host_error(&e))),
            }
        });
    });
    let (access, _) = use_load::<SecurityBotAccess>(crate::security::bot_access_path());
    let locked = matches!(access(), Load::Ready(seen) if crate::security::locked_bot(&seen, &id()));
    let name = match bot() {
        Load::Ready(bot) => Some(bot.name),
        _ => None,
    };
    rsx! {
        div { class: "flex h-full min-h-0 flex-col",
            div { class: "flex items-center gap-3 border-b px-4 py-2 text-sm",
                Link { to: Route::Bots {}, class: "text-muted-foreground hover:text-foreground",
                    {t("bots.chat.back")}
                }
                if let Some(name) = name {
                    span { class: "font-medium", {tf("bots.chat.title", &[("name", &name)])} }
                }
            }
            crate::bots::routines::BotRoutines { bot_id: id() }
            crate::bots::memory::BotMemorySection { bot_id: id() }
            crate::bots::audit::BotAudit { bot_id: id() }
            match opening() {
                Opening::Waiting => rsx! {
                    p { class: "p-4 text-sm text-muted-foreground", {t("bots.chat.opening")} }
                },
                Opening::Failed(why) => rsx! {
                    div { class: "p-4", Failure { text: Some(why) } }
                },
                Opening::Open(_) => rsx! {
                    if locked {
                        div { class: "px-4 pt-3", crate::security::UpgradeBanner {} }
                    }
                    if !locked {
                        crate::bots::voice::BotVoice { bot_id: id() }
                    }
                    div { class: "flex min-h-0 flex-1 flex-col",
                        SessionPage { session_id, chat: true, locked }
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
    fn the_chat_path_names_the_bot() {
        assert_eq!(chat_path("b1"), "/api/bots/b1/chat");
        assert_eq!(chat_path("a b"), "/api/bots/a%20b/chat");
    }
}
