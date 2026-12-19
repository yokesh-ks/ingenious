//! One reconnecting, resuming connection, independent of the socket.

use std::{collections::BTreeMap, time::Duration};

use futures::{
    channel::mpsc,
    future::LocalBoxFuture,
    sink::{Sink, SinkExt},
    stream::{LocalBoxStream, StreamExt},
};

/// Why a socket failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkError(pub String);

impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LinkError {}

/// The sending half of an open socket.
pub type Outgoing = std::pin::Pin<Box<dyn Sink<String, Error = LinkError>>>;
/// The receiving half of an open socket. It ends when the socket closes.
pub type Incoming = LocalBoxStream<'static, Result<String, LinkError>>;

/// Opens sockets and waits between attempts. This is all a target supplies.
pub trait Connector: 'static {
    /// Open a socket to `url`.
    fn connect(
        &self,
        url: &str,
    ) -> LocalBoxFuture<'static, Result<(Outgoing, Incoming), LinkError>>;
    /// Wait `delay` without blocking the UI thread.
    fn sleep(&self, delay: Duration) -> LocalBoxFuture<'static, ()>;
}

/// How long to wait before each reconnect attempt: doubling from `first`
/// up to `max`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Backoff {
    pub first: Duration,
    pub max: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self {
            first: Duration::from_millis(250),
            max: Duration::from_secs(10),
        }
    }
}

impl Backoff {
    /// The wait before attempt `attempt` (0 for the first retry).
    pub fn delay(&self, attempt: u32) -> Duration {
        let factor = 1u32.checked_shl(attempt.min(31)).unwrap_or(u32::MAX);
        self.first.saturating_mul(factor).min(self.max)
    }
}

/// What the connection tells the UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A socket opened. `resumed` is true when it replaced a lost one: the
    /// subscriptions were re-sent, and anything paged by cursor should be
    /// fetched from the last cursor.
    Connected { resumed: bool },
    /// The socket closed or could not open; the connection will retry.
    Disconnected,
    /// A message from the host.
    Message(String),
}

enum Command {
    Send(String),
    Subscribe(String, String),
    Unsubscribe(String),
    Close,
}

/// The UI's handle on a connection. Cheap to clone; every clone talks to
/// the same connection.
#[derive(Clone)]
pub struct Client {
    commands: mpsc::UnboundedSender<Command>,
}

impl Client {
    /// Send `text` now, or as soon as a socket is open.
    pub fn send(&self, text: impl Into<String>) {
        let _ = self.commands.unbounded_send(Command::Send(text.into()));
    }

    /// Send `text` now and again after every reconnect, until
    /// [`Client::unsubscribe`] with the same `key`.
    pub fn subscribe(&self, key: impl Into<String>, text: impl Into<String>) {
        let _ = self
            .commands
            .unbounded_send(Command::Subscribe(key.into(), text.into()));
    }

    /// Stop re-sending the subscription `key`.
    pub fn unsubscribe(&self, key: impl Into<String>) {
        let _ = self
            .commands
            .unbounded_send(Command::Unsubscribe(key.into()));
    }

    /// Close the connection for good.
    pub fn close(&self) {
        let _ = self.commands.unbounded_send(Command::Close);
    }
}

/// Start a connection to `url`. Returns the handle, the events and the
/// driver: a future the caller spawns on its executor (Dioxus `spawn` in
/// the app, a test runtime in tests). The driver ends after
/// [`Client::close`] or when every [`Client`] is dropped.
pub fn connect<C: Connector>(
    connector: C,
    url: impl Into<String>,
    backoff: Backoff,
) -> (
    Client,
    mpsc::UnboundedReceiver<Event>,
    LocalBoxFuture<'static, ()>,
) {
    let (commands, rx) = mpsc::unbounded();
    let (events, events_rx) = mpsc::unbounded();
    let driver = Box::pin(drive(connector, url.into(), backoff, rx, events));
    (Client { commands }, events_rx, driver)
}

async fn drive<C: Connector>(
    connector: C,
    url: String,
    backoff: Backoff,
    mut commands: mpsc::UnboundedReceiver<Command>,
    events: mpsc::UnboundedSender<Event>,
) {
    let mut subscriptions = BTreeMap::<String, String>::new();
    let mut queued = Vec::<String>::new();
    let mut attempt = 0u32;
    let mut connected_before = false;
    loop {
        match connector.connect(&url).await {
            Ok((mut tx, rx)) => {
                attempt = 0;
                let _ = events.unbounded_send(Event::Connected {
                    resumed: connected_before,
                });
                connected_before = true;
                let mut ok = true;
                for text in subscriptions.values().cloned().chain(queued.drain(..)) {
                    if tx.send(text).await.is_err() {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    let mut rx = rx.fuse();
                    loop {
                        futures::select_biased! {
                            command = commands.next() => match command {
                                Some(Command::Send(text)) => {
                                    if tx.send(text.clone()).await.is_err() {
                                        queued.push(text);
                                        break;
                                    }
                                }
                                Some(Command::Subscribe(key, text)) => {
                                    subscriptions.insert(key, text.clone());
                                    if tx.send(text).await.is_err() {
                                        break;
                                    }
                                }
                                Some(Command::Unsubscribe(key)) => {
                                    subscriptions.remove(&key);
                                }
                                Some(Command::Close) | None => {
                                    let _ = tx.close().await;
                                    return;
                                }
                            },
                            incoming = rx.next() => match incoming {
                                Some(Ok(text)) => {
                                    let _ = events.unbounded_send(Event::Message(text));
                                }
                                Some(Err(_)) | None => break,
                            },
                        }
                    }
                }
                let _ = events.unbounded_send(Event::Disconnected);
            }
            Err(_) => {
                if attempt == 0 && !connected_before {
                    let _ = events.unbounded_send(Event::Disconnected);
                }
            }
        }
        // Wait before the next attempt, still taking commands so a close is
        // not held up and sends made while offline go out on reconnect.
        let mut wait = futures::FutureExt::fuse(connector.sleep(backoff.delay(attempt)));
        attempt = attempt.saturating_add(1);
        loop {
            futures::select_biased! {
                command = commands.next() => match command {
                    Some(Command::Send(text)) => queued.push(text),
                    Some(Command::Subscribe(key, text)) => {
                        subscriptions.insert(key, text);
                    }
                    Some(Command::Unsubscribe(key)) => {
                        subscriptions.remove(&key);
                    }
                    Some(Command::Close) | None => return,
                },
                () = wait => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_up_to_the_cap() {
        let b = Backoff {
            first: Duration::from_millis(100),
            max: Duration::from_secs(1),
        };
        assert_eq!(b.delay(0), Duration::from_millis(100));
        assert_eq!(b.delay(1), Duration::from_millis(200));
        assert_eq!(b.delay(3), Duration::from_millis(800));
        assert_eq!(b.delay(4), Duration::from_secs(1));
        assert_eq!(b.delay(200), Duration::from_secs(1));
    }
}
