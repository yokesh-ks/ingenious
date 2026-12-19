//! Refuses cross-site writes (PRD 2.0 §7, §22). A web page open in the
//! user's browser can send a form post or open a WebSocket to the host on
//! this machine, and the host trusts this machine; so a write, or a
//! WebSocket, that a browser says came from another site is refused
//! unless it carries a token. Requests from tools without a browser carry
//! no `Origin` and are unaffected.

use axum::{
    extract::Request,
    http::{header, HeaderMap, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

/// Origins of the desktop app's webview, which talks to its own host.
const DESKTOP_ORIGINS: &[&str] = &[
    "dioxus://index.html",
    "http://dioxus.index.html",
    "https://dioxus.index.html",
];

/// Further origins the user allows, comma separated, such as a dev server.
pub const ALLOWED_ORIGINS_ENV: &str = "INGENIOUS_ALLOWED_ORIGINS";

/// Sandboxed previews reach the user's own app from an opaque origin; the
/// preview proxy guards itself.
const PREVIEW_PREFIX: &str = "/preview/";

pub async fn check(req: Request, next: Next) -> Response {
    match verdict(
        req.method(),
        req.uri().path(),
        req.uri().query(),
        req.headers(),
    ) {
        Ok(()) => next.run(req).await,
        Err(reason) => (StatusCode::FORBIDDEN, reason).into_response(),
    }
}

fn writes(method: &Method, headers: &HeaderMap) -> bool {
    !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
        || headers
            .get(header::UPGRADE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.eq_ignore_ascii_case("websocket"))
}

fn verdict(
    method: &Method,
    path: &str,
    query: Option<&str>,
    headers: &HeaderMap,
) -> Result<(), &'static str> {
    if !writes(method, headers) || path.starts_with(PREVIEW_PREFIX) {
        return Ok(());
    }
    // A claim is only as good as the one-time pairing code in it, which
    // another site cannot know. The browser extension sends it from its
    // own origin, before it has a token (#580).
    if *method == Method::POST && path == crate::pairing::CLAIM_PATH {
        return Ok(());
    }
    // The browser extension cannot set headers on a WebSocket, so it sends
    // its device token in the query; the bridge refuses any connection
    // without a paired device's token that may chat (#583).
    if path == crate::toolsets::BROWSER_BRIDGE_PATH
        && query.is_some_and(|q| q.split('&').any(|pair| pair.starts_with("access_token=")))
    {
        return Ok(());
    }
    // A browser cannot add this header to a cross-site request without a
    // preflight. The host grants one only for the agent event routes,
    // which check the token themselves; elsewhere the guard checks it.
    if headers.contains_key(header::AUTHORIZATION) {
        return Ok(());
    }
    let text = |name| {
        headers
            .get(name)
            .and_then(|v: &header::HeaderValue| v.to_str().ok())
    };
    match text(header::ORIGIN) {
        Some(origin) => {
            if same_origin(origin, text(header::HOST)) || allowed(origin) {
                Ok(())
            } else {
                Err("cross-site request refused")
            }
        }
        // No origin: not a browser, or an old one; fall back on what a
        // browser says of where the request came from.
        None => match text(header::HeaderName::from_static("sec-fetch-site")) {
            Some("cross-site" | "same-site") => Err("cross-site request refused"),
            _ => Ok(()),
        },
    }
}

/// Whether `origin` names the host the request was sent to.
pub(crate) fn same_origin(origin: &str, host: Option<&str>) -> bool {
    let Some(host) = host else {
        return false;
    };
    let Some((scheme, rest)) = origin.split_once("://") else {
        return false;
    };
    if !matches!(scheme, "http" | "https") {
        return false;
    }
    let rest = rest.trim_end_matches('/');
    let default = if scheme == "https" { ":443" } else { ":80" };
    let with_port = |h: &str| {
        if h.rsplit_once(':')
            .is_some_and(|(_, p)| p.chars().all(|c| c.is_ascii_digit()))
            && !h.ends_with(']')
        {
            h.to_ascii_lowercase()
        } else {
            format!("{}{default}", h.to_ascii_lowercase())
        }
    };
    with_port(rest) == with_port(host)
}

pub(crate) fn allowed(origin: &str) -> bool {
    let origin = origin.trim_end_matches('/');
    DESKTOP_ORIGINS.contains(&origin)
        || std::env::var(ALLOWED_ORIGINS_ENV).is_ok_and(|list| {
            list.split(',')
                .map(|o| o.trim().trim_end_matches('/'))
                .any(|o| !o.is_empty() && o.eq_ignore_ascii_case(origin))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{routing::post, Router};

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (k, v) in pairs {
            map.insert(
                header::HeaderName::from_bytes(k.as_bytes()).unwrap(),
                v.parse().unwrap(),
            );
        }
        map
    }

    #[test]
    fn writes_from_other_sites_are_refused() {
        let post = Method::POST;
        let ok = |h: &[(&str, &str)]| verdict(&post, "/api/sessions", None, &headers(h)).is_ok();
        assert!(ok(&[
            ("host", "127.0.0.1:7777"),
            ("origin", "http://127.0.0.1:7777")
        ]));
        assert!(ok(&[
            ("host", "localhost"),
            ("origin", "http://localhost:80")
        ]));
        assert!(!ok(&[
            ("host", "127.0.0.1:7777"),
            ("origin", "https://evil.example")
        ]));
        assert!(!ok(&[
            ("host", "127.0.0.1:7777"),
            ("origin", "http://127.0.0.1:7778")
        ]));
        assert!(!ok(&[("host", "127.0.0.1:7777"), ("origin", "null")]));
        assert!(ok(&[
            ("host", "127.0.0.1:7777"),
            ("origin", "dioxus://index.html")
        ]));
        // A token means the guard decides.
        assert!(ok(&[
            ("host", "127.0.0.1:7777"),
            ("origin", "https://evil.example"),
            ("authorization", "Bearer abc"),
        ]));
        // No origin: a command-line tool, unless the browser says otherwise.
        assert!(ok(&[("host", "127.0.0.1:7777")]));
        assert!(!ok(&[
            ("host", "127.0.0.1:7777"),
            ("sec-fetch-site", "cross-site")
        ]));
        assert!(ok(&[
            ("host", "127.0.0.1:7777"),
            ("sec-fetch-site", "same-origin")
        ]));
        // Reads and previews pass; a WebSocket is checked like a write.
        let evil = [
            ("host", "127.0.0.1:7777"),
            ("origin", "https://evil.example"),
        ];
        assert!(verdict(&Method::GET, "/api/sessions", None, &headers(&evil)).is_ok());
        assert!(verdict(&post, "/preview/s/3000/api", None, &headers(&evil)).is_ok());
        // A pairing claim carries its own one-time code.
        let extension = [
            ("host", "127.0.0.1:7777"),
            (
                "origin",
                "chrome-extension://abcdefghijklmnopabcdefghijklmnop",
            ),
        ];
        assert!(verdict(&post, "/api/pairing/claim", None, &headers(&extension)).is_ok());
        assert!(verdict(&post, "/api/pairing/refresh", None, &headers(&extension)).is_err());
        let mut ws = evil.to_vec();
        ws.push(("upgrade", "websocket"));
        assert!(verdict(&Method::GET, "/api/ws", None, &headers(&ws)).is_err());
        // The browser bridge's WebSocket carries its token in the query,
        // which the bridge checks; without one it is refused here.
        let mut bridge = extension.to_vec();
        bridge.push(("upgrade", "websocket"));
        let path = crate::toolsets::BROWSER_BRIDGE_PATH;
        assert!(verdict(
            &Method::GET,
            path,
            Some("access_token=abc"),
            &headers(&bridge)
        )
        .is_ok());
        assert!(verdict(&Method::GET, path, None, &headers(&bridge)).is_err());
        assert!(verdict(
            &Method::GET,
            "/api/ws",
            Some("access_token=abc"),
            &headers(&bridge)
        )
        .is_err());
    }

    #[tokio::test]
    async fn a_cross_site_post_without_a_token_is_refused() {
        let app = Router::new()
            .route("/api/thing", post(|| async { "done" }))
            .layer(axum::middleware::from_fn(check));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = reqwest::Client::new();
        let url = format!("http://{addr}/api/thing");
        let send = |origin: &'static str| {
            client
                .post(&url)
                .header("origin", origin)
                .header("content-type", "text/plain")
                .body("x")
                .send()
        };
        assert_eq!(send("https://evil.example").await.unwrap().status(), 403);
        let same: &'static str = Box::leak(format!("http://{addr}").into_boxed_str());
        assert_eq!(send(same).await.unwrap().status(), 200);
        let plain = client.post(&url).body("x").send().await.unwrap();
        assert_eq!(plain.status(), 200);
    }
}
