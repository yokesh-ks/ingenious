#!/bin/sh
# Builds the bridges into packages/agent-bridge/dist (#658): the WASM and
# its JS glue, the WebComponent, the iframe and MCP Apps pages and the
# stylesheet. Needs the wasm32-unknown-unknown target, wasm-bindgen-cli at
# the wasm-bindgen version in apps/ui/Cargo.lock, and Node 22 for
# Tailwind (pinned in package.json).
set -e
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../../apps/ui"
cargo build -p agent-bridge --target wasm32-unknown-unknown --release
rm -rf "$here/dist"
wasm-bindgen --target web --no-typescript --out-dir "$here/dist" \
	target/wasm32-unknown-unknown/release/agent_bridge.wasm
cp "$here"/js/* "$here/dist/"
# Tailwind resolves `@import "tailwindcss"` from apps/ui's stylesheet, so
# point Node at this package's own install.
(cd "$here" && npm ci --no-audit --no-fund --silent)
NODE_PATH="$here/node_modules" "$here/node_modules/.bin/tailwindcss" \
	-i "$here/style.css" -o "$here/dist/agent-bridge.css" --minify
echo "agent-bridge: built $here/dist"
