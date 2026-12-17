# Running the host in the background

The background host daemon keeps scheduled tasks and other work running
when no window or terminal is open (PRD 2.0 §5, §22).

## `ingenious daemon`

| Command | What it does |
| --- | --- |
| `ingenious daemon start` (or `ingenious daemon`) | Starts the host in the background and returns once it listens |
| `ingenious daemon status` | Says whether it is running, with its pid and address |
| `ingenious daemon stop` | Asks it to stop and waits until it has |
| `ingenious daemon run` | Runs the host in this process with a pid file; this is what a service manager starts |

- The host's options go after the command, for example
  `ingenious daemon start --port 4000 --no-ui`.
- The pid file is `host.pid` in Ingenious's data folder
  (`$INGENIOUS_DATA_DIR`, or the operating system's app-data folder). It
  holds the pid and the port, is written once the host listens and is
  removed when the host stops. A second host started with the same data
  folder refuses to run while the first is alive; a pid file left by a
  host that no longer runs is replaced.
- A relative `--db-path`, including the default `ingenious.db`, is taken
  inside the data folder, as the desktop app does, so every way of starting
  the host uses the same database.
- The background host's output goes to `host.out` in the data folder.
- `stop` sends the host SIGTERM (Windows: `taskkill`); the host finishes
  open requests, closes SSH tunnels and exits.

## `ingenious service`

`ingenious service install` registers `ingenious daemon run` with the
operating system, so the host starts when you sign in and restarts if it
fails. `ingenious service uninstall` stops it and removes the registration,
and `ingenious service status` says `installed, running`,
`installed, stopped` or `not installed`.

| System | Registration | After logout |
| --- | --- | --- |
| Linux | systemd user unit `~/.config/systemd/user/ingenious.service` | Keeps running: install turns on lingering with `loginctl enable-linger` and says so if it cannot |
| macOS | launchd agent `~/Library/LaunchAgents/dev.ingenious.host.plist` | Stops at logout and starts again at sign-in |
| Windows | Task Scheduler task `Ingenious host`, run at sign-in | Stops at logout and starts again at sign-in |

- The registration runs the binary that ran `install`, so install a lasting
  copy first (for example `npm install -g ingenious`) rather than one from
  a temporary `npx` folder.
- The options given to `install` are kept, for example
  `ingenious service install --port 4000`. Run `install` again to change
  them.
- The registration keeps only the path variables the host reads
  (`INGENIOUS_DATA_DIR`, `INGENIOUS_OFFICE_HELPER`, `INGENIOUS_NODE`).
  Provider keys are never written to it; save them in Settings.
- A host already started by hand is stopped first, since the service needs
  its port.

## Logs

The host writes JSON lines to `<data folder>/logs/host.log` (issue #574).
Before the file passes 10 MB it moves aside to `host.log.1`, and the five
newest old files are kept. Keys with a well-known shape and the values in
the secret store are written as `[redacted]`, on standard error too.

- `INGENIOUS_LOG` sets what the file keeps, in `RUST_LOG` syntax; the
  default is `info`. `RUST_LOG` still sets what standard error shows.
- Settings → Diagnostics shows the newest lines, filtered by level,
  module and text. It reads `GET /api/logs?level=&module=&q=&limit=`,
  which only this machine may call, not a paired device.
