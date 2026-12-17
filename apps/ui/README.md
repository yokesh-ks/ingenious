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

- `app/`: the Dioxus app, a library with a thin binary. `app/src/host.rs`
  is the only file that picks how to reach the host, and
  `app/src/capabilities.rs` the only one that picks the machine's
  answers; views read the `Host` and the `Platform` from context.
  Shared components live in `app/src/views/`.
- `crates/protocol/`: the versioned host protocol, shared with the server
  (`GET /api/protocol`). The UI and host agree on a version and on
  capabilities before anything else.
- `crates/transport/`: one reconnecting connection that re-sends
  subscriptions after a reconnect, with a socket for the desktop (Tokio)
  and one for the browser. The same contract tests run against both and
  against an in-memory host.
- `crates/platform/`: one trait per machine capability (folder picker,
  notifications, tray, window controls, deep links, clipboard, terminal,
  start at login), each with a desktop answer, a web answer or a stated
  reason it is unavailable, and a fake that tests use.
- `crates/components/`: Rust/UI components copied in and owned here, with
  their upstream demos. `UPSTREAM.md` records the commit and every local
  change. Open `/gallery` in the running app to see each component in
  light and dark.

## Check

`scripts/check-ui.sh` formats, lints (desktop and WebAssembly) and tests
the workspace and fails if any view names a transport or a target's
capabilities. Add `--build` to
run both `dx` builds, and `--wasm` to run the transport contract against
the browser socket (needs `wasm-bindgen-cli` 0.2.130 and Node 22).

## Performance

Views never wait while they draw (PRD addendum §3). `app/tests/render.rs`
fails when view code calls a blocking file, network, process or sleep
API; host reads run in `use_resource` or `spawn`, and anything that needs
the machine is a platform answer run off the view's thread. Long lists
(the transcript, trajectory, file tree, search results and file preview)
go through `VirtualList`, which renders only the rows in view; terminal
output is parsed in batches of `terminal::BATCH` frames and live session
events are applied a batch at a time.

`cargo bench -p ingenious-ui --bench render` times the work behind the
heaviest views: a 10,000-item transcript, a 20,000-row file tree and a
10,000-line terminal flood.
