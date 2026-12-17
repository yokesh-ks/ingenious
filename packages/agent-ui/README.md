# agent-ui

Dioxus 0.7 components for an agent chat: the message list, streaming text,
the user's bubble, approval and tool cards, and the prompt input (PRD 2.0
§20, Epic #418). The Ingenious app draws its chat with them, and so can
apps outside Ingenious. They render what
[`agent-client`](../agent-client/README.md) reads from the host.

For a web page that isn't a Dioxus app, use the bridges in
[`packages/agent-bridge`](../agent-bridge/README.md) instead.

## Add it

It is a member of the `apps/ui` Cargo workspace and isn't on crates.io.
From a crate in this repository:

```toml
[dependencies]
agent-ui = { path = "../../packages/agent-ui" }
```

Test it from `apps/ui`:

```sh
cargo test -p agent-ui
```

## Styles

The components use Tailwind classes on the Ingenious design tokens. Your
stylesheet has to scan this crate's source and define the tokens:

```css
@import "tailwindcss";
@source "../../packages/agent-ui/src/**/*.rs";
```

`agent_ui::tokens::css()` writes the tokens for both themes as CSS custom
properties, and `agent_ui::tokens::token(name)` gives one token's values.
Put `data-theme="dark"` on an ancestor for the dark theme.

## A live chat

`AgentChat` connects to a session, shows its runs as they stream and
answers approvals on the host.

```rust
use agent_ui::{AgentChat, Connection};
use dioxus::prelude::*;

#[component]
fn Session(id: String) -> Element {
    let mut status = use_signal(|| Connection::Connecting);
    rsx! {
        AgentChat {
            base_url: "http://127.0.0.1:3001",
            session_id: id,
            // A paired device's token, for a host on another device.
            token: None,
            on_connection: move |connection| status.set(connection),
        }
    }
}
```

Pass `on_approval` to answer approvals yourself, and `render_text` to draw
the assistant's text your own way, for instance as Markdown.

## From a store you fill

`MessageList` draws an `agent_client::AgentStore`, so you can feed it from
your own connection, a recording or a test. `agent_ui::sample::store()` is
a small finished session to try it with.

```rust
use agent_ui::MessageList;
use dioxus::prelude::*;

#[component]
fn Recording() -> Element {
    let store = agent_ui::sample::store();
    rsx! {
        MessageList {
            store,
            on_approval: move |(call_id, decision)| {
                println!("{call_id}: {decision:?}");
            },
        }
    }
}

// The list renders without a browser, which is how this crate's tests
// check it.
let html = dioxus_ssr::render_element(rsx! { Recording {} });
assert!(html.contains("message-list"));
```

## Other components

| Component | What it draws |
| --- | --- |
| `UserBubble` | The user's message, with images and a footer |
| `StreamingText` | The assistant's text, with a caret while it streams |
| `ToolCard`, `ToolOutput` | A tool call, its arguments and output |
| `ApprovalCard`, `Confirmation` | An approval the agent waits on, with its answers |
| `PromptInput` | The box a message is typed in, with a send button |
| `ConnectionNote` | A line for a dropped or refused connection |

## Language

Strings come from the Ingenious catalogues in `locales/`. Provide the
language as a `Signal<&'static str>` context; without one the components
use English. `agent_ui::i18n::language_for("fr-CA")` picks the catalogue
for a BCP 47 code.

```rust
use dioxus::prelude::*;

#[component]
fn InFrench(children: Element) -> Element {
    use_context_provider(|| Signal::new(agent_ui::i18n::language_for("fr")));
    rsx! { {children} }
}
```

The Ingenious app's gallery shows each component under `message_list`,
`streaming_text` and `user_bubble`.
