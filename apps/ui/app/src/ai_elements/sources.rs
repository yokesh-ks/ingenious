//! Sources and Inline Citation (PRD 2.0 §19.1, Issue #443): the web pages
//! an answer rests on, listed by title and host under the answer, and a
//! `[n]` in the text drawn as a numbered link to the nth of them.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::i18n::{t, tn};
use crate::markdown::{Block, Inline, is_web, parse};

/// A page an answer cites.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    pub title: String,
}

impl Source {
    /// The page's host without `www.`.
    pub fn host(&self) -> String {
        host_of(&self.url)
    }
}

/// The host of a web address, without `www.`.
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    host.trim_start_matches("www.").to_owned()
}

fn add(sources: &mut Vec<Source>, url: &str, title: &str) {
    if !is_web(url) || sources.iter().any(|s| s.url == url) {
        return;
    }
    let title = title.trim();
    sources.push(Source {
        url: url.to_owned(),
        title: if title.is_empty() || title == url {
            host_of(url)
        } else {
            title.to_owned()
        },
    });
}

fn inline_links(runs: &[Inline], sources: &mut Vec<Source>) {
    for run in runs {
        match run {
            Inline::Link { href, children } => {
                add(sources, href, &crate::markdown::plain(children));
            }
            Inline::Strong(runs) | Inline::Emphasis(runs) | Inline::Strike(runs) => {
                inline_links(runs, sources)
            }
            _ => {}
        }
    }
}

fn block_links(blocks: &[Block], sources: &mut Vec<Source>) {
    for block in blocks {
        match block {
            Block::Paragraph(runs) | Block::Heading(_, runs) => inline_links(runs, sources),
            Block::Quote(blocks) => block_links(blocks, sources),
            Block::List { items, .. } => {
                for item in items {
                    block_links(&item.blocks, sources);
                }
            }
            Block::Table { head, rows, .. } => {
                for cell in head.iter().chain(rows.iter().flatten()) {
                    inline_links(cell, sources);
                }
            }
            Block::Code { .. } | Block::Rule => {}
        }
    }
}

/// The pages an answer rests on: those the agent fetched for it, by
/// address and the page's own title when it had one, then the web links in
/// its text, each once and in that order.
pub fn collect(text: &str, fetched: &[(String, String)]) -> Vec<Source> {
    let mut sources = Vec::new();
    let mut titled = Vec::new();
    for (url, title) in fetched {
        add(&mut sources, url, title);
        if !title.trim().is_empty() {
            titled.push(url.as_str());
        }
    }
    let mut linked = Vec::new();
    block_links(&parse(text), &mut linked);
    for source in linked {
        match sources.iter_mut().find(|s| s.url == source.url) {
            // A link's own words name the page better than its host, but
            // not better than the page's own title.
            Some(known) if !titled.contains(&known.url.as_str()) => known.title = source.title,
            Some(_) => {}
            None => sources.push(source),
        }
    }
    sources
}

/// One piece of text split at its citations: `Ok(text)` or `Err(n)` for a
/// `[n]` that names one of `count` sources.
pub fn split_citations(text: &str, count: usize) -> Vec<Result<&str, usize>> {
    let mut parts = Vec::new();
    let mut rest = text;
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'['
            && let Some(close) = text[i + 1..].find(']')
        {
            let inner = &text[i + 1..i + 1 + close];
            if let Ok(n) = inner.parse::<usize>()
                && (1..=count).contains(&n)
                && inner.chars().all(|c| c.is_ascii_digit())
            {
                if start < i {
                    parts.push(Ok(&text[start..i]));
                }
                parts.push(Err(n));
                i += close + 2;
                start = i;
                continue;
            }
        }
        i += 1;
    }
    if start < text.len() {
        rest = &text[start..];
        parts.push(Ok(rest));
    }
    let _ = rest;
    parts
}

/// A numbered link to a source, raised above the line.
#[component]
pub fn InlineCitation(number: usize, source: Source) -> Element {
    let host = source.host();
    let label = format!("{} · {host}", source.title);
    rsx! {
        a {
            "data-slot": "inline-citation",
            href: "{source.url}",
            target: "_blank",
            rel: "noopener noreferrer",
            title: "{label}",
            aria_label: "{label}",
            class: "mx-0.5 inline-flex h-4 min-w-4 -translate-y-1 items-center justify-center rounded-full bg-muted px-1 align-baseline text-[10px] font-medium text-muted-foreground no-underline hover:bg-accent hover:text-foreground",
            "{number}"
        }
    }
}

/// The list under an answer, folded to its count until opened.
#[component]
pub fn Sources(sources: Vec<Source>, #[props(default)] open: bool) -> Element {
    let mut open = use_signal(|| open);
    let count = sources.len();
    let heading = tn("aiElements.sources.used", count as i64, &[]);
    rsx! {
        div { "data-slot": "sources", class: "mt-2 flex flex-col gap-1 text-xs",
            button {
                r#type: "button",
                aria_expanded: if open() { "true" } else { "false" },
                class: "flex items-center gap-1.5 self-start text-muted-foreground hover:text-foreground",
                onclick: move |_| open.set(!open()),
                Icon { icon: IconType::Globe, class: "size-3.5" }
                span { "{heading}" }
                Icon { icon: if open() { IconType::ChevronUp } else { IconType::ChevronDown }, class: "size-3.5" }
            }
            if open() {
                ol { aria_label: t("aiElements.sources.title"), class: "flex flex-col gap-1 pl-1",
                    for (i, source) in sources.into_iter().enumerate() {
                        li { key: "{source.url}", class: "flex min-w-0 items-baseline gap-2",
                            span { class: "w-4 shrink-0 text-right text-muted-foreground", "{i + 1}" }
                            a {
                                href: "{source.url}",
                                target: "_blank",
                                rel: "noopener noreferrer",
                                class: "min-w-0 truncate text-foreground underline-offset-2 hover:underline",
                                "{source.title}"
                            }
                            span { class: "shrink-0 text-muted-foreground", {source.host()} }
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
    fn hosts_drop_www_and_paths() {
        assert_eq!(
            host_of("https://www.rust-lang.org/learn?x=1"),
            "rust-lang.org"
        );
        assert_eq!(host_of("http://docs.rs"), "docs.rs");
    }

    #[test]
    fn sources_are_the_fetched_pages_then_the_links_each_once() {
        let text = "See [the Rust book](https://doc.rust-lang.org/book/) and <https://docs.rs/serde>.\n\nAlso [a file](src/main.rs) and [again](https://doc.rust-lang.org/book/).";
        let fetched = vec![
            ("https://docs.rs/serde".to_owned(), String::new()),
            ("https://example.com/a".to_owned(), String::new()),
            (
                "https://serde.rs/".to_owned(),
                "Overview · Serde".to_owned(),
            ),
        ];
        let sources = collect(text, &fetched);
        let urls: Vec<_> = sources.iter().map(|s| s.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://docs.rs/serde",
                "https://example.com/a",
                "https://serde.rs/",
                "https://doc.rust-lang.org/book/"
            ]
        );
        assert_eq!(sources[1].title, "example.com");
        assert_eq!(sources[2].title, "Overview · Serde");
        assert_eq!(sources[3].title, "the Rust book");
    }

    #[test]
    fn only_numbers_that_name_a_source_are_citations() {
        let parts = split_citations("Rust is fast [1] and safe [2][9]. See [note].", 2);
        assert_eq!(
            parts,
            [
                Ok("Rust is fast "),
                Err(1),
                Ok(" and safe "),
                Err(2),
                Ok("[9]. See [note].")
            ]
        );
        assert_eq!(split_citations("[1]", 0), [Ok("[1]")]);
    }
}
