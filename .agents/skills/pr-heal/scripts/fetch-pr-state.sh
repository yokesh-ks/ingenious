#!/usr/bin/env bash
# Fetch failing CI check-runs and unresolved review threads for a PR.
# Usage: fetch-pr-state.sh <pr_number>
# Output: JSON to stdout with keys check_runs and review_threads.
set -euo pipefail

PR="${1:?Usage: fetch-pr-state.sh <pr_number>}"

REPO=$(gh repo view --json nameWithOwner -q '.nameWithOwner')
HEAD_SHA=$(gh pr view "$PR" --json headRefOid -q '.headRefOid')

# Failing check-runs for HEAD SHA
CHECK_RUNS=$(gh api \
  "/repos/$REPO/commits/$HEAD_SHA/check-runs?per_page=100" \
  --paginate \
  -q '[.check_runs[] | select(.conclusion == "failure" or .conclusion == "timed_out") |
       {name: .name, status: .status, conclusion: .conclusion,
        log_url: .details_url, id: .id}]')

# Unresolved review threads via GraphQL
OWNER=$(echo "$REPO" | cut -d/ -f1)
NAME=$(echo "$REPO" | cut -d/ -f2)

THREADS=$(gh api graphql -f query="
query(\$owner:String!, \$name:String!, \$pr:Int!) {
  repository(owner:\$owner, name:\$name) {
    pullRequest(number:\$pr) {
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
}" \
-f owner="$OWNER" -f name="$NAME" -F pr="$PR" \
-q '[.data.repository.pullRequest.reviewThreads.nodes[]
     | select(.isResolved == false and .isOutdated == false)
     | {
         id: .id,
         body: .comments.nodes[0].body,
         path: .comments.nodes[0].path,
         line: .comments.nodes[0].line,
         reviewer: .comments.nodes[0].author.login,
         diff_hunk: .comments.nodes[0].diffHunk
       }]')

jq -n --argjson checks "$CHECK_RUNS" --argjson threads "$THREADS" \
  '{check_runs: $checks, review_threads: $threads, head_sha: $ENV.HEAD_SHA}' \
  HEAD_SHA="$HEAD_SHA"
