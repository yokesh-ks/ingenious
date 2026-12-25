#!/bin/sh
# Build and test the JS agent SDK in packages/agent-sdk-js (#659), and
# check that the shipped app doesn't depend on it: the SDK is for apps
# outside Ingenious. CI job: agent-sdk.
#
# Usage: scripts/check-agent-sdk.sh

set -e
root=$(cd "$(dirname "$0")/.." && pwd)
named=$(grep -rlE 'ingenious-agent-sdk|agent-sdk-js' "$root/apps/web/src" "$root/apps/web/package.json" "$root/apps/desktop/src" || true)
if [ -n "$named" ]; then
	echo "agent-sdk: the shipped app uses the JS agent SDK, which is for apps outside Ingenious:" >&2
	echo "$named" >&2
	exit 1
fi
cd "$root/packages/agent-sdk-js"
[ -d node_modules ] || npm ci
npm test
echo "agent-sdk: ok"
