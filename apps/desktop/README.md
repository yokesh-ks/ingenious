# apps/desktop: the Ingenious desktop app

A Tauri 2 shell around the React UI in `apps/web` (#770, ADR 0036). It
uses the system webview, so the installers carry no browser of their own.

## How it starts

1. The window opens on a short start page (`splash/`).
2. The shell looks for a host on its address, `INGENIOUS_HOST`, or
   `http://127.0.0.1:3000`. When one answers, it uses it.
3. Otherwise it starts `ingenious-server` from `INGENIOUS_SERVER_BIN`, the
   app's own folder (the installer puts it there) or `PATH`, with its
   database in Ingenious's data folder and `--static-dir` on the React UI
   bundled with the app.
4. Once the host answers, the window opens it. If the host cannot start,
   the start page says why.

The window and the host share one origin, so the UI works exactly as it
does in a browser. Inside the shell, `apps/web/src/platform/tauri.ts`
answers the platform layer through Tauri plugins: the folder picker,
notifications, the clipboard, outside links, `ingenious://` links, start at
login and the tray gauge. The shell remembers the window's size and place.

## Building it

- `scripts/check-desktop.sh` stages the UI and a debug host, then runs
  `cargo fmt`, Clippy and the tests.
- `scripts/bundle-desktop.sh LABEL` makes the installers in
  `dist/desktop/`. It needs the Tauri CLI:
  `cargo install tauri-cli --version "^2" --locked`.
- On Linux, building needs the webview libraries: `libwebkit2gtk-4.1-dev`,
  `libgtk-3-dev`, `libsoup-3.0-dev`, `libayatana-appindicator3-dev`,
  `librsvg2-dev` and `libxdo-dev`.

To run it against a development build, stage once with
`scripts/stage-desktop.sh debug`, then `cd apps/desktop && cargo run`.
