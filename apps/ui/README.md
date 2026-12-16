# apps/ui — the Ingenious desktop and web app

One Pure-Rust UI that builds as both the desktop app and the web app
(PRD §5.1, ADR 0025): Dioxus 0.7 fullstack, Tailwind CSS v4 with
`tw_merge`, and Lucide icons.

## Build

Install the Dioxus CLI at the version pinned in `Cargo.toml`, and the
WebAssembly target:

```sh
cargo install dioxus-cli --version 0.7.9 --locked
rustup target add wasm32-unknown-unknown
```

Then, from `apps/ui/app`:

```sh
dx serve --platform web --fullstack   # the web app in the browser
dx serve --platform desktop           # the desktop app in a native webview
dx build --platform web
dx build --platform desktop
```

`dx` runs the Tailwind CSS build from `tailwind.css` into
`assets/tailwind.css`; no Node.js is needed. On Linux the desktop build
needs the WebKitGTK and GTK development libraries
(`libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev`).

## Layout

- `app/`: the Dioxus app. `app/src/host.rs` is the only file that picks
  how to reach the host; views read the `Host` from context.
- `crates/protocol/`: the versioned host protocol, shared with the server
  (`GET /api/protocol`). The UI and host agree on a version and on
  capabilities before anything else.
- `crates/transport/`: one reconnecting connection that re-sends
  subscriptions after a reconnect, with a socket for the desktop (Tokio)
  and one for the browser. The same contract tests run against both and
  against an in-memory host.

## Check

`scripts/check-ui.sh` formats, lints (desktop and WebAssembly) and tests
the workspace and fails if any view names a transport. Add `--build` to
run both `dx` builds, and `--wasm` to run the transport contract against
the browser socket (needs `wasm-bindgen-cli` 0.2.130 and Node 22).
