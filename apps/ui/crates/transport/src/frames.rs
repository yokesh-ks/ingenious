//! Sockets that keep binary frames, for a stream that is not the host's
//! message socket: a terminal's output arrives as raw bytes (Issue #628).

use futures::{future::LocalBoxFuture, stream::LocalBoxStream};

use crate::connection::{LinkError, Outgoing};

/// One frame from such a socket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    Text(String),
    Binary(Vec<u8>),
}

/// The receiving half of such a socket. It ends when the socket closes.
pub type FrameIncoming = LocalBoxStream<'static, Result<Frame, LinkError>>;

/// Opens such a socket to `url` with this target's WebSocket.
pub fn open(url: &str) -> LocalBoxFuture<'static, Result<(Outgoing, FrameIncoming), LinkError>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::native::open_frames(url)
    }
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::open_frames(url)
    }
}
