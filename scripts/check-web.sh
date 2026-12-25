#!/bin/sh
# Format, lint, type-check, test and build the React UI in apps/web (#771,
# ADR 0035), then check every view's text against locales/. CI job: web.
#
# Usage: scripts/check-web.sh [--e2e]
#   --e2e  also open the main routes in Chromium with Playwright, in both
#          themes (needs `npx playwright install chromium` once)

set -e
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root/apps/web"
[ -d node_modules ] || npm ci
npm run format:check
npm run lint
npm run typecheck
npm run i18n:check
node "$root/scripts/catalogue.mjs" check
npm test
npm run build
npm run perf
if [ "${1:-}" = "--e2e" ]; then
	npm run e2e
fi
echo "web: ok"
