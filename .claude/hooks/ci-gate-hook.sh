#!/usr/bin/env bash
# PreToolUse hook: block `gh pr create` when the branch already has a PR
# with a failing CI run. Prevents the "open a PR, ignore red CI" anti-pattern.
# Exits 2 (deny) when CI is actively failing. Fails open on any error.

trap 'exit 0' ERR
set -euo pipefail

# Parse the command from the hook input.
INPUT=$(cat)
COMMAND=$(printf '%s' "$INPUT" | jq -r '.tool_input.command // empty' 2>/dev/null) || exit 0

# Only run for gh pr create; fail open for everything else.
case "$COMMAND" in
  gh\ pr\ create*) ;;
  *) exit 0 ;;
esac

CWD=$(printf '%s' "$INPUT" | jq -r '.cwd // empty' 2>/dev/null) || exit 0
[ -z "$CWD" ] && exit 0

cd "$CWD" 2>/dev/null || exit 0

command -v git >/dev/null 2>&1 || exit 0
command -v gh  >/dev/null 2>&1 || exit 0

BRANCH=$(git rev-parse --abbrev-ref HEAD 2>/dev/null) || exit 0
[ -z "$BRANCH" ] || [ "$BRANCH" = "HEAD" ] && exit 0

# Check all open PRs on this branch (no --limit; a branch with multiple
# open PRs is rare but all must be checked).
PR_JSON=$(gh pr list --head "$BRANCH" --state open --json number,statusCheckRollup \
  2>/dev/null) || exit 0

PR_COUNT=$(printf '%s' "$PR_JSON" | jq 'length' 2>/dev/null) || exit 0
[ "$PR_COUNT" -eq 0 ] && exit 0  # No existing PR — allow gh pr create.

# If any open PR has a failing check, block.
FAILING_PR=$(printf '%s' "$PR_JSON" \
  | jq -r '.[] | select((.statusCheckRollup // []) | map(.conclusion) | any(. == "FAILURE" or . == "TIMED_OUT")) | .number' \
  2>/dev/null | head -1) || exit 0

if [ -n "$FAILING_PR" ]; then
  printf '%s\n' '{"decision":"block","reason":"CI is failing on the existing PR (#'"$FAILING_PR"') for branch '"$BRANCH"'. Fix CI before opening another PR. Run: gh pr view '"$FAILING_PR"' --web  or  gh run list --branch '"$BRANCH"'"}'
  exit 2
fi

exit 0
