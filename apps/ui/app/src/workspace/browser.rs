//! The Browser tab: the agent's headless browser, streamed live while the
//! tab shows (Issue #629, PRD §6.2 Workspace panel). The address cannot be
//! edited. Take control pauses the agent's browser tools and sends the
//! user's clicks and keys to the page until they hand it back.

use std::collections::BTreeSet;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use futures::{SinkExt, StreamExt, channel::mpsc};
use protocol::types::{
    BrowserControlAction, BrowserInput, ClientMessage, KeyEventKind, MouseButton, MouseEventKind,
    ServerMessage, SessionEvent,
};
use transport::frames::Frame;

use crate::host::use_host;
use crate::i18n::{t, tf};

/// What the agent's browser is doing, from the session's events.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrowserActivity {
    /// Browser tool calls still running.
    running: BTreeSet<String>,
    /// The user holds the browser: its tools wait until they hand it back.
    pub controlled: bool,
}

/// Whether `name` is one of the agent's browser tools.
pub fn is_browser_tool(name: &str) -> bool {
    name.starts_with("browser_")
}

impl BrowserActivity {
    /// Whether a browser tool call is running.
    pub fn using(&self) -> bool {
        !self.running.is_empty()
    }

    /// Folds one more event in.
    pub fn apply(&mut self, event: &SessionEvent) {
        match event {
            SessionEvent::ToolCall { call_id, name, .. } if is_browser_tool(name) => {
                self.running.insert(call_id.clone());
            }
            SessionEvent::ToolResult { call_id, .. } => {
                self.running.remove(call_id);
            }
            SessionEvent::TurnEnded { .. } => self.running.clear(),
            SessionEvent::BrowserControlTaken { .. } => self.controlled = true,
            SessionEvent::BrowserControlReturned { .. } => self.controlled = false,
            _ => {}
        }
    }
}

/// The page the browser shows: its address and a base64 JPEG.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub url: String,
    pub data: String,
    /// The frame's own size, read from the JPEG.
    pub size: Option<(u32, u32)>,
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Decodes the start of base64 `text`, at most `limit` characters.
fn decode_prefix(text: &str, limit: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(limit * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes().take(limit) {
        let Some(v) = B64.iter().position(|&b| b == c) else {
            break;
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

/// A JPEG's width and height, from the frame header near its start.
pub fn jpeg_size(base64: &str) -> Option<(u32, u32)> {
    let bytes = decode_prefix(base64, 64 * 1024);
    if bytes.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut i = 2;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = bytes[i + 1];
        // Markers with no length.
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) || marker == 0xFF {
            i += if marker == 0xFF { 1 } else { 2 };
            continue;
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        let frame_header = matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if frame_header && i + 9 <= bytes.len() {
            let height = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            let width = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]) as u32;
            return Some((width, height));
        }
        i += 2 + len;
    }
    None
}

/// Where a point `(x, y)` on a frame drawn `drawn` big falls on the frame
/// in its own `full` pixels, kept inside it.
pub fn frame_point(x: f64, y: f64, drawn: (f64, f64), full: (u32, u32)) -> (u32, u32) {
    let scale = |offset: f64, shown: f64, whole: u32| {
        if shown <= 0.0 {
            return 0;
        }
        ((offset * whole as f64) / shown)
            .round()
            .clamp(0.0, whole as f64) as u32
    };
    (scale(x, drawn.0, full.0), scale(y, drawn.1, full.1))
}

/// The modifier keys held, as the DevTools Protocol counts them.
pub fn modifier_bits(m: Modifiers) -> u32 {
    (m.alt() as u32) | (m.ctrl() as u32) << 1 | (m.meta() as u32) << 2 | (m.shift() as u32) << 3
}

/// The text a key types: a printable character, or a new line for Enter.
pub fn key_text(key: &str) -> Option<String> {
    if key == "Enter" {
        return Some("\r".into());
    }
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c.to_string()),
        _ => None,
    }
}

/// The Windows virtual key code of `key`, which some pages still read.
pub fn key_code(key: &str) -> u32 {
    match key {
        "Backspace" => 8,
        "Tab" => 9,
        "Enter" => 13,
        "Shift" => 16,
        "Control" => 17,
        "Alt" => 18,
        "Escape" => 27,
        " " => 32,
        "PageUp" => 33,
        "PageDown" => 34,
        "End" => 35,
        "Home" => 36,
        "ArrowLeft" => 37,
        "ArrowUp" => 38,
        "ArrowRight" => 39,
        "ArrowDown" => 40,
        "Delete" => 46,
        _ => {
            let mut chars = key.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u32,
                _ => 0,
            }
        }
    }
}

fn button_of(button: Option<dioxus::html::input_data::MouseButton>) -> MouseButton {
    use dioxus::html::input_data::MouseButton as B;
    match button {
        Some(B::Auxiliary) => MouseButton::Middle,
        Some(B::Secondary) => MouseButton::Right,
        _ => MouseButton::Left,
    }
}

/// The tab. It streams only while it is open; closing it stops only the
/// stream, and the agent's browser goes on.
#[component]
pub fn BrowserTab(session_id: String, activity: ReadSignal<BrowserActivity>) -> Element {
    let host = use_host();
    let mut shown = use_signal(|| None::<Shown>);
    let mut drawn = use_signal(|| (0.0f64, 0.0f64));
    let mut out = use_signal(|| None::<mpsc::UnboundedSender<String>>);
    let mut surface = use_signal(|| None::<std::rc::Rc<MountedData>>);

    let watch_id = session_id.clone();
    let _socket = use_resource(move || {
        let host = host.clone();
        let session_id = watch_id.clone();
        async move {
            shown.set(None);
            let Ok((mut sink, mut frames)) = host.open_frames(protocol::SOCKET_PATH).await else {
                return;
            };
            let attach = ClientMessage::BrowserAttach {
                session_id: session_id.clone(),
            };
            if sink
                .send(serde_json::to_string(&attach).unwrap_or_default())
                .await
                .is_err()
            {
                return;
            }
            let (tx, mut rx) = mpsc::unbounded::<String>();
            out.set(Some(tx));
            let write = async move {
                while let Some(text) = rx.next().await {
                    if sink.send(text).await.is_err() {
                        break;
                    }
                }
            };
            let read = async move {
                while let Some(Ok(frame)) = frames.next().await {
                    let Frame::Text(text) = frame else { continue };
                    if let Ok(ServerMessage::BrowserFrame {
                        session_id: of,
                        url,
                        data,
                    }) = serde_json::from_str::<ServerMessage>(&text)
                        && of == session_id
                    {
                        let size = jpeg_size(&data);
                        shown.set(Some(Shown { url, data, size }));
                    }
                }
            };
            futures::pin_mut!(write, read);
            futures::future::select(write, read).await;
            out.set(None);
        }
    });

    let send = move |message: ClientMessage| {
        if let Some(tx) = out.read().as_ref()
            && let Ok(text) = serde_json::to_string(&message)
        {
            let _ = tx.unbounded_send(text);
        }
    };
    let control_id = session_id.clone();
    let control = move |action: BrowserControlAction| {
        send(ClientMessage::BrowserControl {
            session_id: control_id.clone(),
            action,
        });
    };
    let input_id = session_id.clone();
    let input = use_callback(move |input: BrowserInput| {
        send(ClientMessage::BrowserInput {
            session_id: input_id.clone(),
            input,
        });
    });

    let controlled = activity.read().controlled;
    let using = activity.read().using();
    // Keys go to the page once the user has control.
    use_effect(move || {
        if activity.read().controlled
            && let Some(el) = surface()
        {
            spawn(async move {
                let _ = el.set_focus(true).await;
            });
        }
    });

    let mouse = move |kind: MouseEventKind,
                      at: (f64, f64),
                      button: MouseButton,
                      clicks: u32,
                      delta: (i32, i32),
                      modifiers: u32| {
        let Some(frame) = shown.read().clone() else {
            return;
        };
        let full = frame.size.unwrap_or((drawn().0 as u32, drawn().1 as u32));
        let (x, y) = frame_point(at.0, at.1, drawn(), full);
        input.call(BrowserInput::Mouse {
            event: kind,
            x,
            y,
            width: full.0,
            height: full.1,
            button,
            click_count: clicks,
            delta_x: delta.0,
            delta_y: delta.1,
            modifiers,
        });
    };
    let mut last_move = use_signal(|| 0.0f64);
    let key = move |kind: KeyEventKind, e: KeyboardEvent| {
        if !controlled {
            return;
        }
        e.prevent_default();
        let name = e.key().to_string();
        input.call(BrowserInput::Key {
            event: kind,
            text: if kind == KeyEventKind::Down {
                key_text(&name)
            } else {
                None
            },
            key_code: key_code(&name),
            code: e.code().to_string(),
            key: name,
            modifiers: modifier_bits(e.modifiers()),
        });
    };

    let frame = shown();
    let address = frame.as_ref().map(|f| f.url.clone()).unwrap_or_default();

    rsx! {
        div { class: "flex h-full min-h-0 flex-col",
            div { class: "flex items-center gap-2 border-b border-border px-2 py-1.5",
                Icon { icon: IconType::AppWindow, class: "size-3.5 flex-none text-muted-foreground" }
                input {
                    class: "h-7 min-w-0 flex-1 truncate rounded border border-border bg-muted/40 px-2 text-xs outline-none",
                    "aria-label": t("workspacePanel.browserTab.address"),
                    readonly: true,
                    value: "{address}",
                    placeholder: t("workspacePanel.browserTab.noPageOpen"),
                }
                if using && !controlled {
                    span { class: "flex flex-none items-center gap-1.5 text-xs text-muted-foreground",
                        Icon { icon: IconType::LoaderCircle, class: "size-3.5 animate-spin" }
                        {t("workspacePanel.browserTab.agentIsUsingTheBrowser")}
                    }
                }
                if controlled {
                    button {
                        class: "inline-flex h-7 flex-none items-center gap-1.5 rounded-md bg-primary px-2.5 text-xs font-medium text-primary-foreground",
                        onclick: move |_| control(BrowserControlAction::HandBack),
                        Icon { icon: IconType::Undo2, class: "size-3.5" }
                        {t("workspacePanel.browserTab.handBack")}
                    }
                } else {
                    button {
                        class: "inline-flex h-7 flex-none items-center gap-1.5 rounded-md border border-border px-2.5 text-xs font-medium hover:bg-accent disabled:opacity-50",
                        disabled: frame.is_none(),
                        onclick: move |_| control(BrowserControlAction::Take),
                        Icon { icon: IconType::Hand, class: "size-3.5" }
                        {t("workspacePanel.browserTab.takeControl")}
                    }
                }
            }
            if controlled {
                p { class: "border-b border-border bg-muted/40 px-4 py-1.5 text-xs text-muted-foreground",
                    {t("workspacePanel.browserTab.youHaveControlYourClicks")}
                }
            }
            if let Some(frame) = frame {
                div {
                    class: "flex min-h-0 flex-1 items-start justify-center overflow-auto bg-muted/30 outline-none",
                    role: "application",
                    "aria-label": t("workspacePanel.browserTab.theAgentSPage"),
                    tabindex: if controlled { "0" } else { "-1" },
                    onmounted: move |e| surface.set(Some(e.data())),
                    onkeydown: move |e| key(KeyEventKind::Down, e),
                    onkeyup: move |e| key(KeyEventKind::Up, e),
                    img {
                        class: "max-w-full select-none",
                        src: "data:image/jpeg;base64,{frame.data}",
                        alt: tf(
                            "workspacePanel.browserTab.theAgentSBrowserShowing",
                            &[("value", &if frame.url.is_empty() { t("workspacePanel.browserTab.aPage") } else { frame.url.clone() })],
                        ),
                        draggable: false,
                        onresize: move |e| {
                            if let Ok(size) = e.get_border_box_size() {
                                drawn.set((size.width, size.height));
                            }
                        },
                        onpointerdown: move |e| {
                            if !controlled {
                                return;
                            }
                            e.prevent_default();
                            let at = e.element_coordinates();
                            mouse(
                                MouseEventKind::Down,
                                (at.x, at.y),
                                button_of(e.trigger_button()),
                                1,
                                (0, 0),
                                modifier_bits(e.modifiers()),
                            );
                        },
                        onpointerup: move |e| {
                            if !controlled {
                                return;
                            }
                            e.prevent_default();
                            let at = e.element_coordinates();
                            mouse(
                                MouseEventKind::Up,
                                (at.x, at.y),
                                button_of(e.trigger_button()),
                                1,
                                (0, 0),
                                modifier_bits(e.modifiers()),
                            );
                        },
                        onpointermove: move |e| {
                            if !controlled {
                                return;
                            }
                            // Moves go at most every 40 ms.
                            let now = crate::i18n::now_millis() as f64;
                            if now - last_move() < 40.0 {
                                return;
                            }
                            last_move.set(now);
                            let at = e.element_coordinates();
                            let held = e.held_buttons().contains(dioxus::html::input_data::MouseButton::Primary);
                            mouse(
                                MouseEventKind::Move,
                                (at.x, at.y),
                                if held { MouseButton::Left } else { MouseButton::None },
                                0,
                                (0, 0),
                                modifier_bits(e.modifiers()),
                            );
                        },
                        onwheel: move |e| {
                            if !controlled {
                                return;
                            }
                            let delta = e.delta().strip_units();
                            let full = shown.read().as_ref().and_then(|f| f.size).map(|s| s.0 as f64);
                            let ratio = match full {
                                Some(w) if drawn().0 > 0.0 => w / drawn().0,
                                _ => 1.0,
                            };
                            let at = e.element_coordinates();
                            mouse(
                                MouseEventKind::Wheel,
                                (at.x, at.y),
                                MouseButton::None,
                                0,
                                ((delta.x * ratio).round() as i32, (delta.y * ratio).round() as i32),
                                modifier_bits(e.modifiers()),
                            );
                        },
                    }
                }
            } else {
                div { class: "flex flex-1 items-center justify-center px-6 text-center text-xs text-muted-foreground",
                    {
                        t(
                            if using {
                                "workspacePanel.browserTab.theAgentIsUsingThe"
                            } else {
                                "workspacePanel.browserTab.theAgentSBrowserShows"
                            },
                        )
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event(value: serde_json::Value) -> SessionEvent {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn the_browser_is_in_use_while_its_tool_runs_and_held_while_taken() {
        let mut activity = BrowserActivity::default();
        activity.apply(&event(json!({"type":"tool_call","session_id":"s","call_id":"c1","name":"browser_open","args":{},"turn":1,"step":1})));
        activity.apply(&event(json!({"type":"tool_call","session_id":"s","call_id":"c2","name":"read","args":{},"turn":1,"step":1})));
        assert!(activity.using());
        activity.apply(&event(json!({"type":"tool_result","session_id":"s","call_id":"c1","output":"","is_error":false})));
        assert!(!activity.using());
        activity.apply(&event(
            json!({"type":"browser_control_taken","session_id":"s"}),
        ));
        assert!(activity.controlled);
        activity.apply(&event(
            json!({"type":"browser_control_returned","session_id":"s"}),
        ));
        assert!(!activity.controlled);
    }

    #[test]
    fn a_jpeg_header_gives_the_frame_size() {
        // SOI, an APP0 segment of 4 bytes, then SOF0 for 640x480.
        let bytes: Vec<u8> = vec![
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01,
            0xE0, 0x02, 0x80, 0x03,
        ];
        let mut text = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk.iter().fold(0u32, |a, &b| a << 8 | b as u32) << (8 * (3 - chunk.len()));
            for i in 0..=chunk.len() {
                text.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
            }
            for _ in chunk.len()..3 {
                text.push('=');
            }
        }
        assert_eq!(jpeg_size(&text), Some((640, 480)));
        assert_eq!(jpeg_size("aGVsbG8="), None);
    }

    #[test]
    fn a_point_on_the_drawn_frame_maps_to_its_own_pixels() {
        assert_eq!(
            frame_point(50.0, 25.0, (100.0, 50.0), (1280, 640)),
            (640, 320)
        );
        assert_eq!(
            frame_point(-5.0, 999.0, (100.0, 50.0), (1280, 640)),
            (0, 640)
        );
        assert_eq!(frame_point(1.0, 1.0, (0.0, 0.0), (10, 10)), (0, 0));
    }

    #[test]
    fn keys_carry_their_text_and_codes() {
        assert_eq!(key_text("a").as_deref(), Some("a"));
        assert_eq!(key_text("Enter").as_deref(), Some("\r"));
        assert_eq!(key_text("ArrowLeft"), None);
        assert_eq!(key_code("a"), 65);
        assert_eq!(key_code("Enter"), 13);
        assert_eq!(key_code("F13"), 0);
    }

    #[test]
    fn an_empty_tab_says_where_the_page_will_show() {
        let mut dom = VirtualDom::new(|| {
            use_hook(|| provide_context(crate::host::offline_host()));
            let activity = use_signal(BrowserActivity::default);
            rsx! {
                BrowserTab { session_id: "s1".to_string(), activity }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("shows here when it opens a page"), "{html}");
        assert!(html.contains("Take control"), "{html}");
    }
}
