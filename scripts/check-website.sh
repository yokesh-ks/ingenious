#!/bin/sh
# Lint, test and build the marketing website in apps/website (#597,
# ADR 0032), then run the accessibility checks on the built pages (#598).
# CI job: website.
#
# Usage: scripts/check-website.sh

set -e
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root/apps/website"
[ -d node_modules ] || npm ci
npm run lint
npm test
npm run build
npm run check-pages
echo "website: ok"
