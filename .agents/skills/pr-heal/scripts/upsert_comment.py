#!/usr/bin/env python3
"""
Idempotent upsert of a sentinel-tagged PR comment.
Usage: upsert_comment.py <pr_number> <sentinel> <body_file>
  <sentinel>  one of: ig-ci-ledger  ig-blocked-items
  <body_file> path to a file whose contents become the comment body
The comment body must begin with <!-- <sentinel> --> on the first line.
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path
from typing import Optional


def run_cmd(cmd: list, check: bool = True, capture: bool = True) -> subprocess.CompletedProcess:
    """Run a command and return the result."""
    result = subprocess.run(cmd, capture_output=capture, text=True, check=check)
    return result


def get_repo_name() -> str:
    """Get repository name with owner."""
    result = run_cmd(["gh", "repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner"])
    return result.stdout.strip()


def find_existing_comment(pr_number: str, sentinel: str) -> Optional[str]:
    """Find existing comment ID with sentinel via the REST API."""
    repo = get_repo_name()
    result = run_cmd(
        ["gh", "api", "--paginate", f"repos/{repo}/issues/{pr_number}/comments"],
        check=False,
    )
    if result.returncode != 0:
        return None
    comments: list = []
    for line in result.stdout.splitlines():
        line = line.strip()
        if line.startswith("["):
            try:
                comments.extend(json.loads(line))
            except json.JSONDecodeError:
                pass
    for comment in comments:
        if comment.get("body", "").startswith(f"<!-- {sentinel} -->"):
            return str(comment["id"])
    return None


def update_comment(repo: str, comment_id: str, body_file: Path) -> bool:
    """Update existing comment."""
    result = run_cmd([
        "gh", "api", "--method", "PATCH",
        f"/repos/{repo}/issues/comments/{comment_id}",
        "--field", f"body=@{body_file}",
        "-q", '"updated: " + (.id | tostring)'
    ], check=False)
    return result.returncode == 0


def create_comment(pr_number: str, body_file: Path) -> bool:
    """Create new comment."""
    result = run_cmd([
        "gh", "pr", "comment", pr_number,
        "--body-file", str(body_file),
        "-q", '"created: " + (.id | tostring)'
    ], check=False)
    return result.returncode == 0


def main():
    parser = argparse.ArgumentParser(description="Upsert PR comment with sentinel")
    parser.add_argument("pr_number", help="PR number")
    parser.add_argument("sentinel", choices=["ig-ci-ledger", "ig-blocked-items"], help="Sentinel tag")
    parser.add_argument("body_file", type=Path, help="Path to comment body file")
    args = parser.parse_args()

    if not args.body_file.exists():
        print(f"Error: Body file not found: {args.body_file}", file=sys.stderr)
        sys.exit(1)

    # Verify body file starts with sentinel
    with open(args.body_file, 'r') as f:
        first_line = f.readline().strip()
        if not first_line.startswith(f"<!-- {args.sentinel} -->"):
            print(f"Error: Body file must start with <!-- {args.sentinel} -->", file=sys.stderr)
            sys.exit(1)

    try:
        repo = get_repo_name()
        existing_id = find_existing_comment(args.pr_number, args.sentinel)

        if existing_id:
            success = update_comment(repo, existing_id, args.body_file)
            if success:
                print(f"updated: {existing_id}")
            else:
                print("Error: Failed to update comment", file=sys.stderr)
                sys.exit(1)
        else:
            success = create_comment(args.pr_number, args.body_file)
            if success:
                print("created: <new>")
            else:
                print("Error: Failed to create comment", file=sys.stderr)
                sys.exit(1)

    except subprocess.CalledProcessError as e:
        print(f"Error running command: {e}", file=sys.stderr)
        sys.exit(1)
    except Exception as e:
        print(f"Unexpected error: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()