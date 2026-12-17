#!/bin/sh
# Builds the shared Pure-Rust UI for the browser (PRD 2.0 §2, issue #635)
# and puts the bundle in apps/ui/dist, where ingenious-server serves it
# from by default and paired browsers load it.
#
# Usage: scripts/build-ui-web.sh [OUT_DIR]
#   OUT_DIR  where to put the bundle (default apps/ui/dist)
#
# Set UI_PROFILE=debug for a quick unoptimised bundle. The default release
# build runs wasm-opt, which the Dioxus CLI downloads on first use.

set -e
root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-$root/apps/ui/dist}"
cd "$root/apps/ui/app"
profile="${UI_PROFILE:-release}"
case "$profile" in
release) dx build --platform web --release ;;
debug) dx build --platform web ;;
*)
	echo "build-ui-web: UI_PROFILE must be release or debug, not $profile" >&2
	exit 2
	;;
esac
bundle="$root/apps/ui/target/dx/ingenious-ui/$profile/web/public"
if [ ! -f "$bundle/index.html" ]; then
	echo "build-ui-web: dx wrote no index.html under $bundle" >&2
	exit 1
fi
rm -rf "$out.part"
cp -R "$bundle" "$out.part"
rm -rf "$out"
mv "$out.part" "$out"
echo "build-ui-web: the web bundle is in $out"
