# apps/desktop — moved into apps/ui

The desktop app is no longer a separate shell around the web UI. Ingenious
2.0 builds the desktop and the web app from one Dioxus crate in `apps/ui`
(PRD 2.0 §2, ADR 0025), and #634 replaced the shell this folder was kept
for (#575).

- Build it with `scripts/build-ui-desktop.sh`, which puts the host binary
  next to the app, or make an installer with
  `scripts/bundle-ui-desktop.sh` (see "Installers and updates" in
  `apps/ui/README.md`).
- Run it with hot reload beside a development host with
  `./dev-start.sh --desktop`.
- On start the app looks for a host on its address (`INGENIOUS_HOST`, or
  `http://127.0.0.1:3000`). When none answers it starts
  `ingenious-server --no-ui` from `INGENIOUS_SERVER_BIN`, the app's own
  folder or `PATH`, with its database in Ingenious's data folder.
- Window controls, notifications, the tray and the folder picker are the
  desktop answers in `apps/ui/crates/platform/src/desktop.rs`.

The background host daemon is #573.
