#!/bin/sh
# Bundles the desktop app for this machine's platform (PRD 2.0 §2, issue
# #578): `dx bundle` makes the installer (a .dmg and .app on macOS, an NSIS
# installer on Windows, an AppImage on Linux) with the host binary inside,
# beside the app, so the app can start its own host. The files go to
# dist/desktop/, named with the platform and "unsigned" unless the build
# was signed (INGENIOUS_SIGNED set). CI runs this on all three platforms in
# .github/workflows/desktop.yml.
#
# Usage: scripts/bundle-ui-desktop.sh LABEL
#   LABEL names the platform in the file names, such as macos-arm64.

set -e
label="${1:?usage: scripts/bundle-ui-desktop.sh LABEL (such as linux-x64)}"
root="$(cd "$(dirname "$0")/.." && pwd)"
out="$root/dist/desktop"

case "$(uname -s)" in
MINGW* | MSYS* | CYGWIN*) exe=.exe ;;
*) exe= ;;
esac

(cd "$root/server" && cargo build --release -p ingenious-server)

# dx copies each `external_bin` from Dioxus.toml when a file named for it
# and the build's target triple exists, and drops the triple in the bundle.
triple=$(rustc -vV | sed -n 's/^host: //p')
staged="$root/apps/ui/app/binaries"
rm -rf "$staged"
mkdir -p "$staged"
cp "$root/server/target/release/ingenious-server$exe" "$staged/ingenious-server$exe-$triple"

rm -rf "$out"
mkdir -p "$out"
(cd "$root/apps/ui/app" && dx bundle --platform desktop --release --out-dir "$out")
rm -rf "$staged"

signed=unsigned
[ -n "$INGENIOUS_SIGNED" ] && signed=signed
found=0
for file in "$out"/*; do
	[ -e "$file" ] || continue
	name=$(basename "$file")
	case "$name" in
	*.app)
		# A macOS .app is a folder; ship it zipped beside the .dmg.
		(cd "$out" && ditto -c -k --keepParent "$name" "$name.zip")
		rm -rf "$file"
		file="$file.zip"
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
	mv "$file" "$out/ingenious-desktop-$label-$signed.$ext"
	found=$((found + 1))
done
if [ "$found" -eq 0 ]; then
	echo "bundle-ui-desktop: dx bundle wrote no installer to $out" >&2
	ls -la "$out" >&2
	exit 1
fi
ls -la "$out"
