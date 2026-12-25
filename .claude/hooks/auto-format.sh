#!/usr/bin/env bash
# PostToolUse hook: auto-format a file after a Write or Edit call.
# - server/** files: runs cargo fmt --all
# - apps/desktop/** files: runs cargo fmt --all
# Fails open on any error.

trap 'exit 0' ERR

INPUT=$(cat)
FILE=$(printf '%s' "$INPUT" | jq -r '.tool_input.file_path // empty' 2>/dev/null) || exit 0
[ -z "$FILE" ] && exit 0

ROOT=$(git rev-parse --show-toplevel 2>/dev/null) || exit 0

case "$FILE" in
  *apps/desktop/*)
    cd "$ROOT/apps/desktop" 2>/dev/null || exit 0
    command -v cargo >/dev/null 2>&1 || exit 0
    cargo fmt --all >/dev/null 2>&1 || true
    ;;
  *server/*)
    cd "$ROOT/server" 2>/dev/null || exit 0
    command -v cargo >/dev/null 2>&1 || exit 0
    cargo fmt --all >/dev/null 2>&1 || true
    ;;
esac

exit 0
