//! The browser side: what `agent_bridge.js` exports to mount each bridge.

use dioxus::prelude::*;
use futures::{StreamExt, channel::mpsc};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Element as DomElement, MessageEvent};

use crate::{
    Agent, AgentProps,
    embed::{self, FromFrame, ToFrame},
    mcp_app::{McpApp, McpAppView},
};

fn launch(root: DomElement, dom: VirtualDom) {
    dioxus::web::launch::launch_virtual_dom(dom, dioxus::web::Config::new().rootelement(root));
}

/// Shows a live chat in `root`: the WebComponent's mount.
#[wasm_bindgen(js_name = mountAgent)]
pub fn mount_agent(
    root: DomElement,
    host: String,
    session: String,
    token: Option<String>,
    lang: Option<String>,
    theme: Option<String>,
) {
    let props = AgentProps {
        host,
        session,
        token,
        lang,
        theme,
        on_connection: None,
    };
    launch(root, VirtualDom::new_with_props(Agent, props));
}

/// Waits in `root` for the holding page's `ingenious:connect`, then shows
/// the chat and reports to that page: the iframe embed's mount.
#[wasm_bindgen(js_name = mountEmbed)]
pub fn mount_embed(root: DomElement) {
    launch(root, VirtualDom::new(EmbedRoot));
}

/// Shows a tool call from an MCP host in `root`: the MCP Apps view's mount.
#[wasm_bindgen(js_name = mountMcpApp)]
pub fn mount_mcp_app(root: DomElement) {
    launch(root, VirtualDom::new(McpAppRoot));
}

/// The window's messages as a stream of (origin, data). The listener lives
/// as long as the page.
fn messages() -> mpsc::UnboundedReceiver<(String, JsValue)> {
    let (tx, rx) = mpsc::unbounded();
    let listener = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let _ = tx.unbounded_send((event.origin(), event.data()));
    });
    if let Some(window) = web_sys::window() {
        let _ =
            window.add_event_listener_with_callback("message", listener.as_ref().unchecked_ref());
    }
    listener.forget();
    rx
}

/// Posts `message` to the page holding this one.
fn post_parent(message: &serde_json::Value, origin: &str) {
    let Some(parent) = web_sys::window().and_then(|w| w.parent().ok().flatten()) else {
        return;
    };
    if let Ok(value) = js_sys::JSON::parse(&message.to_string()) {
        let _ = parent.post_message(&value, origin);
    }
}

/// A message's data as JSON text, whether it came as a string or an object.
fn json_text(data: &JsValue) -> Option<String> {
    data.as_string().or_else(|| {
        js_sys::JSON::stringify(data)
            .ok()
            .and_then(|s| s.as_string())
    })
}

#[component]
fn EmbedRoot() -> Element {
    let mut connect = use_signal(|| None::<(ToFrame, String)>);
    use_future(move || async move {
        let location = web_sys::window().map(|w| w.location());
        let own = location
            .as_ref()
            .and_then(|l| l.origin().ok())
            .unwrap_or_default();
        let parent = location
            .and_then(|l| l.search().ok())
            .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
            .and_then(|params| params.get("parent"));
        let mut inbox = messages();
        // The page may not listen yet; it can also wait for the frame's
        // load event. Only the trusted parent hears anything.
        let ready_to = parent.clone().unwrap_or_else(|| own.clone());
        post_parent(
            &serde_json::to_value(FromFrame::Ready).unwrap_or_default(),
            &ready_to,
        );
        while let Some((origin, data)) = inbox.next().await {
            if !embed::trusted(&origin, parent.as_deref(), &own) {
                continue;
            }
            if let Some(message) = json_text(&data).and_then(|text| embed::read(&text)) {
                connect.set(Some((message, origin)));
            }
        }
    });
    let Some((
        ToFrame::Connect {
            host,
            session,
            token,
            lang,
            theme,
        },
        origin,
    )) = connect()
    else {
        return rsx! {};
    };
    let report = origin.clone();
    rsx! {
        Agent {
            host,
            session,
            token,
            lang,
            theme,
            on_connection: move |connection| {
                let message = serde_json::to_value(FromFrame::from(&connection)).unwrap_or_default();
                post_parent(&message, &report);
            },
        }
    }
}

#[component]
fn McpAppRoot() -> Element {
    let mut app = use_signal(McpApp::default);
    use_context_provider(|| Signal::new(crate::language()));
    use_future(move || async move {
        let mut inbox = messages();
        post_parent(&McpApp::initialize(), "*");
        while let Some((_, data)) = inbox.next().await {
            let Some(message) = json_text(&data).and_then(|t| serde_json::from_str(&t).ok()) else {
                continue;
            };
            let reply = app.write().handle(&message);
            if let Some(reply) = reply {
                post_parent(&reply, "*");
            }
        }
    });
    rsx! { McpAppView { app: app() } }
}
