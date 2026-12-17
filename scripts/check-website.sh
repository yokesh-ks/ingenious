#!/bin/sh
# Lint and build the marketing website in apps/website (#597, ADR 0032).
# CI job: website.
#
# Usage: scripts/check-website.sh

set -e
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root/apps/website"
[ -d node_modules ] || npm ci
npm run lint
npm run build
echo "website: ok"
