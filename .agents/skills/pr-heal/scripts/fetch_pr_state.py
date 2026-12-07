#!/usr/bin/env python3
"""
Fetch failing CI check-runs and unresolved review threads for a PR.
Usage: fetch_pr_state.py <pr_number>
Output: JSON to stdout with keys check_runs and review_threads.
"""

import argparse
import json
import subprocess
import sys
from typing import Any, Dict, List, Optional


def run_cmd(cmd: List[str], check: bool = True, capture: bool = True) -> subprocess.CompletedProcess:
    """Run a command and return the result."""
    result = subprocess.run(cmd, capture_output=capture, text=True, check=check)
    return result


def get_repo_name() -> str:
    """Get repository name with owner."""
    result = run_cmd(["gh", "repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner"])
    return result.stdout.strip()


def get_head_sha(pr_number: str) -> str:
    """Get HEAD SHA for a PR."""
    result = run_cmd(["gh", "pr", "view", pr_number, "--json", "headRefOid", "-q", ".headRefOid"])
    return result.stdout.strip()


def get_failing_check_runs(repo: str, head_sha: str) -> List[Dict[str, Any]]:
    """Get failing check runs for HEAD SHA."""
    result = run_cmd([
        "gh", "api",
        f"/repos/{repo}/commits/{head_sha}/check-runs?per_page=100",
        "-q", '[.check_runs[] | select(.conclusion == "failure" or .conclusion == "timed_out") | {name: .name, status: .status, conclusion: .conclusion, log_url: .details_url, id: .id}]'
    ])
    return json.loads(result.stdout.strip())


def get_unresolved_review_threads(owner: str, name: str, pr_number: str) -> List[Dict[str, Any]]:
    """Get unresolved review threads via GraphQL."""
    query = """
    query($owner:String!, $name:String!, $pr:Int!) {
      repository(owner:$owner, name:$name) {
        pullRequest(number:$pr) {
          reviewThreads(first:100) {
            nodes {
              id
              isResolved
              isOutdated
              comments(first:1) {
                nodes {
                  body
                  path
                  line
                  author { login }
                  diffHunk
                }
              }
            }
          }
        }
      }
    }
    """
    result = run_cmd([
        "gh", "api", "graphql",
        "-f", f"query={query}",
        "-f", f"owner={owner}",
        "-f", f"name={name}",
        "-F", f"pr={pr_number}",
        "-q", '[.data.repository.pullRequest.reviewThreads.nodes[] | select(.isResolved == false and .isOutdated == false) | {id: .id, body: .comments.nodes[0].body, path: .comments.nodes[0].path, line: .comments.nodes[0].line, reviewer: .comments.nodes[0].author.login, diff_hunk: .comments.nodes[0].diffHunk}]'
    ])
    return json.loads(result.stdout.strip())


def main():
    parser = argparse.ArgumentParser(description="Fetch PR state for pr-heal")
    parser.add_argument("pr_number", help="PR number")
    args = parser.parse_args()

    try:
        repo = get_repo_name()
        head_sha = get_head_sha(args.pr_number)

        owner, name = repo.split("/", 1)

        check_runs = get_failing_check_runs(repo, head_sha)
        review_threads = get_unresolved_review_threads(owner, name, args.pr_number)

        output = {
            "check_runs": check_runs,
            "review_threads": review_threads,
            "head_sha": head_sha
        }

        print(json.dumps(output, indent=2))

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