#!/bin/sh
# Puts what the desktop shell bundles where Tauri looks for it (ADR 0036,
# #770): the built React app in apps/web/dist and the host binary in
# apps/desktop/binaries/, named with this machine's target triple.
#
# Usage: scripts/stage-desktop.sh [release|debug]   (default release)

set -e
profile="${1:-release}"
root="$(cd "$(dirname "$0")/.." && pwd)"

case "$(uname -s)" in
MINGW* | MSYS* | CYGWIN*) exe=.exe ;;
*) exe= ;;
esac

"$root/scripts/build-ui-web.sh"
if [ "$profile" = release ]; then
	(cd "$root/server" && cargo build --release -p ingenious-server)
else
	(cd "$root/server" && cargo build -p ingenious-server)
fi

triple=$(rustc -vV | sed -n 's/^host: //p')
mkdir -p "$root/apps/desktop/binaries"
cp "$root/server/target/$profile/ingenious-server$exe" \
	"$root/apps/desktop/binaries/ingenious-server-$triple$exe"
echo "stage-desktop: the UI and the host are staged for $triple"
