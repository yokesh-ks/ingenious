//! What a bot has learned (PRD 2.0 §9, #531): its profile of the user,
//! which its sessions are told, the memory entries its sessions saved, each
//! with Edit and Delete, and a search of what was said in its sessions.

use dioxus::prelude::*;
use protocol::types::{BotMemory, BotSessionMatch, SaveBotProfile};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::rules::EntryRow;
use crate::settings::{Failure, INPUT, Load, OUTLINE, PRIMARY, use_load};
use crate::shell::encode;

const SMALL: &str = "text-xs text-muted-foreground";
const TEXTAREA: &str = "min-h-24 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";

/// The path of bot `id`'s memory and its entries.
pub fn memory_path(id: &str) -> String {
    // i18n: not translatable (host paths).
    format!("/api/bots/{}/memory", encode(id))
}

/// The path that saves bot `id`'s profile.
pub fn profile_path(id: &str) -> String {
    // i18n: not translatable (host paths).
    format!("/api/bots/{}/profile", encode(id))
}

/// The path that searches bot `id`'s sessions for `query`.
pub fn search_path(id: &str, query: &str) -> String {
    // i18n: not translatable (host paths).
    format!(
        "/api/bots/{}/sessions/search?q={}",
        encode(id),
        encode(query.trim())
    )
}

#[component]
pub fn BotMemorySection(bot_id: String) -> Element {
    let host = use_host();
    let (memory, again) = use_load::<BotMemory>(memory_path(&bot_id));
    let mut profile = use_signal(|| None::<String>);
    let mut saving = use_signal(|| false);
    let mut saved = use_signal(|| false);
    let failure = use_signal(|| None::<String>);
    let mut query = use_signal(String::new);
    let mut found = use_signal(|| None::<Vec<BotSessionMatch>>);
    let mut searching = use_signal(|| false);

    let shown_profile = match (profile(), memory()) {
        (Some(draft), _) => draft,
        (None, Load::Ready(memory)) => memory.profile,
        _ => String::new(),
    };
    let count = match memory() {
        Load::Ready(memory) => memory.entries.len(),
        _ => 0,
    };
    let save_host = host.clone();
    let save_path = profile_path(&bot_id);
    let save = move |e: FormEvent| {
        e.prevent_default();
        let host = save_host.clone();
        let path = save_path.clone();
        let body = SaveBotProfile {
            profile: profile().unwrap_or_default(),
        };
        let mut failure = failure;
        let mut again = again;
        spawn(async move {
            saving.set(true);
            saved.set(false);
            failure.set(None);
            match host.put::<_, BotMemory>(&path, &body).await {
                Ok(_) => {
                    profile.set(None);
                    saved.set(true);
                    again += 1;
                }
                Err(e) => failure.set(Some(host_error(&e))),
            }
            saving.set(false);
        });
    };
    let search_id = bot_id.clone();
    let search = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let path = search_path(&search_id, &query());
        let mut failure = failure;
        spawn(async move {
            searching.set(true);
            failure.set(None);
            match host.get::<Vec<BotSessionMatch>>(&path).await {
                Ok(hits) => found.set(Some(hits)),
                Err(e) => failure.set(Some(host_error(&e))),
            }
            searching.set(false);
        });
    };
    let base = memory_path(&bot_id);
    rsx! {
        details { class: "border-b px-4 py-2 text-sm",
            summary { class: "cursor-pointer select-none font-medium",
                {tf("bots.memory.title", &[("count", &count.to_string())])}
            }
            div { class: "flex flex-col gap-3 pt-2",
                p { class: SMALL, {t("bots.memory.about")} }
                Failure { text: failure() }
                form { class: "flex flex-col gap-2", onsubmit: save,
                    label { class: "text-xs font-medium", r#for: "bot-profile", {t("bots.memory.profile")} }
                    textarea {
                        id: "bot-profile",
                        class: TEXTAREA,
                        placeholder: t("bots.memory.profileHint"),
                        value: "{shown_profile}",
                        oninput: move |e| {
                            saved.set(false);
                            profile.set(Some(e.value()));
                        },
                    }
                    div { class: "flex items-center gap-2",
                        button {
                            r#type: "submit",
                            class: PRIMARY,
                            disabled: saving() || profile().is_none(),
                            {t("bots.memory.saveProfile")}
                        }
                        if saved() {
                            span { class: SMALL, {t("bots.memory.profileSaved")} }
                        }
                    }
                }
                div { class: "flex flex-col gap-1",
                    h4 { class: "text-xs font-medium", {t("bots.memory.entries")} }
                    match memory() {
                        Load::Reading => rsx! { p { class: SMALL, {t("common.loading")} } },
                        Load::Failed(text) => rsx! { Failure { text } },
                        Load::Ready(memory) if memory.entries.is_empty() => rsx! {
                            p { class: SMALL, {t("bots.memory.none")} }
                        },
                        Load::Ready(memory) => rsx! {
                            ul { class: "flex flex-col divide-y",
                                for entry in memory.entries {
                                    EntryRow { key: "{entry.id}", entry, failure, again, base: Some(base.clone()) }
                                }
                            }
                        },
                    }
                }
                form { class: "flex flex-col gap-2", onsubmit: search,
                    label { class: "text-xs font-medium", r#for: "bot-search", {t("bots.memory.search")} }
                    div { class: "flex gap-2",
                        input {
                            id: "bot-search",
                            class: INPUT,
                            placeholder: t("bots.memory.searchHint"),
                            value: "{query}",
                            oninput: move |e| query.set(e.value()),
                        }
                        button {
                            r#type: "submit",
                            class: OUTLINE,
                            disabled: searching() || query().trim().is_empty(),
                            {t("bots.memory.find")}
                        }
                    }
                    if let Some(hits) = found() {
                        if hits.is_empty() {
                            p { class: SMALL, {t("bots.memory.noMatches")} }
                        } else {
                            ul { class: "flex flex-col gap-1",
                                for hit in hits {
                                    MatchRow { key: "{hit.session_id}", hit }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn MatchRow(hit: BotSessionMatch) -> Element {
    let path = hit.path.clone();
    rsx! {
        li {
            button {
                r#type: "button",
                class: "flex w-full flex-col rounded-md border px-2 py-1.5 text-left hover:bg-muted",
                onclick: move |_| {
                    if let Ok(route) = path.parse::<Route>() {
                        navigator().push(route);
                    }
                },
                span { class: "truncate font-medium", "{hit.title}" }
                span { class: "truncate {SMALL}",
                    for part in hit.excerpt {
                        if part.hit {
                            mark { class: "rounded-sm bg-primary/15 text-foreground", "{part.text}" }
                        } else {
                            "{part.text}"
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bot_s_memory_has_its_paths() {
        assert_eq!(memory_path("b 1"), "/api/bots/b%201/memory");
        assert_eq!(profile_path("b1"), "/api/bots/b1/profile");
        assert_eq!(
            search_path("b1", " release train "),
            "/api/bots/b1/sessions/search?q=release%20train"
        );
    }
}
