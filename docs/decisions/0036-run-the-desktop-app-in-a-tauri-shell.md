# 0036. Run the desktop app in a Tauri shell

- **Status:** Proposed
- **Date:** 2026-12-25
- **PRD:** §2 Product surfaces, §5.1 Shared UI, §14
- **Related:** 0025, 0035

## Context

ADR 0035 builds the desktop and web app from one React UI in
`apps/web/` and leaves the desktop shell to its own decision. The shell
has to start or find the Rust host on the user's machine, open the React
UI, and answer the platform layer (`apps/web/src/platform`): the folder
picker, notifications, the clipboard, outside links, `ingenious://`
links, start at login, the tray gauge and the window's remembered size
and place. Installers must build for macOS, Windows and Linux from the
desktop workflow. The maintainer chose Tauri on 2026-12-25.

## Decision

- **Tauri 2** in `apps/desktop/`, a Rust crate with its own workspace and
  lockfile. It uses the system webview, so the installers carry no
  browser of their own.
- **The host serves the UI.** The installer ships `ingenious-server` as a
  sidecar beside the app and the built React app as a resource. On start
  the shell uses a host already answering on its address
  (`INGENIOUS_HOST`, default `http://127.0.0.1:3000`), or starts the
  sidecar with `--static-dir` pointing at the bundled UI, then opens the
  window on the host. The window and the host share one origin, so the
  web app's requests, the event socket and the cross-site guard behave
  exactly as in a browser.
- **Platform answers** come from official Tauri plugins (dialog,
  notification, clipboard manager, opener, deep link, single instance,
  autostart, window state) and one command of the app's own,
  `set_tray_gauge`, which draws the usage ring on the tray icon. The web
  app picks them in `src/platform/tauri.ts` when it runs inside the shell.
- **Least access.** The capability that lets a page call the shell names
  only the main window and only pages from the host on this machine.
  Artifact and preview pages are sandboxed frames with an opaque origin,
  so they never reach it.

## Alternatives considered

- **Electron.** Mature and familiar, but each installer carries its own
  Chromium and Node, making them far larger, and the Rust host would run
  beside a Node process with no shared code.
- **Keep the Dioxus desktop shell around the React UI.** Dioxus desktop
  can load a URL, but its platform crates were written for Dioxus views,
  and keeping it would keep the Rust frontend that ADR 0035 removes.
- **Load the bundled UI from the app and call the host across origins.**
  The host would need CORS for the webview's origin and every host
  already running would have to allow it; serving the UI from the host
  avoids both.

## Consequences

- `scripts/bundle-desktop.sh` builds the React app and the host, then
  `cargo tauri build`; the desktop workflow runs it on all three systems.
- Notifications in the shell cannot report a click, so clicking one does
  not open the item it names, as it did in the Dioxus app.
- The installers are still unsigned, as before.
