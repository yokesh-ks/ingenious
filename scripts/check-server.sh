#!/bin/sh
# Format-check, lint and test the Rust server workspace. CI job: server.
#
# Usage: scripts/check-server.sh

set -e
cd "$(dirname "$0")/../server"
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
# Tests run under cargo nextest where it is installed (CI installs it);
# nextest skips doc tests, so those run on their own.
if command -v cargo-nextest > /dev/null 2>&1; then
	cargo nextest run --workspace --no-tests=pass
	cargo test --workspace --doc
else
	cargo test --workspace
fi
echo "server: ok"
