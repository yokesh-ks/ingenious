#!/bin/sh
# Builds the desktop app (PRD 2.0 §2, issue #634): the shared Dioxus UI as a
# native webview, with the host binary next to it. The app starts that host
# with --no-ui when none answers on this machine, and uses a running one
# otherwise.
#
# Usage: scripts/build-ui-desktop.sh
#
# Set UI_PROFILE=debug for a quicker unoptimised build.

set -e
root="$(cd "$(dirname "$0")/.." && pwd)"
profile="${UI_PROFILE:-release}"
case "$profile" in
release) flag=--release ;;
debug) flag= ;;
*)
	echo "build-ui-desktop: UI_PROFILE must be release or debug, not $profile" >&2
	exit 2
	;;
esac

(cd "$root/server" && cargo build $flag -p ingenious-server)
(cd "$root/apps/ui/app" && dx build --platform desktop $flag)

case "$(uname -s)" in
MINGW* | MSYS* | CYGWIN*) exe=.exe ;;
*) exe= ;;
esac
server="$root/server/target/$profile/ingenious-server$exe"
app=$(find "$root/apps/ui/target/dx/ingenious-ui/$profile" -type f -name "ingenious-ui$exe" -not -path "*/web/*" | head -n 1)
if [ -z "$app" ]; then
	echo "build-ui-desktop: dx wrote no desktop app under apps/ui/target/dx/ingenious-ui/$profile" >&2
	exit 1
fi
cp "$server" "$(dirname "$app")/"
echo "build-ui-desktop: the desktop app is $app, with the host beside it"
