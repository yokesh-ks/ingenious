#!/bin/sh
# Builds the React UI (apps/web, ADR 0035) and leaves the bundle in
# apps/web/dist, where ingenious-server serves it from by default and
# paired browsers load it.
#
# Usage: scripts/build-ui-web.sh [OUT_DIR]
#   OUT_DIR  also copy the bundle there (default: leave it in apps/web/dist)

set -e
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/apps/web"
if [ ! -d node_modules ]; then
	npm ci
fi
npm run build
if [ ! -f dist/index.html ]; then
	echo "build-ui-web: the build wrote no apps/web/dist/index.html" >&2
	exit 1
fi
if [ -n "${1:-}" ]; then
	out="$1"
	rm -rf "$out.part"
	cp -R dist "$out.part"
	rm -rf "$out"
	mv "$out.part" "$out"
	echo "build-ui-web: the web bundle is in $out"
else
	echo "build-ui-web: the web bundle is in $root/apps/web/dist"
fi
