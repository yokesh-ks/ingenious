//! Untrusted Markdown, read into a tree the view renders as elements, never
//! as HTML (Issue #623, ADR 0013). GitHub-flavoured: tables, task lists,
//! `~~strike~~` (a single `~` stays as text), bare web links. Raw HTML is
//! shown as text, and only web and project-file links become links.

mod links;
mod math;
pub(crate) mod view;

pub use links::{FileTarget, file_link, is_web};
pub use view::{CodeCard, Markdown};

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// How a table column lines up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

/// A block of a message.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Paragraph(Vec<Inline>),
    Heading(u8, Vec<Inline>),
    Quote(Vec<Block>),
    List {
        /// The first number of an ordered list; none for bullets.
        start: Option<u64>,
        items: Vec<Item>,
    },
    Code {
        lang: String,
        code: String,
    },
    Table {
        align: Vec<Align>,
        head: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Rule,
}

/// One list item; `task` is its checkbox, ticked or not, if it has one.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

/// A run of text inside a block.
#[derive(Clone, Debug, PartialEq)]
pub enum Inline {
    Text(String),
    Code(String),
    Strong(Vec<Inline>),
    Emphasis(Vec<Inline>),
    Strike(Vec<Inline>),
    Link {
        href: String,
        children: Vec<Inline>,
    },
    Image {
        src: String,
        alt: String,
    },
    /// `$..$` or, with `display`, `$$..$$`; `mathml` is none when the
    /// LaTeX could not be shown, and then its source is.
    Math {
        source: String,
        display: bool,
        mathml: Option<String>,
    },
    SoftBreak,
    HardBreak,
}

fn options() -> Options {
    // Subscript is on only so that a single `~` is not read as strike,
    // as remark-gfm's `singleTilde: false` did; it is shown as text.
    Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_SUBSCRIPT
        | Options::ENABLE_MATH
}

/// Reads `text` as Markdown.
pub fn parse(text: &str) -> Vec<Block> {
    let mut events = Parser::new_ext(text, options()).peekable();
    blocks(&mut events, None)
}

type Events<'a> = std::iter::Peekable<Parser<'a>>;

/// Blocks up to the end of the container `until` (or of the text).
fn blocks(events: &mut Events, until: Option<TagEnd>) -> Vec<Block> {
    let mut out = Vec::new();
    // A tight list item holds its text without a paragraph.
    let mut loose: Vec<Inline> = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::End(end) if Some(end) == until => break,
            Event::Start(tag) => {
                let block = match tag {
                    Tag::Paragraph => Some(Block::Paragraph(inlines(events, TagEnd::Paragraph))),
                    Tag::Heading { level, .. } => Some(Block::Heading(
                        heading(level),
                        inlines(events, TagEnd::Heading(level)),
                    )),
                    Tag::BlockQuote(kind) => {
                        Some(Block::Quote(blocks(events, Some(TagEnd::BlockQuote(kind)))))
                    }
                    Tag::CodeBlock(kind) => Some(code_block(events, kind)),
                    Tag::HtmlBlock => Some(Block::Paragraph(vec![Inline::Text(
                        text_until(events, TagEnd::HtmlBlock).trim_end().to_owned(),
                    )])),
                    Tag::List(start) => Some(list(events, start)),
                    Tag::Table(align) => Some(table(events, align)),
                    tag => {
                        // An inline start where a tight item holds its text.
                        let end = tag.to_end();
                        loose.extend(inline_tag(events, tag, end));
                        None
                    }
                };
                if let Some(block) = block {
                    flush(&mut loose, &mut out);
                    out.push(block);
                }
            }
            Event::Rule => {
                flush(&mut loose, &mut out);
                out.push(Block::Rule);
            }
            event => loose.extend(inline_event(event)),
        }
    }
    flush(&mut loose, &mut out);
    out
}

fn flush(loose: &mut Vec<Inline>, out: &mut Vec<Block>) {
    if !loose.is_empty() {
        out.push(Block::Paragraph(merge_text(std::mem::take(loose))));
    }
}

fn heading(level: HeadingLevel) -> u8 {
    level as u8
}

fn code_block(events: &mut Events, kind: CodeBlockKind) -> Block {
    let lang = match kind {
        CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or("").to_owned(),
        CodeBlockKind::Indented => String::new(),
    };
    let mut code = text_until(events, TagEnd::CodeBlock);
    if code.ends_with('\n') {
        code.pop();
    }
    Block::Code { lang, code }
}

/// The plain text up to `end`, for code and raw HTML.
fn text_until(events: &mut Events, end: TagEnd) -> String {
    let mut text = String::new();
    for event in events.by_ref() {
        match event {
            Event::End(e) if e == end => break,
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) | Event::Code(t) => {
                text.push_str(&t)
            }
            _ => {}
        }
    }
    text
}

fn list(events: &mut Events, start: Option<u64>) -> Block {
    let ordered = start.is_some();
    let mut items = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::End(TagEnd::List(o)) if o == ordered => break,
            Event::Start(Tag::Item) => {
                let task = match events.peek() {
                    Some(Event::TaskListMarker(done)) => {
                        let done = *done;
                        events.next();
                        Some(done)
                    }
                    _ => None,
                };
                let mut blocks = blocks(events, Some(TagEnd::Item));
                // In a loose item the marker comes inside the paragraph.
                let task = task.or_else(|| take_task(&mut blocks));
                items.push(Item { task, blocks });
            }
            _ => {}
        }
    }
    Block::List { start, items }
}

/// The task marker a loose item's first paragraph starts with, which
/// [`inline_event`] keeps as `[x] ` or `[ ] ` text.
fn take_task(blocks: &mut [Block]) -> Option<bool> {
    let Some(Block::Paragraph(first)) = blocks.first_mut() else {
        return None;
    };
    let Some(Inline::Text(text)) = first.first_mut() else {
        return None;
    };
    let (done, rest) = [(true, TASK_DONE), (false, TASK_OPEN)]
        .into_iter()
        .find_map(|(done, mark)| text.strip_prefix(mark).map(|rest| (done, rest.to_owned())))?;
    *text = rest;
    if text.is_empty() {
        first.remove(0);
    }
    Some(done)
}

const TASK_DONE: &str = "\u{0}[x]";
const TASK_OPEN: &str = "\u{0}[ ]";

fn table(events: &mut Events, align: Vec<Alignment>) -> Block {
    let align = align
        .into_iter()
        .map(|a| match a {
            Alignment::None => Align::None,
            Alignment::Left => Align::Left,
            Alignment::Center => Align::Center,
            Alignment::Right => Align::Right,
        })
        .collect();
    let mut head = Vec::new();
    let mut rows: Vec<Vec<Vec<Inline>>> = Vec::new();
    let mut in_head = false;
    while let Some(event) = events.next() {
        match event {
            Event::End(TagEnd::Table) => break,
            Event::Start(Tag::TableHead) => in_head = true,
            Event::End(TagEnd::TableHead) => in_head = false,
            Event::Start(Tag::TableRow) => rows.push(Vec::new()),
            Event::Start(Tag::TableCell) => {
                let cell = inlines(events, TagEnd::TableCell);
                if in_head {
                    head.push(cell);
                } else if let Some(row) = rows.last_mut() {
                    row.push(cell);
                }
            }
            _ => {}
        }
    }
    Block::Table { align, head, rows }
}

/// Inline runs up to `end`.
fn inlines(events: &mut Events, end: TagEnd) -> Vec<Inline> {
    let mut out = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::End(e) if e == end => break,
            Event::Start(tag) => {
                let tag_end = tag.to_end();
                out.extend(inline_tag(events, tag, tag_end));
            }
            event => out.extend(inline_event(event)),
        }
    }
    merge_text(out)
}

/// An inline element that starts with `tag`.
fn inline_tag(events: &mut Events, tag: Tag, end: TagEnd) -> Vec<Inline> {
    match tag {
        Tag::Strong => vec![Inline::Strong(inlines(events, end))],
        Tag::Emphasis => vec![Inline::Emphasis(inlines(events, end))],
        Tag::Strikethrough => vec![Inline::Strike(inlines(events, end))],
        Tag::Link { dest_url, .. } => vec![Inline::Link {
            href: dest_url.into_string(),
            children: unlink(inlines(events, end)),
        }],
        Tag::Image { dest_url, .. } => vec![Inline::Image {
            src: dest_url.into_string(),
            alt: plain(&inlines(events, end)),
        }],
        // `~x~` and `^x^` are shown as written.
        Tag::Subscript | Tag::Superscript => {
            let mark = if matches!(tag, Tag::Subscript) {
                "~"
            } else {
                "^"
            };
            let mut runs = vec![Inline::Text(mark.into())];
            runs.extend(inlines(events, end));
            runs.push(Inline::Text(mark.into()));
            runs
        }
        _ => inlines(events, end),
    }
}

fn inline_event(event: Event) -> Vec<Inline> {
    match event {
        Event::Text(text) => vec![Inline::Text(text.into_string())],
        Event::Code(code) => vec![Inline::Code(code.into_string())],
        Event::Html(html) | Event::InlineHtml(html) => vec![Inline::Text(html.into_string())],
        Event::SoftBreak => vec![Inline::SoftBreak],
        Event::HardBreak => vec![Inline::HardBreak],
        Event::TaskListMarker(done) => vec![Inline::Text(
            if done { TASK_DONE } else { TASK_OPEN }.into(),
        )],
        Event::InlineMath(source) => vec![maths(source.into_string(), false)],
        Event::DisplayMath(source) => vec![maths(source.into_string(), true)],
        Event::FootnoteReference(name) => vec![Inline::Text(format!("[^{name}]"))],
        _ => Vec::new(),
    }
}

fn maths(source: String, display: bool) -> Inline {
    let mathml = math::to_mathml(&source, display);
    Inline::Math {
        source,
        display,
        mathml,
    }
}

/// Text with its bare `http://` and `https://` addresses made links, as
/// GitHub does. Closing punctuation after an address is left out of it.
fn autolink(text: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = find_web(rest) {
        let tail = &rest[at..];
        let mut len = tail.find(char::is_whitespace).unwrap_or(tail.len());
        while len > 0 {
            let last = tail[..len].chars().next_back().unwrap_or(' ');
            let unbalanced =
                last == ')' && tail[..len].matches('(').count() < tail[..len].matches(')').count();
            if matches!(
                last,
                '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'' | '<' | '>'
            ) || unbalanced
            {
                len -= last.len_utf8();
            } else {
                break;
            }
        }
        let href = &tail[..len];
        if href
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .is_empty()
        {
            out.push(Inline::Text(rest[..at + len.max(1)].to_owned()));
            rest = &rest[at + len.max(1)..];
            continue;
        }
        if at > 0 {
            out.push(Inline::Text(rest[..at].to_owned()));
        }
        out.push(Inline::Link {
            href: href.to_owned(),
            children: vec![Inline::Text(href.to_owned())],
        });
        rest = &tail[len..];
    }
    if !rest.is_empty() {
        out.push(Inline::Text(rest.to_owned()));
    }
    out
}

/// Where the next web address starts, at a word boundary.
fn find_web(text: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(found) = text[from..].find("http") {
        let at = from + found;
        let tail = &text[at..];
        let starts_word = text[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        if starts_word && (tail.starts_with("http://") || tail.starts_with("https://")) {
            return Some(at);
        }
        from = at + 4;
    }
    None
}

/// Joins neighbouring text runs, which the parser splits at marks, and
/// then finds the web addresses in them.
fn merge_text(runs: Vec<Inline>) -> Vec<Inline> {
    let mut joined: Vec<Inline> = Vec::with_capacity(runs.len());
    for run in runs {
        match (joined.last_mut(), run) {
            (Some(Inline::Text(last)), Inline::Text(next)) => last.push_str(&next),
            (_, run) => joined.push(run),
        }
    }
    joined
        .into_iter()
        .flat_map(|run| match run {
            Inline::Text(text) => autolink(&text),
            run => vec![run],
        })
        .collect()
}

/// Runs with any web address found in them turned back into text, for the
/// text of a link, which cannot hold another link.
fn unlink(runs: Vec<Inline>) -> Vec<Inline> {
    let flat = runs.into_iter().flat_map(|run| match run {
        Inline::Link { children, .. } => unlink(children),
        run => vec![run],
    });
    let mut out: Vec<Inline> = Vec::new();
    for run in flat {
        match (out.last_mut(), run) {
            (Some(Inline::Text(last)), Inline::Text(next)) => last.push_str(&next),
            (_, run) => out.push(run),
        }
    }
    out
}

/// The text of some runs, without their marks, as an image's alt text.
pub fn plain(runs: &[Inline]) -> String {
    let mut out = String::new();
    for run in runs {
        match run {
            Inline::Text(t) | Inline::Code(t) => out.push_str(t),
            Inline::Strong(c) | Inline::Emphasis(c) | Inline::Strike(c) => out.push_str(&plain(c)),
            Inline::Link { children, .. } => out.push_str(&plain(children)),
            Inline::Image { alt, .. } => out.push_str(alt),
            Inline::Math { source, .. } => out.push_str(source),
            Inline::SoftBreak | Inline::HardBreak => out.push(' '),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Inline {
        Inline::Text(s.into())
    }

    #[test]
    fn paragraphs_headings_and_marks_are_read() {
        let blocks = parse("# Title\n\nSome **bold**, *soft* and `code`.");
        assert_eq!(blocks[0], Block::Heading(1, vec![text("Title")]));
        assert_eq!(
            blocks[1],
            Block::Paragraph(vec![
                text("Some "),
                Inline::Strong(vec![text("bold")]),
                text(", "),
                Inline::Emphasis(vec![text("soft")]),
                text(" and "),
                Inline::Code("code".into()),
                text("."),
            ])
        );
    }

    #[test]
    fn double_tildes_strike_and_a_single_tilde_stays_text() {
        let blocks = parse("~~gone~~ and ~kept~");
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("{blocks:?}")
        };
        assert_eq!(runs[0], Inline::Strike(vec![text("gone")]));
        assert_eq!(plain(&runs[1..]), " and ~kept~");
    }

    #[test]
    fn a_fenced_block_keeps_its_language_and_drops_the_last_newline() {
        let blocks = parse("```rust title\nfn a() {}\n```\n\n    indented\n");
        assert_eq!(
            blocks[0],
            Block::Code {
                lang: "rust".into(),
                code: "fn a() {}".into()
            }
        );
        assert_eq!(
            blocks[1],
            Block::Code {
                lang: String::new(),
                code: "indented".into()
            }
        );
    }

    #[test]
    fn tables_keep_their_header_alignment_and_cells() {
        let blocks = parse("| a | b |\n|:--|--:|\n| 1 | **2** |\n| 3 | 4 |");
        let Block::Table { align, head, rows } = &blocks[0] else {
            panic!("{blocks:?}")
        };
        assert_eq!(align, &[Align::Left, Align::Right]);
        assert_eq!(head, &[vec![text("a")], vec![text("b")]]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0][1], vec![Inline::Strong(vec![text("2")])]);
    }

    #[test]
    fn task_lists_tight_and_loose_have_their_boxes() {
        for source in [
            "- [x] done\n- [ ] open\n- plain",
            "- [x] done\n\n- [ ] open\n\n- plain",
        ] {
            let blocks = parse(source);
            let Block::List { start, items } = &blocks[0] else {
                panic!("{blocks:?}")
            };
            assert_eq!(*start, None);
            let tasks: Vec<_> = items.iter().map(|i| i.task).collect();
            assert_eq!(tasks, [Some(true), Some(false), None], "{source}");
            assert_eq!(items[0].blocks, vec![Block::Paragraph(vec![text("done")])]);
        }
    }

    #[test]
    fn ordered_lists_keep_their_first_number_and_nest() {
        let blocks = parse("3. one\n   - inner\n4. two");
        let Block::List { start, items } = &blocks[0] else {
            panic!("{blocks:?}")
        };
        assert_eq!(*start, Some(3));
        assert_eq!(items.len(), 2);
        assert!(matches!(
            items[0].blocks[1],
            Block::List { start: None, .. }
        ));
    }

    #[test]
    fn raw_html_is_shown_as_text() {
        let blocks = parse("<script>alert(1)</script>\n\nhi <b>there</b>");
        assert_eq!(
            blocks[0],
            Block::Paragraph(vec![text("<script>alert(1)</script>")])
        );
        assert_eq!(blocks[1], Block::Paragraph(vec![text("hi <b>there</b>")]));
    }

    #[test]
    fn bare_web_addresses_become_links_without_closing_punctuation() {
        let blocks = parse("See https://example.com/a_(b). Or (http://x.io/y), not xhttp://z.");
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("{blocks:?}")
        };
        let links: Vec<_> = runs
            .iter()
            .filter_map(|r| match r {
                Inline::Link { href, .. } => Some(href.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(links, ["https://example.com/a_(b)", "http://x.io/y"]);
        assert_eq!(
            plain(runs),
            "See https://example.com/a_(b). Or (http://x.io/y), not xhttp://z."
        );
    }

    #[test]
    fn a_link_whose_text_is_an_address_holds_no_second_link() {
        let blocks = parse("[https://x.io/a_b](https://x.io/a_b)");
        assert_eq!(
            blocks[0],
            Block::Paragraph(vec![Inline::Link {
                href: "https://x.io/a_b".into(),
                children: vec![text("https://x.io/a_b")],
            }])
        );
    }

    #[test]
    fn links_and_images_keep_their_targets() {
        let blocks = parse("[docs](https://d.io \"t\") ![a *cat*](https://i.io/c.png)");
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("{blocks:?}")
        };
        assert_eq!(
            runs[0],
            Inline::Link {
                href: "https://d.io".into(),
                children: vec![text("docs")]
            }
        );
        assert_eq!(
            runs[2],
            Inline::Image {
                src: "https://i.io/c.png".into(),
                alt: "a cat".into()
            }
        );
    }

    #[test]
    fn quotes_and_rules_are_blocks() {
        let blocks = parse("> quoted\n\n---\n\nafter");
        assert_eq!(
            blocks[0],
            Block::Quote(vec![Block::Paragraph(vec![text("quoted")])])
        );
        assert_eq!(blocks[1], Block::Rule);
    }

    #[test]
    fn a_long_message_is_read_in_one_pass() {
        let long = "Some *text* with `code` and a [link](https://x.io).\n\n".repeat(20_000);
        let blocks = parse(&long);
        assert_eq!(blocks.len(), 20_000);
    }
}
