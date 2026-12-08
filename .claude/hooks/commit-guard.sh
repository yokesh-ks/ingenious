#!/usr/bin/env bash
# PreToolUse hook: block git commit / gh PR / issue comment writes whose
# message or body contains AI attribution. Reuses .githooks/lib/checks.sh.
# Fails open (exit 0, no decision) when it cannot parse the command.

set -uo pipefail

HOOKS_DIR="${CLAUDE_PROJECT_DIR:-.}/.githooks"
CHECKS_LIB="$HOOKS_DIR/lib/checks.sh"

if [ ! -r "$CHECKS_LIB" ]; then
  echo "commit-guard: cannot read $CHECKS_LIB; skipping (fail open)" >&2
  exit 0
fi

INPUT=$(cat)
COMMAND=$(printf '%s' "$INPUT" | jq -r '.tool_input.command // empty' 2>/dev/null) || {
  echo "commit-guard: failed to parse stdin JSON; skipping (fail open)" >&2
  exit 0
}

[ -z "$COMMAND" ] && exit 0

# Only check commands where the message/body is embedded in the command string.
# git commit without -m and editor-based commits have no inline message;
# .githooks/commit-msg enforces attribution at commit time regardless.
case "$COMMAND" in
  git\ commit*\ -m* | gh\ pr\ create* | gh\ pr\ edit* | gh\ pr\ comment* | gh\ issue\ comment* | gh\ api*\ comment*) ;;
  *) exit 0 ;;
esac

# Source the shared checks library (POSIX sh compatible).
INGENIOUS_HOOKS_DIR="$HOOKS_DIR"
# shellcheck source=../../.githooks/lib/checks.sh
. "$CHECKS_LIB"

# Attribution patterns are matched against the full command string; the
# commit message or PR body is embedded in it at this point.
hits=$(ig_attribution_hits "$COMMAND") || {
  echo "commit-guard: ig_attribution_hits failed; skipping (fail open)" >&2
  exit 0
}

if [ -n "$hits" ]; then
  reason="AI attribution blocked (AGENTS.md Principle VII). Remove these lines:"
  while IFS= read -r line; do
    [ -n "$line" ] && reason="${reason}
  > ${line}"
  done <<< "$hits"

  jq -n --arg reason "$reason" '{
    hookSpecificOutput: {
      hookEventName: "PreToolUse",
      permissionDecision: "deny",
      permissionDecisionReason: $reason
    }
  }'
fi

exit 0
