//! The web app's socket: the browser's WebSocket to the paired host.
//!
//! Written on `web-sys` directly so the socket's handlers are taken off
//! before it is closed: a close event that arrives after the Rust side is
//! gone must find nothing to call.

use std::{
    cell::RefCell,
    pin::Pin,
    rc::Rc,
    task::{Context, Poll},
    time::Duration,
};

use futures::{
    channel::{mpsc, oneshot},
    future::LocalBoxFuture,
    sink::Sink,
    stream::{Stream, StreamExt},
};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{CloseEvent, Event, MessageEvent, WebSocket};

use crate::connection::{Connector, Incoming, LinkError, Outgoing};
use crate::frames::{Frame, FrameIncoming};

/// Opens WebSockets with the browser's WebSocket API.
#[derive(Clone, Copy, Debug, Default)]
pub struct WebConnector;

/// Owns the socket and its handlers. When the last half is dropped the
/// handlers come off first, then the socket closes.
struct Socket {
    ws: WebSocket,
    _on_open: Closure<dyn FnMut(Event)>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_close: Closure<dyn FnMut(CloseEvent)>,
    _on_error: Closure<dyn FnMut(Event)>,
}

impl Drop for Socket {
    fn drop(&mut self) {
        self.ws.set_onopen(None);
        self.ws.set_onmessage(None);
        self.ws.set_onclose(None);
        self.ws.set_onerror(None);
        let _ = self.ws.close();
    }
}

struct Sender(Rc<Socket>);

impl Sink<String> for Sender {
    type Error = LinkError;

    fn poll_ready(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), LinkError>> {
        Poll::Ready(if self.0.ws.ready_state() == WebSocket::OPEN {
            Ok(())
        } else {
            Err(LinkError("socket closed".into()))
        })
    }

    fn start_send(self: Pin<&mut Self>, text: String) -> Result<(), LinkError> {
        self.0
            .ws
            .send_with_str(&text)
            .map_err(|e| LinkError(format!("{e:?}")))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), LinkError>> {
        Poll::Ready(Ok(()))
    }

    fn poll_close(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), LinkError>> {
        let _ = self.0.ws.close();
        Poll::Ready(Ok(()))
    }
}

struct Receiver {
    _socket: Rc<Socket>,
    messages: mpsc::UnboundedReceiver<Frame>,
}

impl Stream for Receiver {
    type Item = Result<Frame, LinkError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.messages.poll_next_unpin(cx).map(|m| m.map(Ok))
    }
}

impl Connector for WebConnector {
    fn connect(
        &self,
        url: &str,
    ) -> LocalBoxFuture<'static, Result<(Outgoing, Incoming), LinkError>> {
        let opening = open(url.to_owned());
        Box::pin(async move {
            let (tx, rx) = opening.await?;
            let rx: Incoming = rx
                .filter_map(|frame| {
                    futures::future::ready(match frame {
                        Ok(Frame::Text(text)) => Some(Ok(text)),
                        Ok(Frame::Binary(_)) => None,
                        Err(e) => Some(Err(e)),
                    })
                })
                .boxed_local();
            Ok((tx, rx))
        })
    }

    fn sleep(&self, delay: Duration) -> LocalBoxFuture<'static, ()> {
        let ms = u32::try_from(delay.as_millis()).unwrap_or(u32::MAX);
        Box::pin(gloo_timers::future::TimeoutFuture::new(ms))
    }
}

/// Opens a socket that keeps binary frames, such as a terminal's output.
pub fn open_frames(
    url: &str,
) -> LocalBoxFuture<'static, Result<(Outgoing, FrameIncoming), LinkError>> {
    open(url.to_owned())
}

fn open(url: String) -> LocalBoxFuture<'static, Result<(Outgoing, FrameIncoming), LinkError>> {
    Box::pin(async move {
        let ws = WebSocket::new(&url).map_err(|e| LinkError(format!("{e:?}")))?;
        ws.set_binary_type(web_sys::BinaryType::Arraybuffer);
        let (opened_tx, opened) = oneshot::channel::<bool>();
        let opened_tx = Rc::new(RefCell::new(Some(opened_tx)));
        let (messages_tx, messages) = mpsc::unbounded::<Frame>();

        let open = opened_tx.clone();
        let on_open = Closure::<dyn FnMut(Event)>::new(move |_| {
            if let Some(tx) = open.borrow_mut().take() {
                let _ = tx.send(true);
            }
        });
        let tx = messages_tx.clone();
        let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
            let data = e.data();
            let frame = if let Some(text) = data.as_string() {
                Frame::Text(text)
            } else if data.is_instance_of::<js_sys::ArrayBuffer>() {
                Frame::Binary(js_sys::Uint8Array::new(&data).to_vec())
            } else {
                return;
            };
            let _ = tx.unbounded_send(frame);
        });
        let close = opened_tx.clone();
        let tx = messages_tx.clone();
        let on_close = Closure::<dyn FnMut(CloseEvent)>::new(move |_| {
            if let Some(open) = close.borrow_mut().take() {
                let _ = open.send(false);
            }
            tx.close_channel();
        });
        let error = opened_tx;
        let tx = messages_tx;
        let on_error = Closure::<dyn FnMut(Event)>::new(move |_| {
            if let Some(open) = error.borrow_mut().take() {
                let _ = open.send(false);
            }
            tx.close_channel();
        });
        ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));
        ws.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        let socket = Rc::new(Socket {
            ws,
            _on_open: on_open,
            _on_message: on_message,
            _on_close: on_close,
            _on_error: on_error,
        });

        if opened.await != Ok(true) {
            return Err(LinkError(format!("could not open {url}")));
        }
        let tx: Outgoing = Box::pin(Sender(socket.clone()));
        let rx: FrameIncoming = Receiver {
            _socket: socket,
            messages,
        }
        .boxed_local();
        Ok((tx, rx))
    })
}

/// The host that served this page: the web app always talks to the host
/// it was loaded from.
pub fn page_origin() -> Option<String> {
    web_sys::window()?.location().origin().ok()
}
