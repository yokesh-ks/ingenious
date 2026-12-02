#!/bin/bash
# Find the next claimable story for a given Epic issue number.
# Usage: pick-issue.sh <epic-number>
# Prints: "<number> <title>" and exits 0, or exits 1 with an error message.
set -uo pipefail

if [ $# -ne 1 ] || ! [[ "$1" =~ ^[0-9]+$ ]]; then
    echo "Usage: pick-issue.sh <epic-number>" >&2
    exit 1
fi

EPIC="$1"

# Require gh to be authenticated.
if ! gh auth status --active >/dev/null 2>&1; then
    echo "gh is not authenticated. Run 'gh auth login' first." >&2
    exit 1
fi

# Fetch open story issues that are unassigned and not blocked.
# A story belongs to an epic when its body contains "Refs #<epic>" or
# "Closes #<epic>" (case-insensitive, as the CI pr-body check expects).
ISSUES=$(gh issue list \
    --label "story" \
    --state open \
    --assignee "" \
    --json number,title,body,labels \
    --limit 200)

if [ -z "$ISSUES" ] || [ "$ISSUES" = "[]" ]; then
    echo "No claimable stories found for Epic #${EPIC}." >&2
    exit 1
fi

# Filter: must reference the epic AND must not carry the "blocked" label.
MATCH=$(echo "$ISSUES" | \
    python3 -I -c "
import sys, json, re

epic = '$EPIC'
issues = json.load(sys.stdin)
pattern = re.compile(
    r'(refs|closes|fixes|resolves)\s+#' + re.escape(epic) + r'\b',
    re.IGNORECASE
)

for issue in issues:
    body = issue.get('body') or ''
    labels = [l['name'] for l in issue.get('labels', [])]
    if pattern.search(body) and 'blocked' not in labels:
        print(issue['number'], issue['title'])
        break
" 2>/dev/null)

if [ -z "$MATCH" ]; then
    echo "No claimable stories found for Epic #${EPIC}." >&2
    exit 1
fi

echo "$MATCH"
