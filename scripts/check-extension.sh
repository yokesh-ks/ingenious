#!/bin/sh
# Lint, build and test the Chrome extension in apps/extension (#579,
# ADR 0031). CI job: extension.
#
# Usage: scripts/check-extension.sh

set -e
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root/apps/extension"
[ -d node_modules ] || npm ci
npm run lint
npm test
echo "extension: ok"
