#!/bin/sh
# Fail when apps/web's generated protocol types differ from the host's
# api-types crate (#739). Usage: scripts/check-web-types.sh
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
file="$root/apps/web/src/protocol/generated/api-types.ts"
want=$(mktemp)
trap 'rm -f "$want"' EXIT
(cd "$root/server" && cargo run --quiet -p api-types --example typescript 2>/dev/null) >"$want"
if ! cmp -s "$want" "$file"; then
	echo "web-types: apps/web/src/protocol/generated/api-types.ts is out of date; run scripts/gen-web-types.sh"
	exit 1
fi
echo "web-types: ok"
