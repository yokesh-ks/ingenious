#!/bin/sh
# Runs build-deck.mjs with Node.js: build-deck.sh <outline.json> <deck.pptx>
# Uses the Node.js Ingenious was started with (INGENIOUS_NODE) or the one on
# PATH. Without Node.js 18 or later it says how to install it and exits 127.
# Only shell built-ins run before Node.js is found.

case $0 in
*/*) here=${0%/*} ;;
*) here=. ;;
esac

node=
if [ -n "${INGENIOUS_NODE:-}" ] && [ -x "$INGENIOUS_NODE" ]; then
	node=$INGENIOUS_NODE
elif command -v node >/dev/null 2>&1; then
	node=$(command -v node)
fi

install_hint() {
	echo "error: $1" >&2
	echo "The slide-deck skill runs its script with Node.js 18 or later." >&2
	echo "Install Node.js from https://nodejs.org (the LTS release), or with a package manager:" >&2
	echo "  macOS:          brew install node" >&2
	echo "  Debian, Ubuntu: sudo apt install nodejs" >&2
	echo "  Fedora:         sudo dnf install nodejs" >&2
	echo "  Windows:        winget install OpenJS.NodeJS.LTS" >&2
	echo "Then run this command again." >&2
	exit 127
}

[ -n "$node" ] || install_hint "Node.js was not found."

major=$("$node" -p 'process.versions.node.split(".")[0]' 2>/dev/null)
case $major in
'' | *[!0-9]*) install_hint "$node did not run as Node.js." ;;
esac
[ "$major" -ge 18 ] || install_hint "Node.js $major is too old."

exec "$node" "$here/build-deck.mjs" "$@"
