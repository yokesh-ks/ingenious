#!/usr/bin/env python3
"""Build the eligible issue pool for issue-autopilot and order it by a seed.

Fetches every open issue in the current GitHub repository with `gh api
graphql`, drops the ones that fail the mechanical eligibility rules, and
prints a JSON report whose `order` list is a seeded random permutation of
the remaining pool. The agent walks `order` and selects the first issue that
also passes the judgement checks in SKILL.md; that keeps every eligible
issue equally likely while staying reproducible for a given seed and pool.

Run it through the interpreter, isolated:

    python3 -I .agents/skills/issue-autopilot/scripts/select_issue.py [flags]

Flags:
    --seed N              reuse a seed (default: a fresh random one, printed)
    --label NAME          keep only issues with this label (repeatable; all must match)
    --issue-type NAME     keep only issues of this GitHub issue type (case-insensitive);
                          an issue with no type matches a label of that name
    --exclude-label NAME  add a label to the exclusion list (repeatable)
    --exclude N           exclude an issue number, e.g. from history (repeatable)
    --status NAME         keep only issues whose project Status is NAME (e.g. Todo);
                          needs the `read:project` token scope
    --include-assigned    do not exclude assigned issues
    --include-epics       do not exclude epics

Exit codes: 0 report printed (the pool may be empty), 2 usage or GitHub error.
Nothing is written to disk and nothing on GitHub is changed.
"""

import argparse
import datetime
import hashlib
import json
import re
import secrets
import subprocess
import sys

DEFAULT_EXCLUDED_LABELS = ["blocked", "needs-decision", "no-ai", "epic"]

QUERY = """
query($owner: String!, $name: String!, $endCursor: String) {
  repository(owner: $owner, name: $name) {
    issues(states: OPEN, first: 50, after: $endCursor,
           orderBy: {field: CREATED_AT, direction: ASC}) {
      pageInfo { hasNextPage endCursor }
      nodes {
        number title url body createdAt
        issueType { name }
        labels(first: 50) { nodes { name } }
        assignees(first: 10) { nodes { login } }
        milestone { title }
        closedByPullRequestsReferences(first: 10, includeClosedPrs: false) {
          nodes { number state }
        }
        __PROJECT_ITEMS__
      }
    }
  }
}
"""

# Reading project fields needs the `read:project` token scope, so the board
# Status is only queried when --status asks for it.
PROJECT_ITEMS = """projectItems(first: 10) {
          nodes {
            fieldValueByName(name: "Status") {
              ... on ProjectV2ItemFieldSingleSelectValue { name }
            }
          }
        }"""

BLOCKED_BY = re.compile(r"blocked\s+by\s+#(\d+)", re.IGNORECASE)


def fail(message):
    print(f"select_issue: {message}", file=sys.stderr)
    sys.exit(2)


def run(cmd):
    result = subprocess.run(cmd, capture_output=True, text=True)
    if result.returncode != 0:
        fail(f"{' '.join(cmd[:3])} failed: {result.stderr.strip()}")
    return result.stdout


def current_repo():
    out = run(["gh", "repo", "view", "--json", "owner,name"])
    data = json.loads(out)
    return data["owner"]["login"], data["name"]


def fetch_issues(owner, name, with_status):
    query = QUERY.replace("__PROJECT_ITEMS__", PROJECT_ITEMS if with_status else "")
    out = run([
        "gh", "api", "graphql", "--paginate", "--slurp",
        "-f", f"query={query}", "-F", f"owner={owner}", "-F", f"name={name}",
    ])
    pages = json.loads(out)
    issues = []
    for page in pages:
        if page.get("errors"):
            fail(f"GraphQL error: {page['errors']}")
        issues.extend(page["data"]["repository"]["issues"]["nodes"])
    return issues


def order_key(seed, number):
    return hashlib.sha256(f"{seed}:{number}".encode()).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--seed", type=int)
    p.add_argument("--label", action="append", default=[])
    p.add_argument("--issue-type")
    p.add_argument("--exclude-label", action="append", default=[])
    p.add_argument("--exclude", action="append", type=int, default=[])
    p.add_argument("--status")
    p.add_argument("--include-assigned", action="store_true")
    p.add_argument("--include-epics", action="store_true")
    args = p.parse_args()

    seed = args.seed if args.seed is not None else secrets.randbelow(2**31)
    owner, name = current_repo()
    issues = fetch_issues(owner, name, bool(args.status))
    open_numbers = {i["number"] for i in issues}

    excluded_labels = {l.lower() for l in DEFAULT_EXCLUDED_LABELS + args.exclude_label}
    if args.include_epics:
        excluded_labels.discard("epic")
    wanted_labels = {l.lower() for l in args.label}

    pool, excluded = [], []
    for issue in issues:
        labels = {l["name"].lower() for l in issue["labels"]["nodes"]}
        itype = (issue.get("issueType") or {}).get("name")
        statuses = [
            (n.get("fieldValueByName") or {}).get("name")
            for n in (issue.get("projectItems") or {}).get("nodes", [])
        ]
        open_prs = [
            pr["number"] for pr in issue["closedByPullRequestsReferences"]["nodes"]
            if pr["state"] == "OPEN"
        ]
        blockers = sorted(
            int(n) for n in BLOCKED_BY.findall(issue.get("body") or "")
            if int(n) in open_numbers
        )

        reason = None
        if issue["number"] in args.exclude:
            reason = "excluded by caller (history)"
        elif labels & excluded_labels:
            reason = f"excluded label: {', '.join(sorted(labels & excluded_labels))}"
        elif not args.include_epics and itype and itype.lower() == "epic":
            reason = "issue type is Epic"
        elif wanted_labels - labels:
            reason = f"missing label: {', '.join(sorted(wanted_labels - labels))}"
        elif args.issue_type and not (
            # Repositories without GitHub issue types often mark type with a
            # label (story, bug, chore), so an unset type falls back to labels.
            (itype or "").lower() == args.issue_type.lower()
            or (not itype and args.issue_type.lower() in labels)
        ):
            reason = f"issue type is {itype or 'unset'}"
        elif issue["assignees"]["nodes"] and not args.include_assigned:
            who = ", ".join(a["login"] for a in issue["assignees"]["nodes"])
            reason = f"assigned to {who}"
        elif open_prs:
            reason = f"open linked PR: {', '.join(f'#{n}' for n in open_prs)}"
        elif blockers:
            reason = f"blocked by open {', '.join(f'#{n}' for n in blockers)}"
        elif args.status and args.status.lower() not in {
            (s or "").lower() for s in statuses
        }:
            reason = f"project status is {', '.join(s or 'unset' for s in statuses) or 'not on a board'}"

        if reason:
            excluded.append({"number": issue["number"], "reason": reason})
            continue
        pool.append({
            "number": issue["number"],
            "title": issue["title"],
            "url": issue["url"],
            "issue_type": itype,
            "labels": sorted(l["name"] for l in issue["labels"]["nodes"]),
            "milestone": (issue.get("milestone") or {}).get("title"),
        })

    pool.sort(key=lambda i: order_key(seed, i["number"]))
    report = {
        "repository": f"{owner}/{name}",
        "seed": seed,
        "generated_at": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "open_issues": len(issues),
        "pool_size": len(pool),
        "filters": {
            "excluded_labels": sorted(excluded_labels),
            "labels": sorted(wanted_labels),
            "issue_type": args.issue_type,
            "status": args.status,
            "include_assigned": args.include_assigned,
            "include_epics": args.include_epics,
            "excluded_numbers": sorted(args.exclude),
        },
        "order": pool,
        "excluded": sorted(excluded, key=lambda e: e["number"]),
    }
    json.dump(report, sys.stdout, indent=2)
    print()


if __name__ == "__main__":
    main()
