#!/bin/sh
# Write the TypeScript types the React app reads from the host's api-types
# crate (#739). Usage: scripts/gen-web-types.sh
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/apps/web/src/protocol/generated/api-types.ts"
mkdir -p "$(dirname "$out")"
tmp=$(mktemp)
(cd "$root/server" && cargo run --quiet -p api-types --example typescript 2>/dev/null) >"$tmp"
mv "$tmp" "$out"
echo "wrote ${out#"$root"/}"
