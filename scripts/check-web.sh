#!/bin/sh
# Lint, check the string catalogue, test, type-check and build the web SPA.
# CI job: web.
#
# Usage: scripts/check-web.sh   (run `npm ci` in apps/web first)

set -e
cd "$(dirname "$0")/../apps/web"
npx biome check .
npm run check:i18n
npx playwright install chromium --with-deps
npm test
npm run build
echo "web: ok"
