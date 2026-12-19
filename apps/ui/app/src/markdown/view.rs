//! The Markdown view and its code card. Every node is an element; nothing
//! is set as inner HTML, so a message cannot add markup to the page.

use components::icon::{Check, Copy, Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{HighlightRequest, HighlightToken, Highlighted};
use transport::Host;
use tw_merge::tw_merge;

use super::{Align, Block, FileTarget, Inline, Item, file_link, is_web, parse};
use crate::ai_elements::file_tree::{self, FileTree};
use crate::ai_elements::sources::{InlineCitation, Source, split_citations};
use crate::i18n::t;

const LINK: &str = "text-primary underline underline-offset-2";

/// Where links in a message lead: the folder relative file links start
/// from, and what opens a file. Without an opener, file links stay text.
#[derive(Clone, PartialEq)]
struct Links {
    base_dir: String,
    open_file: Option<EventHandler<FileTarget>>,
    /// The pages a `[n]` in the text cites, first as 1.
    citations: Vec<Source>,
}

/// Renders untrusted Markdown: GitHub-flavoured, raw HTML shown as text,
/// links only to the web (in a new tab) and to project files, fenced code
/// as code cards. The text is read again only when it changes.
#[component]
pub fn Markdown(
    text: ReadSignal<String>,
    #[props(default)] class: String,
    /// The folder relative links start from; the project's top by default.
    #[props(default)]
    base_dir: String,
    open_file: Option<EventHandler<FileTarget>>,
    /// The sources the answer cites; `[n]` in its text links to the nth.
    #[props(default)]
    citations: Vec<Source>,
) -> Element {
    let blocks = use_memo(move || parse(&text.read()));
    let links = Links {
        base_dir,
        open_file,
        citations,
    };
    let body = blocks.read();
    let nodes = body.iter().map(|block| render_block(block, &links));
    rsx! {
        div { class: tw_merge!("markdown text-sm leading-6 break-words", class),
            {nodes}
        }
    }
}

fn render_block(block: &Block, links: &Links) -> Element {
    match block {
        Block::Paragraph(runs) => rsx! {
            p { class: "my-2 first:mt-0 last:mb-0", {render_inlines(runs, links)} }
        },
        Block::Heading(level, runs) => {
            let body = render_inlines(runs, links);
            match level {
                1 => rsx! { h1 { class: "mt-4 mb-2 text-xl font-semibold", {body} } },
                2 => rsx! { h2 { class: "mt-4 mb-2 text-lg font-semibold", {body} } },
                3 => rsx! { h3 { class: "mt-3 mb-1.5 text-base font-semibold", {body} } },
                4 => rsx! { h4 { class: "mt-3 mb-1 font-semibold", {body} } },
                5 => rsx! { h5 { class: "mt-2 mb-1 font-semibold", {body} } },
                _ => rsx! { h6 { class: "mt-2 mb-1 font-semibold text-muted-foreground", {body} } },
            }
        }
        Block::Quote(blocks) => rsx! {
            blockquote { class: "my-2 border-l-2 border-border pl-3 text-muted-foreground",
                {blocks.iter().map(|b| render_block(b, links))}
            }
        },
        Block::List {
            start: Some(start),
            items,
        } => rsx! {
            ol { class: "my-2 list-decimal pl-6", start: "{start}",
                {items.iter().map(|item| render_item(item, links))}
            }
        },
        Block::List { start: None, items } => {
            let tasks = items.iter().any(|item| item.task.is_some());
            rsx! {
                ul { class: if tasks { "my-2 list-none pl-1" } else { "my-2 list-disc pl-6" },
                    {items.iter().map(|item| render_item(item, links))}
                }
            }
        }
        Block::Code { lang, code } if matches!(lang.as_str(), "tree" | "filetree") => rsx! {
            FileTree { nodes: file_tree::parse(code) }
        },
        Block::Code { lang, code } => rsx! {
            CodeCard { code: code.clone(), lang: lang.clone() }
        },
        Block::Table { align, head, rows } => rsx! {
            div { class: "my-3 overflow-x-auto",
                table { class: "w-full border-collapse text-sm",
                    thead {
                        tr {
                            for (index, cell) in head.iter().enumerate() {
                                th { class: tw_merge!("border-b border-border px-2 py-1 text-left font-semibold", align_class(align, index)),
                                    {render_inlines(cell, links)}
                                }
                            }
                        }
                    }
                    tbody {
                        for row in rows {
                            tr {
                                for (index, cell) in row.iter().enumerate() {
                                    td { class: tw_merge!("border-b border-border px-2 py-1 align-top", align_class(align, index)),
                                        {render_inlines(cell, links)}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
        Block::Rule => rsx! { hr { class: "my-4 border-border" } },
    }
}

fn align_class(align: &[Align], index: usize) -> &'static str {
    match align.get(index) {
        Some(Align::Center) => "text-center",
        Some(Align::Right) => "text-right",
        _ => "",
    }
}

fn render_item(item: &Item, links: &Links) -> Element {
    let body = item.blocks.iter().map(|b| render_block(b, links));
    match item.task {
        Some(done) => rsx! {
            li { class: "my-0.5 flex items-start gap-2",
                input {
                    r#type: "checkbox",
                    class: "mt-1.5",
                    checked: done,
                    disabled: true,
                }
                div { class: "min-w-0 flex-1", {body} }
            }
        },
        None => rsx! { li { class: "my-0.5", {body} } },
    }
}

fn render_inlines(runs: &[Inline], links: &Links) -> Element {
    rsx! { {runs.iter().map(|run| render_inline(run, links))} }
}

fn render_inline(run: &Inline, links: &Links) -> Element {
    match run {
        Inline::Text(text) if !links.citations.is_empty() => {
            let parts = split_citations(text, links.citations.len());
            rsx! {
                for (i, part) in parts.into_iter().enumerate() {
                    match part {
                        Ok(text) => rsx! { "{text}" },
                        Err(n) => rsx! {
                            InlineCitation { key: "{i}", number: n, source: links.citations[n - 1].clone() }
                        },
                    }
                }
            }
        }
        Inline::Text(text) => rsx! { "{text}" },
        Inline::Code(code) => rsx! {
            code { class: "rounded bg-muted px-1 py-0.5 font-mono text-[0.9em]", "{code}" }
        },
        Inline::Strong(runs) => rsx! { strong { {render_inlines(runs, links)} } },
        Inline::Emphasis(runs) => rsx! { em { {render_inlines(runs, links)} } },
        Inline::Strike(runs) => rsx! { del { {render_inlines(runs, links)} } },
        Inline::SoftBreak => rsx! { " " },
        Inline::HardBreak => rsx! { br {} },
        Inline::Image { src, alt } => {
            if is_web(src) {
                rsx! { img { src: "{src}", alt: "{alt}", class: "max-w-full rounded" } }
            } else {
                rsx! { span { "{alt}" } }
            }
        }
        Inline::Link { href, children } => render_link(href, children, links),
        Inline::Math {
            source,
            display,
            mathml,
        } => render_math(source, *display, mathml.as_deref()),
    }
}

/// Maths as MathML the parser read back as safe, or as its source text.
fn render_math(source: &str, display: bool, mathml: Option<&str>) -> Element {
    let class = if display { DISPLAY_MATH } else { INLINE_MATH };
    match mathml {
        Some(mathml) => rsx! {
            span { class, "data-math": if display { "display" } else { "inline" }, dangerous_inner_html: "{mathml}" }
        },
        None => {
            let fence = if display { "$$" } else { "$" };
            rsx! {
                code {
                    class: "rounded bg-muted px-1 py-0.5 font-mono text-[0.9em]",
                    "data-math": "source",
                    "{fence}{source}{fence}"
                }
            }
        }
    }
}

const INLINE_MATH: &str = "[font-family:math] text-[1.05em]";
const DISPLAY_MATH: &str =
    "my-2 block overflow-x-auto py-1 text-center [font-family:math] text-[1.1em]";

/// A link: to the web in a new tab, to a project file through the opener.
/// Anything else, or a file link with no opener, stays as text.
fn render_link(href: &str, children: &[Inline], links: &Links) -> Element {
    let body = render_inlines(children, links);
    if is_web(href) {
        return rsx! {
            a { href: "{href}", target: "_blank", rel: "noopener noreferrer", class: LINK, {body} }
        };
    }
    let target = file_link(href, &links.base_dir);
    match (target, links.open_file) {
        (Some(target), Some(open)) => rsx! {
            a {
                href: "{href}",
                class: LINK,
                onclick: move |event: MouseEvent| {
                    event.prevent_default();
                    open.call(target.clone());
                },
                {body}
            }
        },
        _ => rsx! { span { {body} } },
    }
}

/// Asks the host to colour `code`; none when it cannot, so the code stays
/// plain.
pub(crate) async fn colour(
    host: Option<Host>,
    code: String,
    lang: String,
) -> Option<Vec<Vec<HighlightToken>>> {
    if lang.trim().is_empty() {
        return None;
    }
    let host = host?;
    host.post::<_, Highlighted>(protocol::HIGHLIGHT_PATH, &HighlightRequest { code, lang })
        .await
        .ok()?
        .lines
}

/// A code card: the language (or "Code block") over the code, with wrap and
/// copy controls. The code shows at once, plain, and takes its colours when
/// the host sends them.
#[component]
pub fn CodeCard(
    code: ReadSignal<String>,
    /// The fence's language as written, or empty.
    lang: ReadSignal<String>,
    /// Code fences start wrapped; source previews keep their columns.
    #[props(default = true)]
    default_wrap: bool,
) -> Element {
    let mut wrap = use_signal(|| default_wrap);
    let mut copied = use_signal(|| false);
    let host = try_consume_context::<Host>();
    let tokens = use_resource(move || colour(host.clone(), code(), lang()));
    let title = if lang.read().is_empty() {
        t("markdown.codeCard.codeBlock")
    } else {
        lang()
    };
    let platform = try_consume_context::<platform::Platform>();
    let wrap_tip = if wrap() {
        t("markdown.codeCard.donTWrapLines")
    } else {
        t("markdown.codeCard.wrapLines")
    };
    let copy_label = if copied() {
        t("common.copied")
    } else {
        t("common.copy")
    };
    rsx! {
        figure {
            "aria-label": "{title}",
            class: "my-3 overflow-hidden rounded-lg bg-muted/60 text-[13px] leading-5",
            figcaption { class: "flex items-center justify-between gap-2 px-3 pt-2 pb-1",
                span { class: "truncate font-mono text-xs text-muted-foreground", "{title}" }
                span { class: "flex items-center gap-1",
                    button {
                        r#type: "button",
                        class: "rounded-md p-1 text-muted-foreground hover:bg-accent aria-pressed:text-foreground",
                        "aria-label": t("markdown.codeCard.wrapLines"),
                        "aria-pressed": "{wrap}",
                        title: "{wrap_tip}",
                        onclick: move |_| wrap.toggle(),
                        Icon { icon: IconType::WrapText, class: "size-3.5" }
                    }
                    button {
                        r#type: "button",
                        class: "rounded-md p-1 text-muted-foreground hover:bg-accent disabled:opacity-50",
                        "aria-label": "{copy_label}",
                        title: "{copy_label}",
                        disabled: platform.is_none(),
                        onclick: move |_| {
                            let platform = platform.clone();
                            async move {
                                if let Some(platform) = platform
                                    && crate::views::copy_button::copy(&platform, &code()).await.is_ok()
                                {
                                    copied.set(true);
                                }
                            }
                        },
                        if copied() {
                            Check { class: "size-3.5" }
                        } else {
                            Copy { class: "size-3.5" }
                        }
                    }
                }
            }
            pre {
                class: if wrap() {
                    "overflow-x-auto px-3 pt-1 pb-3 font-mono whitespace-pre-wrap break-words"
                } else {
                    "overflow-x-auto px-3 pt-1 pb-3 font-mono whitespace-pre"
                },
                code {
                    match &*tokens.read() {
                        Some(Some(lines)) => rsx! {
                            {render_lines(lines)}
                        },
                        _ => rsx! { "{code}" },
                    }
                }
            }
        }
    }
}

pub(crate) fn render_lines(lines: &[Vec<HighlightToken>]) -> Element {
    let last = lines.len().saturating_sub(1);
    rsx! {
        for (index, line) in lines.iter().enumerate() {
            span { key: "{index}",
                for token in line {
                    span {
                        class: tw_merge!(
                            "text-(--hl-light) dark:text-(--hl-dark)",
                            if token.italic { "italic" } else { "" },
                            if token.bold { "font-bold" } else { "" }
                        ),
                        style: "--hl-light:{token.light};--hl-dark:{token.dark}",
                        "{token.content}"
                    }
                }
                if index < last {
                    // i18n: not translatable (a line break).
                    "\n"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(text: &str) -> String {
        let text = text.to_owned();
        let mut dom =
            VirtualDom::new_with_props(move |text: String| rsx! { Markdown { text } }, text);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_message_renders_as_elements_with_html_shown_as_text() {
        let html = render("# Hi\n\n<img src=x onerror=alert(1)> **bold**");
        assert!(html.contains("<h1"), "{html}");
        assert!(
            html.contains("&#60;img src=x onerror=alert(1)&#62;"),
            "{html}"
        );
        assert!(html.contains("<strong>bold</strong>"), "{html}");
        assert!(!html.contains("<img"), "{html}");
    }

    #[test]
    fn numbered_citations_link_to_their_source_and_tree_fences_draw_a_tree() {
        let cited = vec![Source {
            url: "https://docs.rs/serde".into(),
            title: "serde".into(),
        }];
        let mut dom = VirtualDom::new_with_props(
            move |cited: Vec<Source>| {
                rsx! { Markdown { text: "Use derive [1], not [7].".to_string(), citations: cited } }
            },
            cited,
        );
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(r#"data-slot="inline-citation""#), "{html}");
        assert!(html.contains("https://docs.rs/serde"), "{html}");
        assert!(html.contains("[7]"), "{html}");

        let html = render("```tree\nsrc/main.rs\nsrc/lib.rs\n```");
        assert!(html.contains(r#"data-slot="file-tree""#), "{html}");
        assert!(html.contains("main.rs"), "{html}");
    }

    #[test]
    fn web_links_open_in_a_new_tab_and_other_links_stay_text() {
        let html = render("[web](https://x.io) [bad](javascript:alert(1)) [file](src/a.rs)");
        assert!(
            html.contains(r#"href="https://x.io" target="_blank" rel="noopener noreferrer""#),
            "{html}"
        );
        assert!(!html.contains("javascript:"), "{html}");
        assert!(!html.contains(r#"href="src/a.rs""#), "{html}");
        assert!(html.contains("<span>file</span>"), "{html}");
    }

    #[test]
    fn maths_renders_as_mathml_and_code_keeps_its_dollars() {
        let html = render(
            "Area $\\pi r^2$ and\n\n$$\\frac{a}{b}$$\n\n`$x$` costs $5 or $10.\n\n```\n$$y$$\n```",
        );
        assert!(html.contains(r#"data-math="inline""#), "{html}");
        assert!(html.contains("<math><mi>π</mi>"), "{html}");
        assert!(html.contains(r#"data-math="display""#), "{html}");
        assert!(html.contains("<mfrac>"), "{html}");
        assert!(html.contains("$x$"), "{html}");
        assert!(html.contains("costs $5 or $10."), "{html}");
        assert!(html.contains("$$y$$"), "{html}");
    }

    #[test]
    fn maths_that_cannot_render_shows_its_source() {
        let html = render("Broken $\\nosuchcommand x$ here");
        assert!(html.contains(r#"data-math="source""#), "{html}");
        assert!(!html.contains("<math"), "{html}");
    }

    #[test]
    fn images_show_only_from_the_web() {
        let html = render("![cat](https://i.io/c.png) ![local](file:///etc/passwd)");
        assert!(html.contains(r#"src="https://i.io/c.png""#), "{html}");
        assert!(!html.contains("/etc/passwd"), "{html}");
        assert!(html.contains("<span>local</span>"), "{html}");
    }

    #[test]
    fn tables_and_task_lists_render() {
        let html = render("| a | b |\n|---|--:|\n| 1 | 2 |\n\n- [x] done\n- [ ] open");
        assert!(html.contains("<table"), "{html}");
        assert!(html.contains("<th"), "{html}");
        assert!(html.contains("text-right"), "{html}");
        assert_eq!(html.matches(r#"type="checkbox""#).count(), 2, "{html}");
        assert!(html.contains("checked"), "{html}");
    }

    #[test]
    fn a_code_card_shows_its_language_and_plain_code_until_coloured() {
        let html = render("```rust\nlet x = 1 < 2;\n```\n\n```\nplain\n```");
        assert!(html.contains(r#"aria-label="rust""#), "{html}");
        assert!(html.contains("let x = 1 &#60; 2;"), "{html}");
        assert!(html.contains(r#"aria-label="Code block""#), "{html}");
        assert!(html.contains(r#"aria-label="Copy""#), "{html}");
        assert!(html.contains(r#"aria-pressed="true""#), "{html}");
    }

    #[test]
    fn coloured_lines_carry_both_themes_and_keep_their_breaks() {
        let lines = vec![
            vec![HighlightToken {
                content: "fn".into(),
                light: "#a71d5d".into(),
                dark: "#c678dd".into(),
                italic: false,
                bold: true,
            }],
            vec![],
        ];
        let mut dom = VirtualDom::new_with_props(
            move |lines: Vec<Vec<HighlightToken>>| render_lines(&lines),
            lines,
        );
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains("--hl-light:#a71d5d;--hl-dark:#c678dd"),
            "{html}"
        );
        assert!(html.contains("font-bold"), "{html}");
        assert_eq!(html.matches('\n').count(), 1, "{html}");
    }
}
