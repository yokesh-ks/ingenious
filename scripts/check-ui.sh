#!/bin/sh
# Format-check, lint and test the shared Pure-Rust UI in apps/ui (PRD §5.1,
# ADR 0025), for both the desktop and the web build. `dx` writes the real
# stylesheet; an empty one is enough for cargo, which only checks that the
# asset exists. CI job: ui.
#
# Usage: scripts/check-ui.sh [--build]   (--build also runs `dx build` for
# web and desktop; needs the Dioxus CLI at the version pinned in
# apps/ui/Cargo.toml)

set -e
cd "$(dirname "$0")/../apps/ui"
[ -f app/assets/tailwind.css ] || : > app/assets/tailwind.css
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --features ingenious-ui/desktop -- -D warnings
cargo clippy --workspace --target wasm32-unknown-unknown --features ingenious-ui/web -- -D warnings
cargo test --workspace --features ingenious-ui/desktop
if [ "$1" = "--build" ]; then
	(cd app && dx build --platform web && dx build --platform desktop)
fi
echo "ui: ok"
