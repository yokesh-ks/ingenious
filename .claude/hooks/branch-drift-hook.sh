#!/usr/bin/env bash
# PreToolUse hook: advisory warning when the current branch has drifted far
# from its base Epic feature branch (or origin/main as fallback).
# Non-blocking: always exits 0. Fails open on any error.

trap 'exit 0' ERR
set -euo pipefail

THRESHOLD="${BRANCH_DRIFT_THRESHOLD:-20}"

# Parse the branch name from the hook input (cwd-based).
INPUT=$(cat)
CWD=$(printf '%s' "$INPUT" | jq -r '.cwd // empty' 2>/dev/null) || exit 0
[ -z "$CWD" ] && exit 0

cd "$CWD" 2>/dev/null || exit 0

# Need git.
command -v git >/dev/null 2>&1 || exit 0

BRANCH=$(git rev-parse --abbrev-ref HEAD 2>/dev/null) || exit 0
[ -z "$BRANCH" ] || [ "$BRANCH" = "HEAD" ] && exit 0

# Determine base: prefer the epic feature branch this task branch targets.
# Task branches follow feat/slug-<story> and belong to feature/<epic>.
# Try to find a matching feature/* branch; fall back to origin/main.
BASE=""
STORY_NUM=$(printf '%s' "$BRANCH" | grep -oE '[0-9]+$') || true
if [ -n "$STORY_NUM" ]; then
  # Look for a feature branch that lists this story as a sub-issue.
  # Simple heuristic: any local or remote feature/* branch.
  FEATURE=$(git branch -a 2>/dev/null \
    | sed 's|^[* ]*||; s|^remotes/origin/||' \
    | grep '^feature/' \
    | head -1) || true
  [ -n "$FEATURE" ] && BASE="origin/$FEATURE"
fi
[ -z "$BASE" ] && BASE="origin/main"

# Ensure base ref exists; fall back through origin/main → main.
git rev-parse --verify "$BASE" >/dev/null 2>&1 || BASE="origin/main"
git rev-parse --verify "$BASE" >/dev/null 2>&1 || BASE="main"
git rev-parse --verify "$BASE" >/dev/null 2>&1 || exit 0

COMMITS=$(git rev-list --count "$BASE".."$BRANCH" 2>/dev/null) || exit 0

if [ "$COMMITS" -ge "$THRESHOLD" ]; then
  jq -n --arg base "$BASE" --arg branch "$BRANCH" --argjson n "$COMMITS" \
    --argjson t "$THRESHOLD" '{
    hookSpecificOutput: {
      additionalContext: ("Branch-drift warning: \(.branch) is \(.n) commits ahead of \(.base) (threshold: \(.t)). Consider rebasing onto \(.base) before the diff grows harder to merge. Run: git rebase \(.base)")
    }
  }'
fi

exit 0
