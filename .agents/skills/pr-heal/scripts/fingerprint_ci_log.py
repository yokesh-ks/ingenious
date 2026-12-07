#!/usr/bin/env python3
"""
Compute a stable fingerprint for a CI failure log.
Strips variable-content lines (timestamps, run IDs, preambles) so that two
retries of the same unfixed failure produce the same hash.
Usage: fingerprint_ci_log.py <log_file>
Output: SHA-256 hex string to stdout.
"""

import argparse
import hashlib
import re
import sys
from pathlib import Path


# Patterns anchored to line start (re.match).
_STRIP_ANCHORED = [
    r'^\s*$',                               # blank / whitespace-only
    r'^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]',  # ISO timestamps
    r'^##\[group\]',
    r'^##\[endgroup\]',
    r'^Waiting for',
    r'^Setting up',
    r'^Pulling image',
    r'^Current runner',
    r'^Agent name:',
    r'^Agent machine name:',
]

# Patterns that match anywhere in the line (re.search).
_STRIP_SEARCH = [
    r'Run ID:',
]


def should_strip_line(line: str) -> bool:
    """Check if a line should be stripped."""
    for pattern in _STRIP_ANCHORED:
        if re.match(pattern, line):
            return True
    for pattern in _STRIP_SEARCH:
        if re.search(pattern, line):
            return True
    return False


def compute_fingerprint(log_file: Path) -> str:
    """Compute SHA-256 fingerprint of filtered log."""
    with open(log_file, 'r') as f:
        lines = f.readlines()

    # Filter lines
    filtered_lines = [line for line in lines if not should_strip_line(line)]

    # Take first 60 lines (matching head -60 in shell version)
    filtered_lines = filtered_lines[:60]

    # Compute SHA-256
    content = ''.join(filtered_lines).encode('utf-8')
    return hashlib.sha256(content).hexdigest()


def main():
    parser = argparse.ArgumentParser(description="Compute CI log fingerprint")
    parser.add_argument("log_file", type=Path, help="Path to CI log file")
    args = parser.parse_args()

    if not args.log_file.exists():
        print(f"Error: Log file not found: {args.log_file}", file=sys.stderr)
        sys.exit(1)

    try:
        fingerprint = compute_fingerprint(args.log_file)
        print(fingerprint)
    except Exception as e:
        print(f"Error computing fingerprint: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()