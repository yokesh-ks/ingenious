#!/usr/bin/env bash
# Starts the Ingenious host (Rust) and the Dioxus web dev server with hot
# reload, waits for both to come up, then opens the UI in the default
# browser. The dev server hands /api, /ws and /a to the host (Dioxus.toml).
#
#   ./dev-start.sh            the host and the web UI in the browser
#   ./dev-start.sh --desktop  the host and the desktop app, with hot reload
set -uo pipefail

PLATFORM=web
case "${1:-}" in
  --desktop) PLATFORM=desktop ;;
  "") ;;
  *) printf 'usage: %s [--desktop]\n' "$0" >&2; exit 2 ;;
esac

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
LOG_DIR="$ROOT_DIR/.dev-logs"
mkdir -p "$LOG_DIR"

BACKEND_PORT=3000
FRONTEND_PORT=5173
BACKEND_URL="http://127.0.0.1:${BACKEND_PORT}"
FRONTEND_URL="http://127.0.0.1:${FRONTEND_PORT}"
BACKEND_LOG="$LOG_DIR/backend.log"
FRONTEND_LOG="$LOG_DIR/frontend.log"
BACKEND_PID=""
FRONTEND_PID=""

info()  { printf '\033[1;34m[dev-start]\033[0m %s\n' "$1"; }
ok()    { printf '\033[1;32m[dev-start]\033[0m %s\n' "$1"; }
fail()  { printf '\033[1;31m[dev-start]\033[0m %s\n' "$1" >&2; }

cleanup() {
  info "Shutting down..."
  [[ -n "$BACKEND_PID" ]] && kill "$BACKEND_PID" 2>/dev/null
  [[ -n "$FRONTEND_PID" ]] && kill "$FRONTEND_PID" 2>/dev/null
}
trap cleanup EXIT INT TERM

wait_for_url() {
  local url="$1" pid="$2" label="$3" tries="${4:-60}"
  while (( tries > 0 )); do
    if ! kill -0 "$pid" 2>/dev/null; then
      return 1
    fi
    if curl -fsS -o /dev/null "$url" 2>/dev/null; then
      return 0
    fi
    sleep 1
    (( tries-- ))
  done
  return 1
}

# --- Backend -----------------------------------------------------------
# The host serves the built bundle from apps/ui/dist when there is one
# (scripts/build-ui-web.sh); while developing, the dev server below serves
# the UI, so a page that points there is enough.
STATIC_DIR="$ROOT_DIR/apps/ui/dist"
if [[ ! -f "$STATIC_DIR/index.html" ]]; then
  STATIC_DIR="$LOG_DIR/ui-placeholder"
  mkdir -p "$STATIC_DIR"
  printf '<!doctype html><meta charset="utf-8"><title>Ingenious</title><p>The UI runs on the dev server: <a href="%s">%s</a>. Run scripts/build-ui-web.sh to serve it from here.</p>\n' \
    "$FRONTEND_URL" "$FRONTEND_URL" >"$STATIC_DIR/index.html"
fi

info "Starting backend server (cargo run)..."
# The dx proxy below forwards /api writes with the dev server's Origin but
# a rewritten Host, which the CSRF guard would otherwise refuse (csrf.rs).
(cd "$ROOT_DIR/server" && INGENIOUS_ALLOWED_ORIGINS="$FRONTEND_URL" cargo run -- --static-dir "$STATIC_DIR" --builtin-skills-dir "$ROOT_DIR/packages/launcher/skills/builtin") >"$BACKEND_LOG" 2>&1 &
BACKEND_PID=$!

if wait_for_url "$BACKEND_URL" "$BACKEND_PID" "backend"; then
  ok "Backend is running at $BACKEND_URL (pid $BACKEND_PID)"
else
  fail "Backend failed to start. See $BACKEND_LOG for details:"
  tail -n 20 "$BACKEND_LOG" >&2 || true
  exit 1
fi

# --- Frontend ------------------------------------------------------------
if ! command -v dx >/dev/null 2>&1; then
  fail "The Dioxus CLI (dx) is not installed. Install the version apps/ui/Cargo.toml pins: cargo install dioxus-cli --version 0.7.9 --locked"
  exit 1
fi
if [[ "$PLATFORM" == desktop ]]; then
  # The desktop app finds the host above on its default address, so it
  # starts none of its own.
  info "Starting the desktop app (dx serve --platform desktop)..."
  (cd "$ROOT_DIR/apps/ui/app" && INGENIOUS_HOST="$BACKEND_URL" dx serve --platform desktop) >"$FRONTEND_LOG" 2>&1 &
  FRONTEND_PID=$!
  ok "The desktop app opens once it is built. Logs: $BACKEND_LOG, $FRONTEND_LOG"
  info "Press Ctrl+C to stop both."
  trap - EXIT
  wait "$BACKEND_PID" "$FRONTEND_PID"
  exit $?
fi

info "Starting the Dioxus dev server (dx serve)..."
(cd "$ROOT_DIR/apps/ui/app" && dx serve --platform web --addr 127.0.0.1 --port "$FRONTEND_PORT" --open false) >"$FRONTEND_LOG" 2>&1 &
FRONTEND_PID=$!

# The first build compiles the whole UI to WebAssembly, which takes a while.
if wait_for_url "$FRONTEND_URL" "$FRONTEND_PID" "frontend" 600; then
  ok "Frontend is running at $FRONTEND_URL (pid $FRONTEND_PID)"
else
  fail "Frontend failed to start. See $FRONTEND_LOG for details:"
  tail -n 20 "$FRONTEND_LOG" >&2 || true
  exit 1
fi

# --- Open browser --------------------------------------------------------
info "Opening $FRONTEND_URL in the default browser..."
if command -v open >/dev/null 2>&1; then
  open "$FRONTEND_URL"
elif command -v xdg-open >/dev/null 2>&1; then
  xdg-open "$FRONTEND_URL"
else
  fail "Could not detect a command to open the browser. Open $FRONTEND_URL manually."
fi

ok "Both servers are running. Logs: $BACKEND_LOG, $FRONTEND_LOG"
info "Press Ctrl+C to stop both servers."

trap - EXIT
wait "$BACKEND_PID" "$FRONTEND_PID"
