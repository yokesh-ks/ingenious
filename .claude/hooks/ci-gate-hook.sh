#!/usr/bin/env bash
# PreToolUse hook: block `gh pr create` when the branch already has a PR
# with a failing CI run. Prevents the "open a PR, ignore red CI" anti-pattern.
# Exits 2 (deny) when CI is actively failing. Fails open on any error.

trap 'exit 0' ERR
set -euo pipefail

# Parse the command from the hook input.
INPUT=$(cat)
CWD=$(printf '%s' "$INPUT" | jq -r '.cwd // empty' 2>/dev/null) || exit 0
[ -z "$CWD" ] && exit 0

cd "$CWD" 2>/dev/null || exit 0

command -v git >/dev/null 2>&1 || exit 0
command -v gh  >/dev/null 2>&1 || exit 0

BRANCH=$(git rev-parse --abbrev-ref HEAD 2>/dev/null) || exit 0
[ -z "$BRANCH" ] || [ "$BRANCH" = "HEAD" ] && exit 0

# Check for an existing PR on this branch.
PR_JSON=$(gh pr list --head "$BRANCH" --state open --json number,statusCheckRollup \
  --limit 1 2>/dev/null) || exit 0

PR_COUNT=$(printf '%s' "$PR_JSON" | jq 'length' 2>/dev/null) || exit 0
[ "$PR_COUNT" -eq 0 ] && exit 0  # No existing PR — allow gh pr create.

# A PR exists. Check its CI status.
STATUS=$(printf '%s' "$PR_JSON" \
  | jq -r '.[0].statusCheckRollup // [] | map(.conclusion) | if any(. == "FAILURE" or . == "TIMED_OUT") then "failing" else "ok" end' \
  2>/dev/null) || exit 0

if [ "$STATUS" = "failing" ]; then
  PR_NUMBER=$(printf '%s' "$PR_JSON" | jq -r '.[0].number' 2>/dev/null) || exit 0
  printf '%s\n' '{"decision":"block","reason":"CI is failing on the existing PR (#'"$PR_NUMBER"') for branch '"$BRANCH"'. Fix CI before opening another PR. Run: gh pr view '"$PR_NUMBER"' --web  or  gh run list --branch '"$BRANCH"'"}'
  exit 2
fi

exit 0
