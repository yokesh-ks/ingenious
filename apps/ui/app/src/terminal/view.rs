//! A terminal tab and the strip of tabs above it.

use std::num::NonZeroU16;
use std::rc::Rc;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use futures::channel::mpsc;
use futures::{SinkExt, StreamExt};
use protocol::types::{TerminalInput, TerminalNotice};
use transport::frames::Frame;

use super::{FONT_PX, LINE_PX, Mods, SCROLLBACK, grid_size, key_input, rows, typed};
use crate::capabilities::use_platform;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::workspace::with_query;

/// Where a tab's link to its shell stands.
#[derive(Clone, Debug, PartialEq)]
enum Link {
    Connecting,
    Open,
    Exited,
    Lost,
}

/// Most frames handled before the grid is drawn again. A flood of output
/// is parsed in batches, so the grid redraws once per batch, not once
/// per frame.
const BATCH: usize = 256;

fn parser(rows: u16, cols: u16) -> vt100::Parser {
    let n = |v: u16| NonZeroU16::new(v.max(1)).unwrap_or(NonZeroU16::MIN);
    vt100::Parser::new(n(rows), n(cols), SCROLLBACK)
}

fn message(input: &TerminalInput) -> String {
    serde_json::to_string(input).unwrap_or_default()
}

/// One shell. It stays connected while its tab is hidden, so output keeps
/// arriving; `active` only decides whether it is shown and takes focus.
#[component]
pub fn TerminalView(base: String, tab: String, active: bool) -> Element {
    let host = use_host();
    let platform = use_platform();
    let mut screen = use_signal(|| parser(24, 80));
    // Bumped once per batch of output, so the grid redraws once.
    let mut drawn = use_signal(|| 0u64);
    let mut link = use_signal(|| Link::Connecting);
    let mut size = use_signal(|| (80u16, 24u16));
    let mut restart = use_signal(|| 0u32);
    let mut input = use_signal(|| None::<mpsc::UnboundedSender<String>>);
    let mut typing = use_signal(String::new);
    let mut field = use_signal(|| None::<Rc<MountedData>>);

    let path = with_query(&format!("{base}/terminal"), "tab", &tab);
    let _connection = use_resource(move || {
        let _ = restart();
        let host = host.clone();
        let path = path.clone();
        async move {
            link.set(Link::Connecting);
            let Ok((mut sink, frames)) = host.open_frames(&path).await else {
                link.set(Link::Lost);
                return;
            };
            let (tx, mut rx) = mpsc::unbounded::<String>();
            let (cols, rows) = size();
            let _ = tx.unbounded_send(message(&TerminalInput::Resize { cols, rows }));
            input.set(Some(tx));
            link.set(Link::Open);
            let write = async move {
                while let Some(text) = rx.next().await {
                    if sink.send(text).await.is_err() {
                        break;
                    }
                }
            };
            let read = async move {
                let mut batches = frames.ready_chunks(BATCH);
                while let Some(batch) = batches.next().await {
                    let mut parser = screen.write();
                    for frame in batch {
                        match frame {
                            Ok(Frame::Binary(bytes)) => parser.process(&bytes),
                            Ok(Frame::Text(text)) => {
                                if matches!(serde_json::from_str(&text), Ok(TerminalNotice::Exit)) {
                                    drop(parser);
                                    link.set(Link::Exited);
                                    return;
                                }
                            }
                            Err(_) => {
                                drop(parser);
                                link.set(Link::Lost);
                                return;
                            }
                        }
                    }
                    drop(parser);
                    drawn += 1;
                }
                if link() == Link::Open {
                    link.set(Link::Lost);
                }
            };
            futures::pin_mut!(write, read);
            futures::future::select(write, read).await;
            input.set(None);
        }
    });

    let mut send = move |text: String| {
        if let Some(tx) = input.read().as_ref() {
            let _ = tx.unbounded_send(message(&TerminalInput::Input { data: text }));
        }
        // Typing returns to the bottom, as a terminal does.
        if screen.read().screen().scrollback() > 0 {
            screen.write().screen_mut().set_scrollback(0);
            drawn += 1;
        }
    };

    let focus = move || {
        if let Some(field) = field() {
            spawn(async move {
                let _ = field.set_focus(true).await;
            });
        }
    };
    let focus_click = focus;

    let _ = drawn();
    let grid = rows(screen.read().screen());
    let (app_cursor, bracketed) = {
        let s = screen.read();
        (
            s.screen().application_cursor(),
            s.screen().bracketed_paste(),
        )
    };
    let copy_platform = platform.clone();
    let mut paste_send = send;
    let mut key_send = send;
    let copy_key = {
        let platform = copy_platform.clone();
        move || {
            let text = screen.read().screen().contents();
            let platform = platform.clone();
            spawn(async move {
                let _ = platform.clipboard.write_text(&text).await;
            });
        }
    };
    let paste_key = {
        let platform = platform.clone();
        move || {
            let platform = platform.clone();
            spawn(async move {
                if let Ok(text) = platform.clipboard.read_text().await {
                    paste_send(typed(&text, bracketed));
                }
            });
        }
    };
    let copy_button = copy_key.clone();
    let paste_button = paste_key.clone();
    let label = tf("workspacePanel.tab.terminalNumber", &[("number", &tab)]);

    rsx! {
        div {
            class: if active { "flex h-full min-h-0 flex-col" } else { "hidden" },
            div { class: "flex items-center gap-1 border-b border-border px-2 py-1",
                span { class: "flex-1 truncate text-xs text-muted-foreground", role: "status",
                    {
                        match link() {
                            Link::Connecting => t("terminal.terminalPanel.connectingToTheTerminal"),
                            Link::Open => String::new(),
                            Link::Exited => t("terminal.terminalPanel.theShellExited"),
                            Link::Lost => t("terminal.terminalPanel.disconnectedFromTheTerminal"),
                        }
                    }
                }
                if matches!(link(), Link::Exited | Link::Lost) {
                    button {
                        class: "inline-flex h-6 items-center rounded-md px-2 text-xs font-medium hover:bg-accent",
                        onclick: move |_| {
                            if link() == Link::Exited {
                                let (cols, rows) = size();
                                screen.set(parser(rows, cols));
                            }
                            restart += 1;
                        },
                        {
                            if link() == Link::Exited {
                                t("terminal.terminalPanel.restart")
                            } else {
                                t("terminal.terminalPanel.reconnect")
                            }
                        }
                    }
                }
                button {
                    class: "inline-flex size-6 items-center justify-center rounded-md text-muted-foreground hover:bg-accent",
                    "aria-label": t("terminal.copyScreen"),
                    title: t("terminal.copyScreen"),
                    onclick: move |_| copy_button(),
                    Icon { icon: IconType::Copy, class: "size-3.5" }
                }
                button {
                    class: "inline-flex size-6 items-center justify-center rounded-md text-muted-foreground hover:bg-accent",
                    "aria-label": t("terminal.paste"),
                    title: t("terminal.paste"),
                    onclick: move |_| paste_button(),
                    Icon { icon: IconType::ClipboardPaste, class: "size-3.5" }
                }
            }
            div {
                class: "relative min-h-0 flex-1 overflow-hidden bg-background p-1 font-mono",
                style: "font-size:{FONT_PX}px;line-height:{LINE_PX}px",
                role: "log",
                "aria-label": "{label}",
                onclick: move |_| focus_click(),
                onresize: move |e| {
                    let Ok(px) = e.get_content_box_size() else {
                        return;
                    };
                    let (cols, rows) = grid_size(px.width, px.height);
                    if size() == (cols, rows) {
                        return;
                    }
                    size.set((cols, rows));
                    screen
                        .write()
                        .set_size(NonZeroU16::new(rows).unwrap_or(NonZeroU16::MIN), NonZeroU16::new(cols).unwrap_or(NonZeroU16::MIN));
                    drawn += 1;
                    if let Some(tx) = input.read().as_ref() {
                        let _ = tx.unbounded_send(message(&TerminalInput::Resize { cols, rows }));
                    }
                },
                onwheel: move |e| {
                    let lines = (e.delta().strip_units().y / LINE_PX).round() as i64;
                    if lines == 0 {
                        return;
                    }
                    let mut s = screen.write();
                    let now = s.screen().scrollback() as i64;
                    let next = (now - lines).max(0) as usize;
                    s.screen_mut().set_scrollback(next);
                    drop(s);
                    drawn += 1;
                },
                for (i, line) in grid.into_iter().enumerate() {
                    div { key: "{i}", class: "whitespace-pre",
                        for (j, run) in line.into_iter().enumerate() {
                            span {
                                key: "{j}",
                                class: if run.cursor { "bg-foreground text-background" } else { "" },
                                style: "{run.style}",
                                "{run.text}"
                            }
                        }
                        // i18n: not translatable (a zero-width space keeps an empty row its height)
                        "\u{200b}"
                    }
                }
                textarea {
                    class: "absolute left-0 top-0 size-px resize-none opacity-0",
                    "aria-label": tf("terminal.input", &[("name", &label)]),
                    autofocus: active,
                    spellcheck: false,
                    autocomplete: "off",
                    value: "{typing}",
                    onmounted: move |e| field.set(Some(e.data())),
                    oninput: move |e| {
                        let text = e.value();
                        typing.set(String::new());
                        if !text.is_empty() {
                            send(typed(&text, bracketed));
                        }
                    },
                    onkeydown: move |e| {
                        let m = e.modifiers();
                        let mods = Mods {
                            ctrl: m.ctrl(),
                            alt: m.alt(),
                            meta: m.meta(),
                        };
                        let key = e.key();
                        if m.ctrl() && m.shift() {
                            match key {
                                Key::Character(ref c) if c.eq_ignore_ascii_case("c") => {
                                    e.prevent_default();
                                    copy_key();
                                    return;
                                }
                                Key::Character(ref c) if c.eq_ignore_ascii_case("v") => {
                                    e.prevent_default();
                                    paste_key();
                                    return;
                                }
                                _ => {}
                            }
                        }
                        if let Some(bytes) = key_input(&key, mods, app_cursor) {
                            e.prevent_default();
                            key_send(bytes);
                        }
                    },
                }
            }
        }
    }
}

/// The strip of terminal tabs and the shown terminal.
#[component]
pub fn TerminalTabs(base: String) -> Element {
    let host = use_host();
    let mut tabs = use_signal(|| vec!["1".to_string()]);
    let mut active = use_signal(|| "1".to_string());
    let mut next = use_signal(|| 2u32);

    let close_base = base.clone();
    let close = use_callback(move |name: String| {
        let host = host.clone();
        let path = with_query(&format!("{close_base}/terminal"), "tab", &name);
        spawn(async move {
            let _ = host.delete(&path).await;
        });
        let mut list = tabs.write();
        let at = list.iter().position(|t| *t == name);
        list.retain(|t| *t != name);
        if active() == name
            && let Some(other) = at.and_then(|i| list.get(i.saturating_sub(1)).or(list.first()))
        {
            active.set(other.clone());
        }
    });

    rsx! {
        div { class: "flex h-full min-h-0 flex-col",
            div { role: "tablist", class: "flex items-center gap-1 overflow-x-auto border-b border-border px-2 py-1",
                for name in tabs() {
                    div { key: "{name}", class: "flex items-center",
                        button {
                            role: "tab",
                            "aria-selected": active() == name,
                            class: if active() == name { "inline-flex h-6 items-center gap-1 rounded-md bg-accent px-2 text-xs" } else { "inline-flex h-6 items-center gap-1 rounded-md px-2 text-xs text-muted-foreground hover:bg-accent/60" },
                            onclick: {
                                let name = name.clone();
                                move |_| active.set(name.clone())
                            },
                            Icon { icon: IconType::SquareTerminal, class: "size-3.5" }
                            {tf("workspacePanel.tab.terminalNumber", &[("number", &name)])}
                        }
                        button {
                            class: "inline-flex size-5 items-center justify-center rounded text-muted-foreground hover:bg-accent",
                            "aria-label": tf("terminal.closeTab", &[("name", &tf("workspacePanel.tab.terminalNumber", &[("number", &name)]))]),
                            onclick: {
                                let name = name.clone();
                                move |_| close.call(name.clone())
                            },
                            Icon { icon: IconType::X, class: "size-3" }
                        }
                    }
                }
                button {
                    class: "inline-flex size-6 items-center justify-center rounded-md text-muted-foreground hover:bg-accent",
                    "aria-label": t("workspacePanel.startPage.newTerminal"),
                    title: t("workspacePanel.startPage.newTerminal"),
                    onclick: move |_| {
                        let name = next().to_string();
                        next += 1;
                        tabs.write().push(name.clone());
                        active.set(name);
                    },
                    Icon { icon: IconType::Plus, class: "size-3.5" }
                }
            }
            if tabs.read().is_empty() {
                p { class: "px-3 py-2 text-xs text-muted-foreground", {t("terminal.noTabs")} }
            }
            div { class: "min-h-0 flex-1",
                for name in tabs() {
                    TerminalView {
                        key: "{name}",
                        base: base.clone(),
                        tab: name.clone(),
                        active: active() == name,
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

    #[test]
    fn a_new_strip_opens_one_terminal_while_it_connects() {
        let mut dom = VirtualDom::new(|| {
            use_hook(|| {
                provide_context(crate::host::offline_host());
                provide_context(platform::fake::FakePlatform::new().platform());
            });
            rsx! {
                TerminalTabs { base: "/api/sessions/s1".to_string() }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("role=\"tablist\""), "{html}");
        assert!(
            html.contains(&tf("workspacePanel.tab.terminalNumber", &[("number", "1")])),
            "{html}"
        );
        assert!(html.contains("role=\"log\""), "{html}");
    }
}
