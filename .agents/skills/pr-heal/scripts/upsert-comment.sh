#!/usr/bin/env bash
# Idempotent upsert of a sentinel-tagged PR comment.
# Usage: upsert-comment.sh <pr_number> <sentinel> <body_file>
#   <sentinel>  one of: forge-ci-ledger  forge-blocked-items
#   <body_file> path to a file whose contents become the comment body
# The comment body must begin with <!-- <sentinel> --> on the first line.
set -euo pipefail

PR="${1:?Usage: upsert-comment.sh <pr_number> <sentinel> <body_file>}"
SENTINEL="${2:?missing sentinel}"
BODY_FILE="${3:?missing body_file}"

REPO=$(gh repo view --json nameWithOwner -q '.nameWithOwner')

EXISTING_ID=$(gh pr comment list "$PR" \
  --json id,body \
  -q ".[] | select(.body | startswith(\"<!-- $SENTINEL -->\")) | .id" \
  2>/dev/null | head -1 || true)

if [[ -n "$EXISTING_ID" ]]; then
  gh api --method PATCH \
    "/repos/$REPO/issues/comments/$EXISTING_ID" \
    --field "body=@$BODY_FILE" \
    -q '"updated: " + (.id | tostring)'
else
  gh pr comment "$PR" --body-file "$BODY_FILE" -q '"created: " + (.id | tostring)'
fi
