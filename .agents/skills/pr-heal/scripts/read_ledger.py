#!/usr/bin/env python3
"""
Read the pr-heal ledger from a hidden PR comment.
Usage: read_ledger.py <pr_number>
Output: JSON ledger payload to stdout, or '{}' if no ledger exists.
"""

import argparse
import json
import re
import subprocess
import sys
from typing import Any, Dict, Optional


def run_cmd(cmd: list, check: bool = True, capture: bool = True) -> subprocess.CompletedProcess:
    """Run a command and return the result."""
    result = subprocess.run(cmd, capture_output=capture, text=True, check=check)
    return result


def _get_repo() -> str:
    result = run_cmd(["gh", "repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner"], check=False)
    return result.stdout.strip()


def _list_comments(repo: str, pr_number: str) -> list:
    """Return all issue comments for a PR via the REST API."""
    result = run_cmd(
        ["gh", "api", "--paginate", f"repos/{repo}/issues/{pr_number}/comments"],
        check=False,
    )
    if result.returncode != 0:
        return []
    comments: list = []
    for line in result.stdout.splitlines():
        line = line.strip()
        if line.startswith("["):
            try:
                comments.extend(json.loads(line))
            except json.JSONDecodeError:
                pass
    return comments


def main():
    parser = argparse.ArgumentParser(description="Read pr-heal ledger from PR comment")
    parser.add_argument("pr_number", help="PR number")
    args = parser.parse_args()

    SENTINEL = "ig-ci-ledger"

    try:
        repo = _get_repo()
        comments = _list_comments(repo, args.pr_number)
        comment_body = ""
        for c in comments:
            if c.get("body", "").startswith(f"<!-- {SENTINEL} -->"):
                comment_body = c["body"]
                break

        if not comment_body:
            print("{}")
            return

        # Extract JSON between first ```json fence and closing ```
        # Find the first ```json and the next ```
        json_start = comment_body.find("```json")
        if json_start == -1:
            print("{}")
            return

        json_start += 7  # Skip ```json
        json_end = comment_body.find("```", json_start)
        if json_end == -1:
            print("{}")
            return

        json_str = comment_body[json_start:json_end].strip()
        ledger = json.loads(json_str)
        print(json.dumps(ledger, indent=2))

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