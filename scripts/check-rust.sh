#!/bin/sh
# Supply-chain and spelling checks for both Rust workspaces (PRD §5.1
# tooling, Issue #637): cargo deny (licences, bans, sources, advisories)
# with the root deny.toml, which it finds by looking upward from each
# workspace; cargo audit with each workspace's .cargo/audit.toml; and typos
# over the repository with _typos.toml. CI job: rust-quality.
#
# A tool that is not installed is skipped with a note, so the script runs
# on any machine; CI sets INGENIOUS_REQUIRE_TOOLS=1 to make a missing tool
# fail instead. Install them with:
#   cargo install --locked cargo-deny cargo-audit typos-cli
#
# Usage: scripts/check-rust.sh

set -e
root=$(cd "$(dirname "$0")/.." && pwd)

have() {
	if command -v "$1" > /dev/null 2>&1; then
		return 0
	fi
	if [ "${INGENIOUS_REQUIRE_TOOLS:-}" = 1 ]; then
		echo "rust: $1 is not installed" >&2
		exit 1
	fi
	echo "rust: skipped $2: $1 is not installed"
	return 1
}

if have cargo-deny "cargo deny"; then
	for workspace in server apps/ui apps/desktop; do
		cargo deny --manifest-path "$root/$workspace/Cargo.toml" check
	done
fi
if have cargo-audit "cargo audit"; then
	for workspace in server apps/ui apps/desktop; do
		(cd "$root/$workspace" && cargo audit)
	done
fi
if have typos typos; then
	(cd "$root" && typos)
fi
echo "rust: ok"
