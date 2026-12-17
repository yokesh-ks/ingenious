//! A chat's or a project session's page: its transcript over the message
//! box (Issue #624).

use dioxus::prelude::*;

use super::composer::{Composer, Outgoing};
use super::live::use_live_session;
use super::view::Transcript;
use crate::host::use_host;
use crate::i18n::t;
use crate::remote::RemoteSessionBadge;
use crate::share::ShareSessionButton;
use crate::stats::view::StatisticsView;
use crate::trajectory::view::TrajectoryView;
use crate::workspace::WorkspacePanel;
use components::icon::{Icon, IconType};

/// One session, live: the transcript follows it and the composer sends to
/// it. A chat offers the quick-answer toggle; a project session doesn't.
#[component]
pub fn SessionPage(session_id: ReadSignal<String>, #[props(default)] chat: bool) -> Element {
    let host = use_host();
    let live = use_live_session(session_id);
    let busy = live.state.read().running;
    let send_host = host.clone();
    let mut panel = use_signal(|| false);
    let focus = crate::shell::prefs::use_shell_prefs().focus;
    let browser = use_memo(move || live.state.read().browser.clone());
    let mut tab = use_signal(|| 0u8);
    rsx! {
        div { class: "flex h-full min-h-0 flex-1",
            div { class: "relative flex h-full min-h-0 min-w-0 flex-1 flex-col",
                if !panel() {
                    button {
                        class: "absolute right-3 top-2 z-10 inline-flex size-8 items-center justify-center rounded-md text-muted-foreground hover:bg-accent",
                        "aria-label": t("workspace.panel.open"),
                        title: t("workspace.panel.open"),
                        onclick: move |_| panel.set(true),
                        Icon { icon: IconType::PanelRight, class: "size-4" }
                    }
                }
                div { class: "flex flex-none items-center gap-2 pl-3 pr-12 pt-2",
                    div { class: "flex items-center gap-1", role: "tablist",
                        for (on , key) in [(0u8, "session.sessionTabs.chat"), (1, "session.sessionTabs.trajectory"), (2, "session.sessionTabs.statistics")] {
                            button {
                                key: "{key}",
                                role: "tab",
                                "aria-selected": tab() == on,
                                class: if tab() == on { "inline-flex h-7 items-center rounded-md bg-accent px-2.5 text-xs font-medium" } else { "inline-flex h-7 items-center rounded-md px-2.5 text-xs font-medium text-muted-foreground hover:bg-accent/60" },
                                onclick: move |_| tab.set(on),
                                {t(key)}
                            }
                        }
                    }
                    div { class: "ml-auto flex min-w-0 items-center gap-2",
                        RemoteSessionBadge { key: "{session_id}", session_id, running: busy }
                        ShareSessionButton { key: "{session_id}", session_id }
                    }
                }
                if tab() == 1 {
                    TrajectoryView { key: "{session_id}", session_id }
                } else if tab() == 2 {
                    StatisticsView { key: "{session_id}", session_id }
                } else {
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
            if panel() && !focus() {
                div { class: "fixed inset-0 z-30 flex md:static md:inset-auto md:z-auto",
                    WorkspacePanel {
                        key: "{session_id}",
                        session_id,
                        browser,
                        onclose: move |_| panel.set(false),
                    }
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
