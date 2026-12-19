//! Connections the messaging gateways open themselves (#529): TCP with
//! TLS for IMAP and SMTP, and websockets for Discord's and Slack's live
//! events. Certificates are checked against the system's trust store.
//! Plain connections are allowed only to this computer, which is how the
//! tests reach their fakes.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::ClientConfig;
use tokio_rustls::{client::TlsStream, TlsConnector};
use tokio_tungstenite::WebSocketStream;

/// How long opening a connection may take.
pub const CONNECT: Duration = Duration::from_secs(20);

/// A connection, with or without TLS.
pub enum Stream {
    Plain(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
}

impl AsyncRead for Stream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Stream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_flush(cx),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_shutdown(cx),
        }
    }
}

/// Whether `host` is this computer, the only place plain connections go.
pub fn is_local(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]")
}

fn connector() -> Result<TlsConnector, String> {
    static CONFIG: OnceLock<Result<Arc<ClientConfig>, String>> = OnceLock::new();
    let config = CONFIG.get_or_init(|| {
        use rustls_platform_verifier::ConfigVerifierExt;
        ClientConfig::with_platform_verifier()
            .map(Arc::new)
            .map_err(|e| format!("cannot check certificates: {e}"))
    });
    config.clone().map(TlsConnector::from)
}

/// Opens a plain TCP connection to `host`.
pub async fn tcp(host: &str, port: u16) -> Result<TcpStream, String> {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    tokio::time::timeout(CONNECT, TcpStream::connect((host, port)))
        .await
        .map_err(|_| format!("{host}:{port} did not answer"))?
        .map_err(|e| format!("cannot reach {host}:{port}: {e}"))
}

/// Adds TLS to `tcp`, checking that the certificate is `host`'s.
pub async fn upgrade(tcp: TcpStream, host: &str) -> Result<Stream, String> {
    let name =
        ServerName::try_from(host.to_owned()).map_err(|_| format!("{host} is not a host"))?;
    let tls = tokio::time::timeout(CONNECT, connector()?.connect(name, tcp))
        .await
        .map_err(|_| format!("{host} did not finish the TLS handshake"))?
        .map_err(|e| format!("cannot talk securely to {host}: {e}"))?;
    Ok(Stream::Tls(Box::new(tls)))
}

/// Opens a connection to `host`, with TLS unless `plain` and `host` is
/// this computer.
pub async fn connect(host: &str, port: u16, plain: bool) -> Result<Stream, String> {
    let tcp = tcp(host, port).await?;
    if plain && is_local(host) {
        return Ok(Stream::Plain(tcp));
    }
    upgrade(tcp, host).await
}

/// Opens the websocket at `url`: `wss://`, or `ws://` to this computer.
pub async fn websocket(url: &str) -> Result<WebSocketStream<Stream>, String> {
    let (secure, rest) = if let Some(rest) = url.strip_prefix("wss://") {
        (true, rest)
    } else if let Some(rest) = url.strip_prefix("ws://") {
        (false, rest)
    } else {
        return Err("the events address is not a websocket".into());
    };
    let authority = rest.split(['/', '?']).next().unwrap_or(rest);
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.ends_with(']') || authority.starts_with('[') => match p.parse() {
            Ok(port) => (h, port),
            Err(_) => (authority, if secure { 443 } else { 80 }),
        },
        _ => (authority, if secure { 443 } else { 80 }),
    };
    if !secure && !is_local(host) {
        return Err("events must come over a secure websocket".into());
    }
    let stream = connect(host, port, !secure).await?;
    let (socket, _) = tokio::time::timeout(CONNECT, tokio_tungstenite::client_async(url, stream))
        .await
        .map_err(|_| "the events connection did not open".to_owned())?
        .map_err(|e| format!("cannot open the events connection: {e}"))?;
    Ok(socket)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_counts_as_local() {
        assert!(is_local("127.0.0.1"));
        assert!(is_local("localhost"));
        assert!(!is_local("imap.example.com"));
    }

    #[tokio::test]
    async fn a_plain_websocket_goes_only_to_this_computer() {
        let err = websocket("ws://example.com/socket").await.err().unwrap();
        assert!(err.contains("secure"), "{err}");
        assert!(websocket("http://x").await.is_err());
    }
}
