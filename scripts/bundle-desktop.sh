#!/bin/sh
# Bundles the desktop app for this machine's system (ADR 0036, #770): the
# React UI from apps/web and the host binary go inside a Tauri installer (a
# .dmg and .app on macOS, NSIS and MSI installers on Windows, an AppImage,
# .deb and .rpm on Linux). The files go to dist/desktop/, named with the
# platform and "unsigned" unless the build was signed (INGENIOUS_SIGNED
# set). CI runs this on all three systems in .github/workflows/desktop.yml.
#
# Usage: scripts/bundle-desktop.sh LABEL
#   LABEL names the platform in the file names, such as macos-arm64.
# Needs the Tauri CLI: cargo install tauri-cli --version "^2" --locked

set -e
label="${1:?usage: scripts/bundle-desktop.sh LABEL (such as linux-x64)}"
root="$(cd "$(dirname "$0")/.." && pwd)"
out="$root/dist/desktop"

"$root/scripts/stage-desktop.sh" release

rm -rf "$out"
mkdir -p "$out"
(cd "$root/apps/desktop" && cargo tauri build)
bundles="$root/apps/desktop/target/release/bundle"

signed=unsigned
[ -n "$INGENIOUS_SIGNED" ] && signed=signed
found=0
for file in "$bundles"/*/*; do
	[ -e "$file" ] || continue
	name=$(basename "$file")
	case "$name" in
	*.app)
		# A macOS .app is a folder; ship it zipped beside the .dmg.
		(cd "$(dirname "$file")" && ditto -c -k --keepParent "$name" "$out/$name.zip")
		file="$out/$name.zip"
		ext=app.zip
		;;
	*.dmg) ext=dmg ;;
	*.exe) ext=exe ;;
	*.msi) ext=msi ;;
	*.AppImage) ext=AppImage ;;
	*.deb) ext=deb ;;
	*.rpm) ext=rpm ;;
	*) continue ;;
	esac
	cp "$file" "$out/ingenious-desktop-$label-$signed.$ext"
	[ "$ext" = app.zip ] && rm -f "$file"
	found=$((found + 1))
done
if [ "$found" -eq 0 ]; then
	echo "bundle-desktop: cargo tauri build wrote no installer under $bundles" >&2
	exit 1
fi
ls -la "$out"
