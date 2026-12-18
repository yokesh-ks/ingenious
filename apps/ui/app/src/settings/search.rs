//! Settings → Search (PRD 2.0 §7, #468): the user's own SearXNG instance,
//! which every web search goes to, and which of its engines searches use.

use dioxus::prelude::*;
use protocol::types::{
    SaveSearchInstance, SearchEngine, SearchEngines, SearchHistoryEntry, SetSearchEngine,
};

use super::{Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY, Toggle, use_load};
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::shell::encode;

// i18n: not translatable (API path)
const PATH: &str = "/api/settings/search";

/// The route that turns engine `name` on or off.
pub fn engine_path(name: &str) -> String {
    format!("{PATH}/engines/{}", encode(name))
}

/// The engines whose name, shortcut or category holds `filter`, in their
/// order, ignoring case.
pub fn matching(engines: &[SearchEngine], filter: &str) -> Vec<SearchEngine> {
    let filter = filter.trim().to_lowercase();
    engines
        .iter()
        .filter(|e| {
            filter.is_empty()
                || e.name.to_lowercase().contains(&filter)
                || e.shortcut.to_lowercase() == filter
                || e.categories.iter().any(|c| c.to_lowercase() == filter)
        })
        .cloned()
        .collect()
}

/// The Search settings page.
#[component]
pub fn SearchSection() -> Element {
    let (saved, _) = use_load::<SearchEngines>(PATH);
    match &*saved.read() {
        Load::Reading => rsx! {
            p { class: "text-sm text-muted-foreground", {t("common.loading")} }
        },
        Load::Failed(why) => rsx! { Failure { text: Some(why.clone()) } },
        Load::Ready(list) => rsx! {
            SearchForm { list: list.clone() }
            SearchHistory {}
        },
    }
}

const HISTORY: &str = "/api/search-history";

/// A kind of search as the user reads it.
pub fn kind_label(kind: &str) -> String {
    t(match kind {
        "images" => "settings.search.historyImages",
        "videos" => "settings.search.historyVideos",
        _ => "settings.search.historyWeb",
    })
}

/// The searches kept on this machine (issue #471), to browse and clear.
#[component]
fn SearchHistory() -> Element {
    let (loaded, _) = use_load::<Vec<SearchHistoryEntry>>(HISTORY);
    let host = use_host();
    let mut removed = use_signal(Vec::<i64>::new);
    let mut cleared = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let clear_host = host.clone();
    let clear = use_callback(move |_: ()| {
        let host = clear_host.clone();
        spawn(async move {
            match host.delete(HISTORY).await {
                Ok(_) => {
                    cleared.set(true);
                    error.set(None);
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    });
    let forget = use_callback(move |id: i64| {
        let host = host.clone();
        spawn(async move {
            match host.delete(&format!("{HISTORY}/{id}")).await {
                Ok(_) => removed.write().push(id),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    });
    let entries: Vec<SearchHistoryEntry> = match &*loaded.read() {
        Load::Ready(list) if !cleared() => list
            .iter()
            .filter(|entry| !removed.read().contains(&entry.id))
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    rsx! {
        section { class: "mt-8 space-y-3", "data-testid": "search-history",
            div { class: "flex items-center justify-between gap-2",
                h3 { class: "text-sm font-medium", {t("settings.search.history")} }
                if !entries.is_empty() {
                    button { r#type: "button", class: OUTLINE, onclick: move |_| clear.call(()),
                        {t("settings.search.historyClear")}
                    }
                }
            }
            p { class: "text-sm text-muted-foreground", {t("settings.search.historyHint")} }
            if let Some(why) = error() {
                p { role: "alert", class: "text-sm text-destructive", "{why}" }
            }
            if let Load::Failed(why) = &*loaded.read() {
                Failure { text: Some(why.clone()) }
            }
            if entries.is_empty() {
                p { class: "text-sm text-muted-foreground", {t("settings.search.historyEmpty")} }
            } else {
                ul { class: "divide-y rounded-md border text-sm",
                    for entry in entries {
                        li { key: "{entry.id}", class: "flex items-center gap-3 px-3 py-2",
                            span { class: "min-w-0 flex-1 truncate", "{entry.query}" }
                            span { class: "text-xs text-muted-foreground", {kind_label(&entry.kind)} }
                            span { class: "text-xs text-muted-foreground", {crate::i18n::relative(entry.at)} }
                            button {
                                r#type: "button",
                                class: GHOST,
                                aria_label: t("settings.search.historyForget"),
                                title: t("settings.search.historyForget"),
                                onclick: {
                                    let id = entry.id;
                                    move |_| forget.call(id)
                                },
                                {t("settings.search.historyForget")}
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SearchForm(list: SearchEngines) -> Element {
    let host = use_host();
    let mut current = use_signal(|| list.clone());
    let mut url = use_signal(|| list.url.clone().unwrap_or_default());
    let mut filter = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let save_host = host.clone();
    let save = use_callback(move |address: String| {
        let host = save_host.clone();
        busy.set(true);
        spawn(async move {
            let body = SaveSearchInstance { url: address };
            match host.put::<_, SearchEngines>(PATH, &body).await {
                Ok(list) => {
                    url.set(list.url.clone().unwrap_or_default());
                    current.set(list);
                    error.set(None);
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    });
    let toggle = use_callback(move |(name, enabled): (String, bool)| {
        let host = host.clone();
        spawn(async move {
            match host
                .put::<_, SearchEngines>(&engine_path(&name), &SetSearchEngine { enabled })
                .await
            {
                Ok(list) => {
                    current.set(list);
                    error.set(None);
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    });

    let now = current();
    let shown = matching(&now.engines, &filter());
    let on = now.engines.iter().filter(|e| e.enabled).count();

    rsx! {
        p { class: "text-sm text-muted-foreground", {t("settings.search.description")} }
        form {
            class: "flex flex-col gap-2",
            onsubmit: move |e: FormEvent| {
                e.prevent_default();
                save.call(url());
            },
            label { r#for: "search-instance", class: "text-sm font-medium", {t("settings.search.instance")} }
            div { class: "flex gap-2",
                input {
                    id: "search-instance",
                    class: INPUT,
                    r#type: "url",
                    // i18n: not translatable (an address).
                    placeholder: "http://localhost:8888",
                    value: "{url}",
                    oninput: move |e| url.set(e.value()),
                }
                button { r#type: "submit", class: PRIMARY, disabled: busy(), {t("common.save")} }
            }
            p { class: "text-xs text-muted-foreground", {t("settings.search.instanceHint")} }
        }
        Failure { text: error() }
        if let Some(problem) = now.problem.clone() {
            p { role: "alert", class: "text-sm text-destructive",
                {tf("settings.search.unreachable", &[("reason", &problem)])}
            }
        }
        if now.url.is_some() && !now.engines.is_empty() {
            section { class: "flex flex-col gap-2",
                div { class: "flex items-center justify-between gap-2",
                    h3 { class: "text-sm font-medium",
                        {tf("settings.search.enginesOn", &[("on", &on.to_string()), ("total", &now.engines.len().to_string())])}
                    }
                    input {
                        class: "{INPUT} max-w-56",
                        r#type: "search",
                        placeholder: t("settings.search.filter"),
                        "aria-label": t("settings.search.filter"),
                        value: "{filter}",
                        oninput: move |e| filter.set(e.value()),
                    }
                }
                ul { class: "flex flex-col divide-y rounded-md border",
                    for engine in shown {
                        li { key: "{engine.name}", class: "flex items-center gap-3 px-3 py-2",
                            div { class: "flex min-w-0 flex-1 flex-col",
                                span { class: "text-sm", "{engine.name}" }
                                span { class: "text-xs text-muted-foreground",
                                    if !engine.shortcut.is_empty() {
                                        "!{engine.shortcut} · "
                                    }
                                    {engine.categories.join(", ")}
                                }
                            }
                            Toggle {
                                checked: engine.enabled,
                                label: engine.name.clone(),
                                onchange: {
                                    let name = engine.name.clone();
                                    move |enabled| toggle.call((name.clone(), enabled))
                                },
                            }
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

    fn engine(name: &str, shortcut: &str, category: &str) -> SearchEngine {
        SearchEngine {
            name: name.into(),
            shortcut: shortcut.into(),
            categories: vec![category.into()],
            enabled: true,
            changed: false,
        }
    }

    #[test]
    fn engines_are_found_by_name_shortcut_or_category() {
        let all = [
            engine("google", "go", "general"),
            engine("arxiv", "arx", "science"),
            engine("google images", "goi", "images"),
        ];
        let names = |filter: &str| {
            matching(&all, filter)
                .into_iter()
                .map(|e| e.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(""), ["google", "arxiv", "google images"]);
        assert_eq!(names("GOOGLE"), ["google", "google images"]);
        assert_eq!(names("arx"), ["arxiv"]);
        assert_eq!(names("science"), ["arxiv"]);
        assert_eq!(
            engine_path("google images"),
            "/api/settings/search/engines/google%20images"
        );
    }

    #[test]
    fn each_search_kind_has_a_label() {
        assert_eq!(kind_label("images"), "Images");
        assert_eq!(kind_label("videos"), "Videos");
        assert_eq!(kind_label("web"), "Web");
    }
}
