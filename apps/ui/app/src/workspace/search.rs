//! A search of the text in the folder's files.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{SearchMatch, SearchResults};

use super::with_query;
use crate::host::use_host;
use crate::i18n::{count, t, tn};
use crate::messages::host_error;

/// Matches grouped under their file, in the order they came.
pub fn by_file(matches: &[SearchMatch]) -> Vec<(String, Vec<SearchMatch>)> {
    let mut groups: Vec<(String, Vec<SearchMatch>)> = Vec::new();
    for found in matches {
        match groups.last_mut() {
            Some((path, list)) if *path == found.path => list.push(found.clone()),
            _ => groups.push((found.path.clone(), vec![found.clone()])),
        }
    }
    groups
}

#[derive(Clone, Debug, PartialEq)]
enum Found {
    Nothing,
    Searching,
    Done(SearchResults),
    Failed(String),
}

/// The search box and its results. `onopen` gets the matching file's path.
#[component]
pub fn FileSearch(base: String, onopen: EventHandler<String>) -> Element {
    let host = use_host();
    let mut query = use_signal(String::new);
    let mut found = use_signal(|| Found::Nothing);

    let mut run = move |_| {
        let q = query().trim().to_string();
        if q.is_empty() {
            return;
        }
        let host = host.clone();
        let url = with_query(&format!("{base}/search"), "q", &q);
        found.set(Found::Searching);
        spawn(async move {
            match host.get::<SearchResults>(&url).await {
                Ok(results) => found.set(Found::Done(results)),
                Err(e) => found.set(Found::Failed(host_error(&e))),
            }
        });
    };

    rsx! {
        div { class: "flex flex-col",
            form {
                class: "flex items-center gap-2 border-b border-border px-2 py-2",
                role: "search",
                onsubmit: move |e| {
                    e.prevent_default();
                    run(());
                },
                Icon { icon: IconType::Search, class: "size-4 shrink-0 text-muted-foreground" }
                input {
                    class: "h-7 min-w-0 flex-1 bg-transparent text-sm outline-none",
                    r#type: "search",
                    placeholder: t("workspace.search.placeholder"),
                    "aria-label": t("workspace.search.placeholder"),
                    value: "{query}",
                    oninput: move |e| query.set(e.value()),
                }
            }
            match found() {
                Found::Nothing => rsx! {},
                Found::Searching => rsx! {
                    p { class: "px-3 py-2 text-xs text-muted-foreground", role: "status", {t("workspace.search.searching")} }
                },
                Found::Failed(why) => rsx! {
                    p { class: "px-3 py-2 text-xs text-destructive", role: "alert", "{why}" }
                },
                Found::Done(results) => rsx! {
                    Results { results, onopen }
                },
            }
        }
    }
}

#[component]
fn Results(results: SearchResults, onopen: EventHandler<String>) -> Element {
    if results.matches.is_empty() {
        return rsx! {
            p { class: "px-3 py-2 text-xs text-muted-foreground", role: "status", {t("workspace.search.none")} }
        };
    }
    let total = results.matches.len();
    let groups = by_file(&results.matches);
    let (n, files) = (count(total as u64), count(groups.len() as u64));
    let vars = [("count", n.as_str()), ("files", files.as_str())];
    let summary = tn("workspace.search.summary", total as i64, &vars);
    rsx! {
        p { class: "px-3 pt-2 text-xs text-muted-foreground", role: "status", "{summary}" }
        if results.truncated {
            p { class: "px-3 text-xs text-muted-foreground", {t("workspace.search.truncated")} }
        }
        ul { class: "py-1",
            for (path, lines) in groups {
                li { key: "{path}", class: "py-1",
                    p { class: "truncate px-3 font-mono text-xs font-medium", title: "{path}", "{path}" }
                    for found in lines {
                        button {
                            key: "{found.line}",
                            class: "flex w-full gap-2 px-3 py-0.5 text-left text-xs hover:bg-accent/60",
                            onclick: {
                                let path = found.path.clone();
                                move |_| onopen.call(path.clone())
                            },
                            span { class: "w-10 shrink-0 text-right tabular-nums text-muted-foreground", "{found.line}" }
                            span { class: "truncate font-mono", "{found.text}" }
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
    use dioxus::dioxus_core::VirtualDom;

    fn hit(path: &str, line: u32) -> SearchMatch {
        SearchMatch {
            path: path.into(),
            line,
            text: format!("line {line}"),
        }
    }

    #[test]
    fn matches_group_under_their_file() {
        let groups = by_file(&[hit("a", 1), hit("a", 4), hit("b", 2)]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0, "a");
        assert_eq!(groups[0].1.len(), 2);
        assert_eq!(groups[1].1[0].line, 2);
    }

    #[test]
    fn results_list_each_line_to_open() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                Results {
                    results: SearchResults {
                        matches: vec![hit("src/main.rs", 3)],
                        truncated: false,
                    },
                    onopen: |_| {},
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("src/main.rs"), "{html}");
        assert!(html.contains("line 3"), "{html}");
    }

    #[test]
    fn no_results_say_so() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                Results {
                    results: SearchResults { matches: vec![], truncated: false },
                    onopen: |_| {},
                }
            }
        });
        dom.rebuild_in_place();
        assert!(dioxus_ssr::render(&dom).contains(&t("workspace.search.none")));
    }
}
