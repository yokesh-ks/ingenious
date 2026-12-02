#!/usr/bin/env bash
# PreToolUse hook: block git commit and git push on main/master.
# Fails open (exit 0, no decision) when it cannot determine the branch.

set -uo pipefail

INPUT=$(cat)
COMMAND=$(printf '%s' "$INPUT" | jq -r '.tool_input.command // empty' 2>/dev/null) || {
  echo "main-guard: failed to parse stdin JSON; skipping (fail open)" >&2
  exit 0
}

[ -z "$COMMAND" ] && exit 0

case "$COMMAND" in
  git\ commit* | git\ push*) ;;
  *) exit 0 ;;
esac

# Use the folder the command runs in (the payload's cwd): the harness may
# start this hook in the main checkout while the agent works in a worktree.
CWD=$(printf '%s' "$INPUT" | jq -r '.cwd // empty' 2>/dev/null)
[ -n "$CWD" ] && [ -d "$CWD" ] || CWD=.

BRANCH=$(git -C "$CWD" symbolic-ref --short -q HEAD 2>/dev/null) || exit 0

case "$BRANCH" in
  main | master)
    [ "${INGENIOUS_ALLOW_MAIN:-}" = "1" ] && exit 0
    reason="Working on '${BRANCH}' is blocked. Use workspace-setup to create a branch (see .agents/skills/workspace-setup/). Maintainer override: INGENIOUS_ALLOW_MAIN=1."
    jq -n --arg reason "$reason" '{
      hookSpecificOutput: {
        hookEventName: "PreToolUse",
        permissionDecision: "deny",
        permissionDecisionReason: $reason
      }
    }'
    ;;
esac

exit 0
