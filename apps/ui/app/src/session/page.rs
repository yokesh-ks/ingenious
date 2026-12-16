//! A chat's or a project session's page: its transcript over the message
//! box (Issue #624).

use dioxus::prelude::*;

use super::composer::{Composer, Outgoing};
use super::live::use_live_session;
use super::view::Transcript;
use crate::host::use_host;
use crate::i18n::t;

/// One session, live: the transcript follows it and the composer sends to
/// it. A chat offers the quick-answer toggle; a project session doesn't.
#[component]
pub fn SessionPage(session_id: ReadSignal<String>, #[props(default)] chat: bool) -> Element {
    let host = use_host();
    let live = use_live_session(session_id);
    let busy = live.state.read().running;
    let send_host = host.clone();
    rsx! {
        div { class: "flex h-full min-h-0 flex-1 flex-col",
            Transcript { key: "{session_id}", live }
            div { class: "mx-auto w-full max-w-3xl px-4 pb-4",
                Composer {
                    key: "{session_id}",
                    busy,
                    quick_answer: chat,
                    onsend: move |out: Outgoing| live.send(&send_host, out.text, out.tools),
                    onstop: move |_| live.stop(&host),
                }
            }
        }
    }
}

/// `/chat`: the chats live in the sidebar.
#[component]
pub fn ChatHome() -> Element {
    rsx! {
        div { class: "flex h-full flex-1 items-center justify-center px-4 py-6",
            p { class: "text-sm text-muted-foreground", {t("pages.emptyMainView.selectAChat")} }
        }
    }
}
