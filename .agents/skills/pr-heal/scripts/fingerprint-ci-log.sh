#!/usr/bin/env bash
# Compute a stable fingerprint for a CI failure log.
# Strips variable-content lines (timestamps, run IDs, preambles) so that two
# retries of the same unfixed failure produce the same hash.
# Usage: fingerprint-ci-log.sh <log_file>
# Output: SHA-256 hex string to stdout.
set -euo pipefail

LOG="${1:?Usage: fingerprint-ci-log.sh <log_file>}"

grep -v \
  -e '^[[:space:]]*$' \
  -e '^[0-9]\{4\}-[0-9]\{2\}-[0-9]\{2\}T[0-9]' \
  -e 'Run ID:' \
  -e '##\[group\]' \
  -e '##\[endgroup\]' \
  -e '^Waiting for' \
  -e '^Setting up' \
  -e '^Pulling image' \
  -e '^Current runner' \
  -e '^Agent name:' \
  -e '^Agent machine name:' \
  "$LOG" \
| head -60 \
| shasum -a 256 \
| awk '{print $1}'
