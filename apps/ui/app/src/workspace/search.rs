//! A search of the text in the folder's files.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{SearchMatch, SearchResults};

use super::with_query;
use crate::host::use_host;
use crate::i18n::{count, t, tn};
use crate::messages::host_error;
use crate::views::virtual_list::VirtualList;

/// The file a match is in, named with its workspace repository when it is
/// not in the folder's own (#502).
pub fn file_label(found: &SearchMatch) -> String {
    match &found.repository {
        Some(repository) => format!("{repository}: {}", found.path),
        None => found.path.clone(),
    }
}

/// Matches grouped under their file, in the order they came.
pub fn by_file(matches: &[SearchMatch]) -> Vec<(String, Vec<SearchMatch>)> {
    let mut groups: Vec<(String, Vec<SearchMatch>)> = Vec::new();
    for found in matches {
        let label = file_label(found);
        match groups.last_mut() {
            Some((path, list)) if *path == label => list.push(found.clone()),
            _ => groups.push((label, vec![found.clone()])),
        }
    }
    groups
}

/// One line of the results: a file's name, or a match under it.
#[derive(Clone, Debug, PartialEq)]
pub enum ResultRow {
    File(String),
    Hit(SearchMatch),
}

impl ResultRow {
    fn key(&self) -> String {
        match self {
            Self::File(path) => format!("f:{path}"),
            Self::Hit(found) => format!("h:{}:{}", file_label(found), found.line),
        }
    }
}

/// The results as one flat list, so only the lines in view render.
pub fn result_rows(matches: &[SearchMatch]) -> Vec<ResultRow> {
    let mut rows = Vec::with_capacity(matches.len() + 8);
    for (path, lines) in by_file(matches) {
        rows.push(ResultRow::File(path));
        rows.extend(lines.into_iter().map(ResultRow::Hit));
    }
    rows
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
    // The newest search; an older answer that arrives late is dropped.
    let mut asked = use_signal(|| 0u64);

    let mut run = move |_| {
        let q = query().trim().to_string();
        if q.is_empty() {
            return;
        }
        let host = host.clone();
        let url = with_query(&format!("{base}/search"), "q", &q);
        found.set(Found::Searching);
        asked += 1;
        let this = asked();
        spawn(async move {
            let answer = match host.get::<SearchResults>(&url).await {
                Ok(results) => Found::Done(results),
                Err(e) => Found::Failed(host_error(&e)),
            };
            if *asked.peek() == this {
                found.set(answer);
            }
        });
    };

    rsx! {
        div { class: "flex h-full min-h-0 flex-col",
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
    let files = by_file(&results.matches).len();
    let (n, files) = (count(total as u64), count(files as u64));
    let vars = [("count", n.as_str()), ("files", files.as_str())];
    let summary = tn("workspace.search.summary", total as i64, &vars);
    let rows = use_memo(use_reactive!(|results| result_rows(&results.matches)));
    let size = use_memo(move || rows.read().len());
    rsx! {
        VirtualList {
            class: "min-h-0 flex-1",
            content_class: "py-1",
            label: t("workspace.tab.search"),
            estimate: 22.0,
            count: size,
            key_of: move |i: usize| rows.read().get(i).map(ResultRow::key).unwrap_or_default(),
            row: move |i: usize| match rows.read().get(i).cloned() {
                Some(ResultRow::File(path)) => rsx! {
                    p { class: "truncate px-3 pt-1 font-mono text-xs font-medium", title: "{path}", "{path}" }
                },
                Some(ResultRow::Hit(found)) if found.repository.is_some() => rsx! {
                    // A file in another workspace repository cannot open here.
                    p { class: "flex w-full gap-2 px-3 py-0.5 text-xs",
                        span { class: "w-10 shrink-0 text-right tabular-nums text-muted-foreground", "{found.line}" }
                        span { class: "truncate font-mono", "{found.text}" }
                    }
                },
                Some(ResultRow::Hit(found)) => rsx! {
                    button {
                        class: "flex w-full gap-2 px-3 py-0.5 text-left text-xs hover:bg-accent/60",
                        onclick: {
                            let path = found.path.clone();
                            move |_| onopen.call(path.clone())
                        },
                        span { class: "w-10 shrink-0 text-right tabular-nums text-muted-foreground", "{found.line}" }
                        span { class: "truncate font-mono", "{found.text}" }
                    }
                },
                None => rsx! {},
            },
            header: rsx! {
                p { class: "px-3 pt-1 text-xs text-muted-foreground", role: "status", "{summary}" }
                if results.truncated {
                    p { class: "px-3 text-xs text-muted-foreground", {t("workspace.search.truncated")} }
                }
            },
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
            repository: None,
        }
    }

    #[test]
    fn a_match_in_another_workspace_repository_is_grouped_under_its_name() {
        let mut other = hit("a", 3);
        other.repository = Some("lib".into());
        let groups = by_file(&[hit("a", 1), other]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[1].0, "lib: a");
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
    fn results_flatten_to_one_row_per_file_and_match() {
        let rows = result_rows(&[hit("a", 1), hit("a", 4), hit("b", 2)]);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0], ResultRow::File("a".into()));
        assert_eq!(rows[3], ResultRow::File("b".into()));
    }

    #[test]
    fn thousands_of_matches_render_only_the_lines_in_view() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                Results {
                    results: SearchResults {
                        matches: (1..=5_000).map(|n| hit(&format!("f{}", n / 50), n)).collect(),
                        truncated: true,
                    },
                    onopen: |_| {},
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let shown = html.matches("tabular-nums").count();
        assert!(shown > 0 && shown < 200, "{shown} lines rendered");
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
