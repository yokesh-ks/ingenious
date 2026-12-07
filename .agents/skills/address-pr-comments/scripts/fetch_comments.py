#!/usr/bin/env python3
"""
Fetch all conversation comments, reviews and inline review threads for the
current branch's open PR. Outputs a single JSON object.

Usage: fetch_comments.py
"""

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any, Dict, List, Optional


def run_cmd(cmd: list, check: bool = True, capture: bool = True) -> subprocess.CompletedProcess:
    """Run a command and return the result."""
    result = subprocess.run(cmd, capture_output=capture, text=True, check=check)
    return result


def die(msg: str) -> None:
    """Print error and exit."""
    print(f"error: {msg}", file=sys.stderr)
    sys.exit(1)


def paginate(query_tpl: str, jq_path: str, out_file: Path, max_pages: int = 50) -> None:
    """Run a paginated GraphQL query.

    jq_path: dot-separated path ending in 'nodes' (e.g. '.data.node.comments.nodes').
    The connection's sibling 'pageInfo' is read from the parent automatically.
    """
    cursor: Optional[str] = None
    has_next = True
    page = 0

    out_file.write_text("[]")

    path_parts = [p for p in jq_path.split(".") if p]

    while has_next:
        after = "null" if cursor is None else f'"{cursor}"'
        query = query_tpl.replace("$CURSOR", after)

        result = run_cmd(["gh", "api", "graphql", "-f", f"query={query}"], check=False)
        if result.returncode != 0:
            die(f"GraphQL request failed: {result.stderr}")

        try:
            data = json.loads(result.stdout)
            errors = data.get("errors")
            if errors:
                die(f"GraphQL errors: {errors}")
        except json.JSONDecodeError:
            die(f"Invalid JSON response: {result.stdout}")

        # Traverse to the connection (all parts before the final 'nodes').
        connection = data
        for part in path_parts:
            if part == "nodes":
                break
            connection = connection.get(part, {})

        nodes = connection.get("nodes", [])

        existing = json.loads(out_file.read_text())
        existing.extend(nodes)
        out_file.write_text(json.dumps(existing))

        page_info = connection.get("pageInfo", {})
        has_next = page_info.get("hasNextPage", False)
        cursor = page_info.get("endCursor")  # None when JSON null
        page += 1

        if page > max_pages:
            die(f"pagination safety limit reached (>{max_pages} pages) for {jq_path}")


def main():
    parser = argparse.ArgumentParser(description="Fetch PR comments and reviews")
    args = parser.parse_args()

    # Check gh authentication
    result = run_cmd(["gh", "auth", "status"], check=False, capture=True)
    if result.returncode != 0:
        die("gh is not authenticated.  Run: gh auth login")

    # Get PR info
    result = run_cmd([
        "gh", "pr", "view",
        "--json", "number,url,id,headRefName,baseRefName"
    ], check=False)
    if result.returncode != 0:
        die("no open PR for this branch.  Push and open one first.")

    pr_data = json.loads(result.stdout.strip())
    pr_number = pr_data["number"]
    pr_url = pr_data["url"]
    pr_node_id = pr_data["id"]
    head_ref = pr_data["headRefName"]
    base_ref = pr_data["baseRefName"]

    with tempfile.TemporaryDirectory() as tmpdir:
        tmpdir_path = Path(tmpdir)

        # --- conversation comments ---
        CONVO_QUERY = f'''query {{
  node(id: "{pr_node_id}") {{
    ... on PullRequest {{
      comments(first: 100, after: $CURSOR) {{
        pageInfo {{ hasNextPage endCursor }}
        nodes {{
          id
          author {{ login }}
          body
          createdAt
          url
        }}
      }}
    }}
  }}
}}'''

        paginate(CONVO_QUERY, ".data.node.comments.nodes", tmpdir_path / "convo.json")

        # --- reviews ---
        REVIEWS_QUERY = f'''query {{
  node(id: "{pr_node_id}") {{
    ... on PullRequest {{
      reviews(first: 100, after: $CURSOR) {{
        pageInfo {{ hasNextPage endCursor }}
        nodes {{
          id
          author {{ login }}
          state
          body
          createdAt
          url
        }}
      }}
    }}
  }}
}}'''

        paginate(REVIEWS_QUERY, ".data.node.reviews.nodes", tmpdir_path / "reviews.json")

        # --- review threads (with nested comments) ---
        THREADS_QUERY = f'''query {{
  node(id: "{pr_node_id}") {{
    ... on PullRequest {{
      reviewThreads(first: 100, after: $CURSOR) {{
        pageInfo {{ hasNextPage endCursor }}
        nodes {{
          id
          isResolved
          isOutdated
          path
          line
          comments(first: 100) {{
            nodes {{
              id
              author {{ login }}
              body
              createdAt
              url
            }}
          }}
        }}
      }}
    }}
  }}
}}'''

        paginate(THREADS_QUERY, ".data.node.reviewThreads.nodes", tmpdir_path / "threads.json")

        # Paginate nested comments for threads that have more than 100 comments
        threads = json.loads((tmpdir_path / "threads.json").read_text())
        for i, thread in enumerate(threads):
            thread_id = thread["id"]
            comment_count = len(thread.get("comments", {}).get("nodes", []))

            if comment_count < 100:
                continue

            THREAD_COMMENTS_QUERY = f'''query {{
  node(id: "{thread_id}") {{
    ... on PullRequestReviewThread {{
      comments(first: 100, after: $CURSOR) {{
        pageInfo {{ hasNextPage endCursor }}
        nodes {{
          id
          author {{ login }}
          body
          createdAt
          url
        }}
      }}
    }}
  }}
}}'''

            paginate(THREAD_COMMENTS_QUERY, ".data.node.comments.nodes", tmpdir_path / "thread_comments.json")
            thread_comments = json.loads((tmpdir_path / "thread_comments.json").read_text())
            threads[i]["comments"]["nodes"] = thread_comments

        # Write updated threads
        (tmpdir_path / "threads.json").write_text(json.dumps(threads))

        # --- assemble output ---
        convo = json.loads((tmpdir_path / "convo.json").read_text())
        reviews = json.loads((tmpdir_path / "reviews.json").read_text())
        threads = json.loads((tmpdir_path / "threads.json").read_text())

        output = {
            "pull_request": {
                "number": pr_number,
                "url": pr_url,
                "headRefName": head_ref,
                "baseRefName": base_ref
            },
            "conversation_comments": convo,
            "reviews": reviews,
            "review_threads": threads
        }

        print(json.dumps(output, indent=2))


if __name__ == "__main__":
    main()