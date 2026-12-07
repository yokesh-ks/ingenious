#!/usr/bin/env python3
"""
Find the next claimable story for a given Epic issue number.
Usage: pick_issue.py <epic-number>
Prints: "<number> <title>" and exits 0, or exits 1 with an error message.
"""

import argparse
import json
import re
import subprocess
import sys
from typing import List, Dict, Any, Optional


def run_cmd(cmd: list, check: bool = True, capture: bool = True) -> subprocess.CompletedProcess:
    """Run a command and return the result."""
    result = subprocess.run(cmd, capture_output=capture, text=True, check=check)
    return result


def check_gh_auth() -> bool:
    """Check if gh is authenticated."""
    result = run_cmd(["gh", "auth", "status", "--active"], check=False, capture=True)
    return result.returncode == 0


def get_open_issues() -> List[Dict[str, Any]]:
    """Get open, unassigned issues."""
    result = run_cmd([
        "gh", "issue", "list",
        "--state", "open",
        "--assignee", "",
        "--json", "number,title,body,labels",
        "--limit", "200"
    ])
    return json.loads(result.stdout.strip())


def find_claimable_story(issues: List[Dict[str, Any]], epic_number: str) -> Optional[Dict[str, Any]]:
    """Find a claimable story for the epic."""
    pattern = re.compile(
        r'(refs|closes|fixes|resolves)\s+#' + re.escape(epic_number) + r'\b',
        re.IGNORECASE
    )

    for issue in issues:
        body = issue.get('body') or ''
        labels = [l['name'] for l in issue.get('labels', [])]
        if pattern.search(body) and 'blocked' not in labels:
            return issue
    return None


def main():
    parser = argparse.ArgumentParser(description="Find next claimable story for an Epic")
    parser.add_argument("epic_number", help="Epic issue number")
    args = parser.parse_args()

    if not args.epic_number.isdigit():
        print("Usage: pick_issue.py <epic-number>", file=sys.stderr)
        sys.exit(1)

    # Check gh authentication
    if not check_gh_auth():
        print("gh is not authenticated. Run 'gh auth login' first.", file=sys.stderr)
        sys.exit(1)

    try:
        issues = get_open_issues()

        if not issues:
            print(f"No claimable stories found for Epic #{args.epic_number}.", file=sys.stderr)
            sys.exit(1)

        story = find_claimable_story(issues, args.epic_number)

        if not story:
            print(f"No claimable stories found for Epic #{args.epic_number}.", file=sys.stderr)
            sys.exit(1)

        print(f"{story['number']} {story['title']}")
        sys.exit(0)

    except subprocess.CalledProcessError as e:
        print(f"Error running command: {e}", file=sys.stderr)
        sys.exit(1)
    except json.JSONDecodeError as e:
        print(f"Error parsing JSON: {e}", file=sys.stderr)
        sys.exit(1)
    except Exception as e:
        print(f"Unexpected error: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
