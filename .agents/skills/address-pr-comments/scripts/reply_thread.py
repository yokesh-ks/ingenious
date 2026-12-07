#!/usr/bin/env python3
"""
Reply to a PR review thread and optionally resolve it.

Usage: reply_thread.py <thread_id> <body> [--resolve]

thread_id:  the GraphQL node ID of the review thread
body:       the reply text
--resolve:  also resolve the thread after replying
"""

import argparse
import json
import subprocess
import sys
from typing import Optional


def run_cmd(cmd: list, check: bool = True, capture: bool = True) -> subprocess.CompletedProcess:
    """Run a command and return the result."""
    result = subprocess.run(cmd, capture_output=capture, text=True, check=check)
    return result


def die(msg: str) -> None:
    """Print error and exit."""
    print(f"error: {msg}", file=sys.stderr)
    sys.exit(1)


def main():
    parser = argparse.ArgumentParser(description="Reply to PR review thread")
    parser.add_argument("thread_id", help="GraphQL node ID of the review thread")
    parser.add_argument("body", help="Reply text")
    parser.add_argument("--resolve", action="store_true", help="Also resolve the thread after replying")
    args = parser.parse_args()

    # Check gh authentication
    result = run_cmd(["gh", "auth", "status"], check=False, capture=True)
    if result.returncode != 0:
        die("gh is not authenticated.  Run: gh auth login")

    # --- reply ---
    REPLY_MUTATION = '''
    mutation($threadId: ID!, $body: String!) {
      addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $threadId, body: $body}) {
        comment {
          id
          url
        }
      }
    }
    '''

    result = run_cmd([
        "gh", "api", "graphql",
        "-f", f"query={REPLY_MUTATION}",
        "-f", f"threadId={args.thread_id}",
        "-f", f"body={args.body}"
    ], check=False)

    if result.returncode != 0:
        die(f"reply failed: {result.stderr}")

    try:
        data = json.loads(result.stdout)
        errors = data.get("errors")
        if errors:
            die(f"GraphQL errors on reply: {errors}")

        comment_url = data.get("data", {}).get("addPullRequestReviewThreadReply", {}).get("comment", {}).get("url")
        if not comment_url:
            die("reply succeeded but no comment URL returned")

        print(f"Replied: {comment_url}")

    except json.JSONDecodeError:
        die(f"Invalid JSON response: {result.stdout}")

    # --- resolve (optional) ---
    if args.resolve:
        RESOLVE_MUTATION = '''
        mutation($threadId: ID!) {
          resolveReviewThread(input: {threadId: $threadId}) {
            thread {
              id
              isResolved
            }
          }
        }
        '''

        result = run_cmd([
            "gh", "api", "graphql",
            "-f", f"query={RESOLVE_MUTATION}",
            "-f", f"threadId={args.thread_id}"
        ], check=False)

        if result.returncode != 0:
            die(f"resolve failed: {result.stderr}")

        try:
            data = json.loads(result.stdout)
            errors = data.get("errors")
            if errors:
                die(f"GraphQL errors on resolve: {errors}")

            print(f"Resolved: {args.thread_id}")

        except json.JSONDecodeError:
            die(f"Invalid JSON response: {result.stdout}")


if __name__ == "__main__":
    main()