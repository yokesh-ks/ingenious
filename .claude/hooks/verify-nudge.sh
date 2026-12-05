#!/usr/bin/env bash
# Stop hook: enforce verify-before-done when files were changed.
#
# BLOCKING path: staged or committed files exist AND no verification command
# appears in the transcript AND no verify output file exists in
# output/scratchpad/ for the current branch → exits 2 (deny).
#
# ADVISORY path (legacy): same conditions but the scratchpad directory does
# not exist (pre-verify-before-done sessions) → exits 0 with additionalContext.
#
# Fails open (exits 0) on any parsing or tool error.

trap 'exit 0' ERR

INPUT=$(cat)
TRANSCRIPT=$(printf '%s' "$INPUT" | jq -r '.transcript_path // empty' 2>/dev/null) || exit 0

ROOT=$(git rev-parse --show-toplevel 2>/dev/null) || exit 0

# Check for uncommitted changes (tracked or untracked).
if git diff --quiet HEAD 2>/dev/null \
    && git diff --cached --quiet HEAD 2>/dev/null \
    && ! git status --porcelain 2>/dev/null | grep -q '^[^?]'; then
  exit 0
fi

# Grep the transcript for known verification commands.
VERIFY_PATTERN='scripts/check-all\.sh\|verify-before-done\|validate-sop\.sh\|test-hooks\.sh\|check-commits\.sh\|check-skills\.sh\|check-sop\.sh\|check-notice\.sh\|check-links\.mjs\|check-pr-body\.sh\|check-prd-names\.sh'

if [ -n "$TRANSCRIPT" ] && [ -r "$TRANSCRIPT" ]; then
  if grep -q "$VERIFY_PATTERN" "$TRANSCRIPT" 2>/dev/null; then
    exit 0
  fi
fi

# Check for a verify output file in output/scratchpad/ for the current branch.
BRANCH=$(git rev-parse --abbrev-ref HEAD 2>/dev/null) || exit 0
SCRATCHPAD="$ROOT/output/scratchpad"

if [ -d "$SCRATCHPAD" ]; then
  # Look for any baseline.md or verify output written for this branch.
  SAFE_BRANCH=$(printf '%s' "$BRANCH" | tr '/' '-')
  if find "$SCRATCHPAD" -name "baseline.md" -newer "$ROOT/AGENTS.md" 2>/dev/null | grep -q .; then
    exit 0
  fi
  if find "$SCRATCHPAD" \( -name "*verify*" -o -name "*check-all*" \) 2>/dev/null | grep -q .; then
    exit 0
  fi
  # Scratchpad exists but no evidence found — blocking deny.
  printf '%s\n' '{"decision":"block","reason":"Files were modified but no verification evidence exists. Run scripts/check-all.sh (or invoke verify-before-done) and ensure output/scratchpad/ has a baseline before claiming completion."}'
  exit 2
fi

# Advisory path: scratchpad directory not yet created (early-stage sessions).
jq -n '{
  hookSpecificOutput: {
    additionalContext: "Files were modified but no verification command ran. Run scripts/check-all.sh or invoke verify-before-done before claiming completion."
  }
}'

exit 0
