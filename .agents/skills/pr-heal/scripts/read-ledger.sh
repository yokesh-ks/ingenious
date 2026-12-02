#!/usr/bin/env bash
# Read the pr-heal ledger from a hidden PR comment.
# Usage: read-ledger.sh <pr_number>
# Output: JSON ledger payload to stdout, or '{}' if no ledger exists.
set -euo pipefail

PR="${1:?Usage: read-ledger.sh <pr_number>}"
SENTINEL="forge-ci-ledger"

COMMENT_BODY=$(gh pr comment list "$PR" \
  --json id,body \
  -q ".[] | select(.body | startswith(\"<!-- $SENTINEL -->\")) | .body" \
  2>/dev/null | head -1 || true)

if [[ -z "$COMMENT_BODY" ]]; then
  echo '{}'
  exit 0
fi

# Extract JSON between first ```json fence and closing ```
echo "$COMMENT_BODY" \
  | awk '/^```json/{found=1; next} found && /^```/{exit} found{print}' \
  | jq '.'
