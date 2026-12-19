//! The desktop app's socket: a WebSocket to the local host, on Tokio.

use std::time::Duration;

use futures::{
    future::LocalBoxFuture,
    sink::SinkExt,
    stream::{self, StreamExt},
};
use tokio_tungstenite::tungstenite::Message;

use crate::connection::{Connector, Incoming, LinkError, Outgoing};
use crate::frames::{Frame, FrameIncoming};

/// Opens WebSockets with tokio-tungstenite.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeConnector;

impl Connector for NativeConnector {
    fn connect(
        &self,
        url: &str,
    ) -> LocalBoxFuture<'static, Result<(Outgoing, Incoming), LinkError>> {
        let url = url.to_owned();
        Box::pin(async move {
            let (socket, _) = tokio_tungstenite::connect_async(url.as_str())
                .await
                .map_err(|e| LinkError(e.to_string()))?;
            let (sink, source) = socket.split();
            let tx: Outgoing = Box::pin(sink.sink_map_err(|e| LinkError(e.to_string())).with(
                |text: String| futures::future::ready(Ok::<_, LinkError>(Message::text(text))),
            ));
            let rx: Incoming = source
                .take_while(|m| futures::future::ready(!matches!(m, Ok(Message::Close(_)))))
                .filter_map(|m| {
                    futures::future::ready(match m {
                        Ok(Message::Text(text)) => Some(Ok(text.to_string())),
                        Ok(_) => None,
                        Err(e) => Some(Err(LinkError(e.to_string()))),
                    })
                })
                .chain(stream::empty())
                .boxed_local();
            Ok((tx, rx))
        })
    }

    fn sleep(&self, delay: Duration) -> LocalBoxFuture<'static, ()> {
        Box::pin(tokio::time::sleep(delay))
    }
}

/// Opens a socket that keeps binary frames, such as a terminal's output.
pub fn open_frames(
    url: &str,
) -> LocalBoxFuture<'static, Result<(Outgoing, FrameIncoming), LinkError>> {
    let url = url.to_owned();
    Box::pin(async move {
        let (socket, _) = tokio_tungstenite::connect_async(url.as_str())
            .await
            .map_err(|e| LinkError(e.to_string()))?;
        let (sink, source) = socket.split();
        let tx: Outgoing = Box::pin(
            sink.sink_map_err(|e| LinkError(e.to_string()))
                .with(|text: String| {
                    futures::future::ready(Ok::<_, LinkError>(Message::text(text)))
                }),
        );
        let rx: FrameIncoming = source
            .take_while(|m| futures::future::ready(!matches!(m, Ok(Message::Close(_)))))
            .filter_map(|m| {
                futures::future::ready(match m {
                    Ok(Message::Text(text)) => Some(Ok(Frame::Text(text.to_string()))),
                    Ok(Message::Binary(bytes)) => Some(Ok(Frame::Binary(bytes.to_vec()))),
                    Ok(_) => None,
                    Err(e) => Some(Err(LinkError(e.to_string()))),
                })
            })
            .boxed_local();
        Ok((tx, rx))
    })
}
