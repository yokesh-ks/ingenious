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

## Installers and updates

`scripts/bundle-ui-desktop.sh LABEL` bundles the desktop app for the
machine it runs on with `dx bundle`: a `.dmg` and a zipped `.app` on
macOS, an NSIS installer on Windows and an AppImage on Linux, each with
the host binary inside so the app can start its own host. The files go to
`dist/desktop/` as `ingenious-desktop-LABEL-unsigned.*`.

The `desktop` workflow (`.github/workflows/desktop.yml`) runs that script
on macOS, Windows and Linux when started from the Actions tab, and keeps
the installers as workflow artefacts. A version tag such as `v2.0.0`,
which must match the version in `server/Cargo.toml`, also makes a draft
GitHub Release with them; a person reviews and publishes it.

The builds are not code-signed yet, so their names say "unsigned" and
Settings → Server shows "Unsigned build". macOS asks you to allow the app
in System Settings → Privacy & Security, and Windows SmartScreen asks you
to choose Run anyway. A signed build is compiled with `INGENIOUS_SIGNED`
set.

The host reads the latest published release from GitHub Releases
(`GET /api/updates`, kept for six hours). Settings → Server says whether
this build is current and links to a newer release's page. The desktop
app also raises one notification for each newer version, unless
Notifications is off, and clicking it opens that page in Settings. Set `INGENIOUS_UPDATE_CHECK=off` on the host to stop it
asking GitHub, or `INGENIOUS_UPDATE_REPO=owner/repo` to read another
repository's releases.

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

## The desktop window

The desktop app keeps its window's size, place and maximized state in
the preferences file and opens there next time; a place that no screen
shows any more moves onto the main screen. Links to web pages and mail
addresses open in the default browser, not inside the
app. While the window is in the background, an approval or a question
waiting on you, or a usage alert, raises a system notification (unless
Notifications is off in Settings); clicking it brings the window
forward, marks the item read and opens it. The tray or menu bar icon
shows the highest usage meter across your accounts, and its menu lists
each account; the app reads the meters again every five minutes.

Manual test, after `dx serve --platform desktop`:

1. Resize and move the window, quit, and start again: it opens at the
   same size and place. Maximize, quit and start: it opens maximized.
2. Move the window to a second screen, quit, unplug the screen and
   start: the window opens on the main screen.
3. Click a link to a web page in a message: it opens in the browser.
4. Put the window behind another app and start a session that asks for
   an approval: a notification shows. Click it: the window comes
   forward on the session and the inbox item is read. With the window in
   front, no notification shows.
5. Turn Notifications off in Settings and repeat step 4: none shows.
6. With a usage provider set up on the Usage page, wait for the tray or
   menu bar icon: it becomes a ring filled to the highest meter, green
   below 70 percent, amber below 90 and red above. Its tooltip names
   that meter, and its menu lists each account's highest meter and when
   it resets. Choosing an account or Open Usage brings the window
   forward on the Usage page.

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
