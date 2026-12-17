# agent-bridge

`agent-ui` for any web page (issue #658, Epic #418). It compiles the Dioxus
chat components to WebAssembly and offers them three ways:

- **Web component**: `<ingenious-agent>`, for a page in any framework or
  none.
- **Iframe embed**: `embed.html`, which a page drives with `postMessage`.
- **MCP Apps view**: `mcp-app.html`, which shows one tool call and its
  result inside an MCP host.

All three read the host's [agent event protocol](../../docs/protocol/agent-events.md).

## Build

From this folder:

```sh
./build.sh
```

It needs Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli`
at the version in `apps/ui/Cargo.lock`, and Node for Tailwind. It writes
`dist/`:

| File | What it is |
| --- | --- |
| `agent_bridge.js`, `agent_bridge_bg.wasm` | The WASM module and its loader |
| `agent-bridge.js` | The `<ingenious-agent>` element |
| `agent-bridge.css` | The styles, with the Clan tokens in light and dark |
| `embed.html` | The iframe embed |
| `mcp-app.html` | The MCP Apps view |

Serve `dist/` from any static server. Test the Rust side with
`cargo test -p agent-bridge` from `apps/ui`.

## Token

A page that is not the host's own needs a paired device's token with the
Chat capability, even when the host is on the same machine. Pair a device
in Settings, turn on Chat for it, and give the bridge its token. Without
one the host refuses the page, so no site open in the browser can read
sessions or answer approvals. The rules are under "Pages on another
origin" in the protocol.

Keep the token out of the page's markup and out of URLs that get logged.
The examples read it from the URL fragment (`#token=…`), which browsers
don't send to servers.

## Web component

```html
<link rel="stylesheet" href="dist/agent-bridge.css" />
<script type="module">
  import "./dist/agent-bridge.js";
  const agent = document.createElement("ingenious-agent");
  agent.setAttribute("host", "http://127.0.0.1:3001");
  agent.setAttribute("session", "SESSION_ID");
  agent.token = "PAIRED_DEVICE_TOKEN";
  document.body.append(agent);
</script>
```

| Attribute | Meaning |
| --- | --- |
| `host` | The host's address |
| `session` | The session to show |
| `lang` | The UI language as a BCP 47 code; the page's `lang` by default |
| `theme` | `light` or `dark`; the page's own by default |

Set the token as the `token` property before the element joins the page.
Call `load(url)` from `agent-bridge.js` first when the `.wasm` file is not
beside it. `examples/index.html` is a working page.

## In a Dioxus app

A Dioxus app can use the bridge's root component without the WASM bundle.
It sets the language and theme, then shows `agent-ui`'s live chat:

```rust
use agent_bridge::Agent;
use dioxus::prelude::*;

#[component]
fn Embedded() -> Element {
    rsx! {
        Agent {
            host: "http://127.0.0.1:3001",
            session: "SESSION_ID",
            lang: "fr".to_string(),
            theme: "dark".to_string(),
        }
    }
}
```

The `embed` module has the iframe's messages as Rust types, so a Rust page
holding the frame can build and read them:

```rust
use agent_bridge::embed::{FromFrame, ToFrame, read};

let connect = serde_json::to_string(&ToFrame::Connect {
    host: "http://127.0.0.1:3001".into(),
    session: "SESSION_ID".into(),
    token: None,
    lang: None,
    theme: None,
})
.unwrap();
assert_eq!(read(&connect), serde_json::from_str(&connect).ok());
let ready: FromFrame = serde_json::from_str(r#"{"type":"ingenious:ready"}"#).unwrap();
assert_eq!(ready, FromFrame::Ready);
```

## Iframe embed

Load `embed.html?parent=<the holding page's origin>`. The frame answers
only that origin; without `parent` it answers only its own origin.

| Direction | Message | Meaning |
| --- | --- | --- |
| frame → page | `{"type":"ingenious:ready"}` | Loaded; waiting to connect |
| page → frame | `{"type":"ingenious:connect","host":…,"session":…,"token":…,"lang":…,"theme":…}` | Show this session. `token`, `lang` and `theme` are optional. A second connect replaces the first |
| frame → page | `{"type":"ingenious:connection","state":…,"reason":…}` | `connecting`, `open`, `retrying` or `stopped`, with `reason` when stopped |

Messages are JSON strings. `examples/iframe.html` is a working holding page.

## MCP Apps view

Serve `mcp-app.html` as a `ui://` resource with the MIME type
`text/html;profile=mcp-app`, from the tool's `_meta.ui.resourceUri`. The
view sends `ui/initialize`, then shows the tool's input, its result and a
cancel as the host sends `ui/notifications/tool-input`,
`ui/notifications/tool-result` and `ui/notifications/tool-cancelled`. It
follows the host's theme from `ui/notifications/host-context-changed`.

The page loads its script, WASM and styles from its own folder, so a host
that sets a content security policy has to allow `'wasm-unsafe-eval'` for
scripts and the resource's own origin for the rest.
