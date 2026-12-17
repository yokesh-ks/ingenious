#!/bin/sh
# Format-check, lint and test the shared Pure-Rust UI in apps/ui (PRD §5.1,
# ADR 0025), for both the desktop and the web build. `dx` writes the real
# stylesheet; an empty one is enough for cargo, which only checks that the
# asset exists. CI job: ui.
#
# Usage: scripts/check-ui.sh [--build] [--wasm]
#   --build  also runs `dx build` for web and desktop (needs the Dioxus CLI
#            at the version pinned in apps/ui/Cargo.toml)
#   --wasm   also runs the transport contract against the browser socket
#            (needs wasm-bindgen-test-runner and Node 22 or later)

set -e
cd "$(dirname "$0")/../apps/ui"
[ -f app/assets/tailwind.css ] || : > app/assets/tailwind.css
cargo fmt --all -- --check
# Views reach the host only through app/src/host.rs and the machine only
# through app/src/capabilities.rs (PRD §5.1): no other file in the app may
# name a transport or a target's capabilities. Tests may use the fakes.
named=$(grep -rlE 'transport::(native|web|memory)|NativeConnector|WebConnector|MemoryConnector' app/src | grep -v '^app/src/host.rs$' || true)
if [ -n "$named" ]; then
	echo "ui: these files name a transport; reach the host through app/src/host.rs instead:" >&2
	echo "$named" >&2
	exit 1
fi
named=$(grep -rlE 'platform::(desktop|web)|dioxus::desktop|rfd::|notify_rust|web_sys::(Notification|Clipboard)' app/src | grep -v '^app/src/capabilities.rs$' || true)
if [ -n "$named" ]; then
	echo "ui: these files name a target's capabilities; take the Platform from app/src/capabilities.rs instead:" >&2
	echo "$named" >&2
	exit 1
fi
# Icons come from crates/components/src/icon.rs, which hides them from
# screen readers; the icons crate's own components add an English title.
named=$(grep -rlE 'use icons::|icons::(DioxusIcon|[A-Z][A-Za-z0-9]* *\{)' app/src crates/components/src | grep -v '^crates/components/src/icon.rs$' || true)
if [ -n "$named" ]; then
	echo "ui: these files use the icons crate directly; use components::icon instead:" >&2
	echo "$named" >&2
	exit 1
fi
# The JS SDK is for apps outside Ingenious (#659, Pure-Rust addendum §5):
# the shipped app must not depend on it.
named=$(grep -rlE 'ingenious-agent-sdk|agent-sdk-js' . --exclude-dir=target --exclude-dir=node_modules --exclude-dir=dist || true)
if [ -n "$named" ]; then
	echo "ui: these files use the JS agent SDK, which is for apps outside Ingenious:" >&2
	echo "$named" >&2
	exit 1
fi
cargo clippy --workspace --all-targets --features ingenious-ui/desktop -- -D warnings
cargo clippy --workspace --target wasm32-unknown-unknown --features ingenious-ui/web -- -D warnings
# Tests run under cargo nextest where it is installed (CI installs it);
# nextest skips doc tests, so those run on their own.
features=ingenious-ui/desktop,transport/contract
if command -v cargo-nextest > /dev/null 2>&1; then
	cargo nextest run --workspace --features "$features" --no-tests=pass
	cargo test --workspace --features "$features" --doc
else
	cargo test --workspace --features "$features"
fi
# How much of English each language covers (Issue #643), and which
# translations are stale or unreviewed (Issue #644).
cargo run -q -p i18n --example coverage
cargo run -q -p i18n --example translations -- check
for arg in "$@"; do
	case "$arg" in
	--build) (cd app && dx build --platform web && dx build --platform desktop) ;;
	--wasm)
		cargo build -p transport --example echo_host
		port=39117
		target/debug/examples/echo_host "$port" > /dev/null &
		echo_pid=$!
		trap 'kill "$echo_pid" 2>/dev/null' EXIT
		sleep 1
		CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner \
			INGENIOUS_ECHO_URL="ws://127.0.0.1:$port/ws" \
			cargo test -p transport --target wasm32-unknown-unknown --features contract --test web_contract
		;;
	esac
done
echo "ui: ok"
