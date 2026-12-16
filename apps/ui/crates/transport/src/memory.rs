//! An in-memory host socket: it echoes every message and closes the socket
//! when it receives `drop`. The contract tests and the views' tests use it
//! in place of a real host.

use std::{
    cell::{Cell, RefCell},
    pin::Pin,
    rc::Rc,
    task::{Context, Poll},
    time::Duration,
};

use futures::{channel::mpsc, future::LocalBoxFuture, sink::Sink, stream::StreamExt};

use crate::connection::{Connector, Incoming, LinkError, Outgoing};

/// The text that makes the in-memory host close the socket.
pub const DROP: &str = "drop";

/// What the in-memory host saw. Shared by every clone of its connector.
#[derive(Default)]
pub struct MemoryLog {
    /// Every message received, across all sockets, in order.
    pub received: RefCell<Vec<String>>,
    /// How many sockets were opened.
    pub connections: Cell<u32>,
    /// Refuse this many connection attempts before accepting again.
    pub refuse: Cell<u32>,
    /// Every wait the connection asked for.
    pub sleeps: RefCell<Vec<Duration>>,
}

/// A [`Connector`] for the in-memory host. Waits return at once.
#[derive(Clone, Default)]
pub struct MemoryConnector {
    pub log: Rc<MemoryLog>,
}

struct EchoSink {
    log: Rc<MemoryLog>,
    echo: mpsc::UnboundedSender<Result<String, LinkError>>,
}

impl Sink<String> for EchoSink {
    type Error = LinkError;

    fn poll_ready(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), LinkError>> {
        if self.echo.is_closed() {
            Poll::Ready(Err(LinkError("socket closed".into())))
        } else {
            Poll::Ready(Ok(()))
        }
    }

    fn start_send(self: Pin<&mut Self>, text: String) -> Result<(), LinkError> {
        self.log.received.borrow_mut().push(text.clone());
        if text == DROP {
            self.echo.close_channel();
        } else {
            let _ = self.echo.unbounded_send(Ok(text));
        }
        Ok(())
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), LinkError>> {
        Poll::Ready(Ok(()))
    }

    fn poll_close(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), LinkError>> {
        self.echo.close_channel();
        Poll::Ready(Ok(()))
    }
}

impl Connector for MemoryConnector {
    fn connect(
        &self,
        _url: &str,
    ) -> LocalBoxFuture<'static, Result<(Outgoing, Incoming), LinkError>> {
        let log = self.log.clone();
        Box::pin(async move {
            if log.refuse.get() > 0 {
                log.refuse.set(log.refuse.get() - 1);
                return Err(LinkError("connection refused".into()));
            }
            log.connections.set(log.connections.get() + 1);
            let (echo, rx) = mpsc::unbounded();
            let tx: Outgoing = Box::pin(EchoSink { log, echo });
            Ok((tx, rx.boxed_local()))
        })
    }

    fn sleep(&self, delay: Duration) -> LocalBoxFuture<'static, ()> {
        self.log.sleeps.borrow_mut().push(delay);
        Box::pin(futures::future::ready(()))
    }
}
