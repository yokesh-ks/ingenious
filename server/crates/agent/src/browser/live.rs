//! The live view of the agent's browser (PRD §6.2 Workspace panel): while
//! at least one Browser tab watches, the page is screencast as JPEG frames,
//! each acknowledged so the browser sends the next, and relayed with the
//! page's address. With nobody watching the screencast stops; the browser
//! itself goes on.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use serde_json::{json, Value};
use tokio::{sync::broadcast, task::JoinHandle};

use super::cdp::{Cdp, CdpEvent};

/// One frame of a session's page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub session_id: String,
    pub url: String,
    /// A base64-encoded JPEG.
    pub data: String,
}

impl From<Frame> for api_types::ServerMessage {
    fn from(frame: Frame) -> Self {
        Self::BrowserFrame {
            session_id: frame.session_id,
            url: frame.url,
            data: frame.data,
        }
    }
}

/// The page area a frame shows, in CSS pixels of the page's viewport, as
/// the frame's metadata gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub width: f64,
    pub height: f64,
    /// Where the page starts below the top of the frame.
    pub offset_top: f64,
}

impl Screen {
    /// Scales a point in the pixels of a `width` by `height` frame to the
    /// page's viewport, in CSS pixels.
    pub fn to_viewport(&self, x: u32, y: u32, width: u32, height: u32) -> (f64, f64) {
        let (sx, sy) = self.scale(width, height);
        (x as f64 * sx, y as f64 * sy - self.offset_top)
    }

    /// How many viewport pixels one pixel of a `width` by `height` frame is,
    /// across and down.
    fn scale(&self, width: u32, height: u32) -> (f64, f64) {
        (
            self.width / width.max(1) as f64,
            self.height / height.max(1) as f64,
        )
    }

    fn from_metadata(metadata: &Value) -> Option<Self> {
        Some(Self {
            width: metadata["deviceWidth"].as_f64()?,
            height: metadata["deviceHeight"].as_f64()?,
            offset_top: metadata["offsetTop"].as_f64().unwrap_or(0.0),
        })
    }
}

/// The screencast's settings: JPEG frames at most 1280 pixels wide.
fn screencast_params() -> Value {
    json!({ "format": "jpeg", "quality": 70, "maxWidth": 1280, "maxHeight": 1280 })
}

#[derive(Default)]
struct Seen {
    url: String,
    main_frame: Option<String>,
    last: Option<Frame>,
    screen: Option<Screen>,
}

pub struct Live {
    cdp: Arc<Cdp>,
    seen: Arc<Mutex<Seen>>,
    /// Whether anyone watches; [`Live::sync`] makes the screencast match.
    wanted: AtomicBool,
    /// Whether the screencast runs; the lock orders starts and stops.
    streaming: tokio::sync::Mutex<bool>,
    pump: JoinHandle<()>,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.pump.abort();
    }
}

impl Live {
    /// Follows the page of `cdp` for `session_id`, sending its frames to
    /// `sink` once the screencast is wanted and synced.
    pub fn new(session_id: &str, cdp: Arc<Cdp>, sink: broadcast::Sender<Frame>) -> Self {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let mut events = cdp.events();
        let pump = {
            let (cdp, seen, session_id) = (cdp.clone(), seen.clone(), session_id.to_string());
            tokio::spawn(async move {
                loop {
                    match events.recv().await {
                        Ok(event) => {
                            if let Some(frame) = take_event(&cdp, &seen, &session_id, event) {
                                let _ = sink.send(frame);
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            })
        };
        Self {
            cdp,
            seen,
            wanted: AtomicBool::new(false),
            streaming: tokio::sync::Mutex::new(false),
            pump,
        }
    }

    /// Says whether anyone watches. Call [`Live::sync`] afterwards.
    pub fn want(&self, watched: bool) {
        self.wanted.store(watched, Ordering::SeqCst);
    }

    /// Starts or stops the screencast to match the last [`Live::want`];
    /// calls in any order end in that state.
    pub async fn sync(&self) {
        let mut streaming = self.streaming.lock().await;
        let want = self.wanted.load(Ordering::SeqCst);
        if want == *streaming {
            return;
        }
        let (method, params) = if want {
            ("Page.startScreencast", screencast_params())
        } else {
            ("Page.stopScreencast", json!({}))
        };
        match self.cdp.call(method, params).await {
            Ok(_) => *streaming = want,
            Err(err) => tracing::debug!(%err, method, "cannot change the browser's screencast"),
        }
    }

    /// The newest frame, for a tab that starts watching.
    pub fn last_frame(&self) -> Option<Frame> {
        self.seen.lock().unwrap().last.clone()
    }

    /// The page area the newest frame shows.
    pub fn screen(&self) -> Option<Screen> {
        self.seen.lock().unwrap().screen
    }

    /// Sends the user's `input` to the page, scaling a pointer position
    /// from the frame the user saw to the page's viewport.
    pub async fn dispatch(&self, input: &api_types::BrowserInput) -> Result<(), String> {
        let (method, params) = input_command(input, self.screen())?;
        self.cdp.call(method, params).await.map(|_| ())
    }

    /// The page's address as the browser last reported it.
    pub fn url(&self) -> String {
        self.seen.lock().unwrap().url.clone()
    }
}

/// The DevTools command that sends `input` to a page whose frames show
/// `screen`.
pub fn input_command(
    input: &api_types::BrowserInput,
    screen: Option<Screen>,
) -> Result<(&'static str, Value), String> {
    use api_types::{BrowserInput, KeyEventKind, MouseButton, MouseEventKind};
    match input {
        BrowserInput::Mouse {
            event,
            x,
            y,
            width,
            height,
            button,
            click_count,
            delta_x,
            delta_y,
            modifiers,
        } => {
            let screen = screen.ok_or("the page has not been shown yet")?;
            let (vx, vy) = screen.to_viewport(*x, *y, *width, *height);
            let (sx, sy) = screen.scale(*width, *height);
            let kind = match event {
                MouseEventKind::Down => "mousePressed",
                MouseEventKind::Up => "mouseReleased",
                MouseEventKind::Move => "mouseMoved",
                MouseEventKind::Wheel => "mouseWheel",
            };
            let button = match button {
                MouseButton::None => "none",
                MouseButton::Left => "left",
                MouseButton::Middle => "middle",
                MouseButton::Right => "right",
            };
            Ok((
                "Input.dispatchMouseEvent",
                json!({
                    "type": kind,
                    "x": vx,
                    "y": vy,
                    "button": button,
                    "clickCount": click_count,
                    "deltaX": *delta_x as f64 * sx,
                    "deltaY": *delta_y as f64 * sy,
                    "modifiers": modifiers,
                }),
            ))
        }
        BrowserInput::Key {
            event,
            key,
            code,
            text,
            key_code,
            modifiers,
        } => {
            let text = text.as_deref().filter(|t| !t.is_empty());
            // A key that types text goes down as `keyDown`, which inserts
            // it; one that does not, such as an arrow, as `rawKeyDown`.
            let kind = match (event, text) {
                (KeyEventKind::Down, Some(_)) => "keyDown",
                (KeyEventKind::Down, None) => "rawKeyDown",
                (KeyEventKind::Up, _) => "keyUp",
            };
            let mut params = json!({
                "type": kind,
                "key": key,
                "code": code,
                "windowsVirtualKeyCode": key_code,
                "modifiers": modifiers,
            });
            if let (Some(text), KeyEventKind::Down) = (text, event) {
                params["text"] = json!(text);
            }
            Ok(("Input.dispatchKeyEvent", params))
        }
    }
}

/// Folds one browser event into what the view has seen; a screencast frame
/// is acknowledged and returned to relay.
fn take_event(
    cdp: &Arc<Cdp>,
    seen: &Mutex<Seen>,
    session_id: &str,
    event: CdpEvent,
) -> Option<Frame> {
    let params = &event.params;
    match event.method.as_str() {
        "Page.screencastFrame" => {
            if let Some(id) = params["sessionId"].as_i64() {
                let cdp = cdp.clone();
                tokio::spawn(async move {
                    let _ = cdp
                        .call("Page.screencastFrameAck", json!({ "sessionId": id }))
                        .await;
                });
            }
            let data = params["data"].as_str()?.to_string();
            let mut seen = seen.lock().unwrap();
            if let Some(screen) = Screen::from_metadata(&params["metadata"]) {
                seen.screen = Some(screen);
            }
            let frame = Frame {
                session_id: session_id.to_string(),
                url: seen.url.clone(),
                data,
            };
            seen.last = Some(frame.clone());
            Some(frame)
        }
        "Page.frameNavigated" => {
            let frame = &params["frame"];
            if frame["parentId"].is_null() {
                let mut seen = seen.lock().unwrap();
                seen.url = frame["url"].as_str().unwrap_or_default().to_string();
                seen.main_frame = frame["id"].as_str().map(str::to_string);
            }
            None
        }
        "Page.navigatedWithinDocument" => {
            let mut seen = seen.lock().unwrap();
            if seen.main_frame.as_deref() == params["frameId"].as_str() {
                seen.url = params["url"].as_str().unwrap_or_default().to_string();
            }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use futures_util::{SinkExt, StreamExt};
    use tokio::{net::TcpListener, sync::mpsc};
    use tokio_tungstenite::tungstenite::Message;

    use super::*;

    /// A stand-in browser: answers every request with an empty result,
    /// reports each request's method on `calls`, and sends what arrives on
    /// the returned sender as events.
    async fn fake_browser() -> (
        String,
        mpsc::UnboundedReceiver<Value>,
        mpsc::UnboundedSender<Value>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (calls_tx, calls) = mpsc::unbounded_channel();
        let (events, mut events_rx) = mpsc::unbounded_channel::<Value>();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            let (mut sink, mut source) = socket.split();
            loop {
                tokio::select! {
                    message = source.next() => {
                        let Some(Ok(Message::Text(text))) = message else { break };
                        let request: Value = serde_json::from_str(text.as_str()).unwrap();
                        let reply = json!({ "id": request["id"], "result": {} });
                        let _ = calls_tx.send(request);
                        sink.send(Message::text(reply.to_string())).await.unwrap();
                    }
                    event = events_rx.recv() => {
                        let Some(event) = event else { break };
                        sink.send(Message::text(event.to_string())).await.unwrap();
                    }
                }
            }
        });
        (url, calls, events)
    }

    async fn next_call(calls: &mut mpsc::UnboundedReceiver<Value>) -> Value {
        tokio::time::timeout(Duration::from_secs(2), calls.recv())
            .await
            .expect("timed out waiting for a request")
            .unwrap()
    }

    #[tokio::test]
    async fn streams_acknowledged_frames_with_the_address_only_while_watched() {
        let (url, mut calls, events) = fake_browser().await;
        let cdp = Arc::new(Cdp::connect(&url).await.unwrap());
        let (sink, mut frames) = broadcast::channel(8);
        let live = Live::new("s1", cdp, sink);

        live.want(true);
        live.sync().await;
        let start = next_call(&mut calls).await;
        assert_eq!(start["method"], "Page.startScreencast");
        assert_eq!(start["params"]["format"], "jpeg");
        assert_eq!(start["params"]["maxWidth"], 1280);
        // Already streaming: a second sync asks nothing.
        live.sync().await;

        events
            .send(json!({ "method": "Page.frameNavigated",
                          "params": { "frame": { "id": "main", "url": "https://example.com/" } } }))
            .unwrap();
        events
            .send(json!({ "method": "Page.screencastFrame",
                          "params": { "data": "/9j/AA==", "sessionId": 7,
                                      "metadata": { "deviceWidth": 800, "deviceHeight": 600, "offsetTop": 0 } } }))
            .unwrap();
        let frame = tokio::time::timeout(Duration::from_secs(2), frames.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            frame,
            Frame {
                session_id: "s1".into(),
                url: "https://example.com/".into(),
                data: "/9j/AA==".into(),
            }
        );
        let ack = next_call(&mut calls).await;
        assert_eq!(ack["method"], "Page.screencastFrameAck");
        assert_eq!(ack["params"]["sessionId"], 7);
        assert_eq!(live.last_frame(), Some(frame));
        assert_eq!(
            live.screen(),
            Some(Screen {
                width: 800.0,
                height: 600.0,
                offset_top: 0.0
            })
        );

        // A link inside the page changes the address of later frames.
        events
            .send(json!({ "method": "Page.navigatedWithinDocument",
                          "params": { "frameId": "main", "url": "https://example.com/#b" } }))
            .unwrap();
        events
            .send(json!({ "method": "Page.screencastFrame",
                          "params": { "data": "/9j/AQ==", "sessionId": 8, "metadata": {} } }))
            .unwrap();
        let frame = tokio::time::timeout(Duration::from_secs(2), frames.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(frame.url, "https://example.com/#b");
        assert_eq!(
            next_call(&mut calls).await["method"],
            "Page.screencastFrameAck"
        );

        live.want(false);
        live.sync().await;
        assert_eq!(next_call(&mut calls).await["method"], "Page.stopScreencast");
    }

    #[test]
    fn scales_frame_pixels_to_the_page_viewport() {
        let screen = Screen {
            width: 1600.0,
            height: 900.0,
            offset_top: 0.0,
        };
        // A 1280-wide frame of a 1600-wide page, shown at 640 by 360.
        assert_eq!(screen.to_viewport(320, 180, 640, 360), (800.0, 450.0));
        assert_eq!(screen.to_viewport(0, 0, 640, 360), (0.0, 0.0));
        let below_a_bar = Screen {
            offset_top: 20.0,
            ..screen
        };
        assert_eq!(below_a_bar.to_viewport(320, 180, 640, 360), (800.0, 430.0));
    }

    #[test]
    fn turns_clicks_wheels_and_keys_into_input_commands() {
        use api_types::{BrowserInput, KeyEventKind, MouseButton, MouseEventKind};
        let screen = Some(Screen {
            width: 800.0,
            height: 600.0,
            offset_top: 0.0,
        });
        let click = BrowserInput::Mouse {
            event: MouseEventKind::Down,
            x: 200,
            y: 150,
            width: 400,
            height: 300,
            button: MouseButton::Left,
            click_count: 1,
            delta_x: 0,
            delta_y: 0,
            modifiers: 0,
        };
        let (method, params) = input_command(&click, screen).unwrap();
        assert_eq!(method, "Input.dispatchMouseEvent");
        assert_eq!(params["type"], "mousePressed");
        assert_eq!(params["x"], 400.0);
        assert_eq!(params["y"], 300.0);
        assert_eq!(params["button"], "left");
        assert_eq!(params["clickCount"], 1);

        let wheel = BrowserInput::Mouse {
            event: MouseEventKind::Wheel,
            x: 0,
            y: 0,
            width: 400,
            height: 300,
            button: MouseButton::None,
            click_count: 0,
            delta_x: 0,
            delta_y: 50,
            modifiers: 0,
        };
        let (_, params) = input_command(&wheel, screen).unwrap();
        assert_eq!(params["type"], "mouseWheel");
        assert_eq!(params["deltaY"], 100.0);

        assert!(
            input_command(&click, None).is_err(),
            "a click needs a frame to place it"
        );

        let typed = BrowserInput::Key {
            event: KeyEventKind::Down,
            key: "a".into(),
            code: "KeyA".into(),
            text: Some("a".into()),
            key_code: 65,
            modifiers: 0,
        };
        let (method, params) = input_command(&typed, None).unwrap();
        assert_eq!(method, "Input.dispatchKeyEvent");
        assert_eq!(params["type"], "keyDown");
        assert_eq!(params["text"], "a");
        let arrow = BrowserInput::Key {
            event: KeyEventKind::Down,
            key: "ArrowDown".into(),
            code: "ArrowDown".into(),
            text: None,
            key_code: 40,
            modifiers: 0,
        };
        let (_, params) = input_command(&arrow, None).unwrap();
        assert_eq!(params["type"], "rawKeyDown");
        assert!(params.get("text").is_none());
    }

    #[test]
    fn a_frame_becomes_a_browser_frame_message() {
        let message: api_types::ServerMessage = Frame {
            session_id: "s1".into(),
            url: "u".into(),
            data: "d".into(),
        }
        .into();
        assert_eq!(
            message,
            api_types::ServerMessage::BrowserFrame {
                session_id: "s1".into(),
                url: "u".into(),
                data: "d".into()
            }
        );
    }
}
