#!/bin/sh
# Format, lint and test the Tauri desktop shell in apps/desktop (ADR 0036,
# #770). Tauri checks at build time that the bundled UI and the host
# sidecar exist, so this stages both first. CI job: desktop.
#
# Usage: scripts/check-desktop.sh

set -e
root=$(cd "$(dirname "$0")/.." && pwd)
"$root/scripts/stage-desktop.sh" debug
cd "$root/apps/desktop"
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
echo "desktop: ok"
