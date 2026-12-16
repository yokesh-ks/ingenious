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

## Check

`scripts/check-ui.sh` formats, lints (desktop and WebAssembly) and tests
the workspace; add `--build` to run both `dx` builds too.
