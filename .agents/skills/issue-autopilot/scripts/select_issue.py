#!/usr/bin/env python3
"""Build the eligible issue pool for issue-autopilot and order it by a seed.

Fetches every open issue in the current GitHub repository via REST, drops
the ones that fail the mechanical eligibility rules, and prints a JSON
report whose `order` list is a seeded random permutation of the remaining
pool. The agent walks `order` and selects the first issue that also passes
the judgement checks in SKILL.md; that keeps every eligible issue equally
likely while staying reproducible for a given seed and pool.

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
                          attempts GraphQL; if unavailable, skips the filter with a warning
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

BLOCKED_BY = re.compile(r"blocked\s+by\s+#(\d+)", re.IGNORECASE)
CLOSES_RE = re.compile(r"(?:closes|fixes|resolves)\s+#(\d+)", re.IGNORECASE)

# GraphQL used only as a best-effort fallback for --status (project board Status field).
# If GraphQL is unavailable the status filter is skipped and a warning is emitted.
STATUS_QUERY = """
query($owner: String!, $name: String!, $endCursor: String) {
  repository(owner: $owner, name: $name) {
    issues(states: OPEN, first: 50, after: $endCursor) {
      pageInfo { hasNextPage endCursor }
      nodes {
        number
        projectItems(first: 10) {
          nodes {
            fieldValueByName(name: "Status") {
              ... on ProjectV2ItemFieldSingleSelectValue { name }
            }
          }
        }
      }
    }
  }
}
"""


def fail(message):
    print(f"select_issue: {message}", file=sys.stderr)
    sys.exit(2)


def run(cmd, check=True):
    result = subprocess.run(cmd, capture_output=True, text=True)
    if check and result.returncode != 0:
        fail(f"{' '.join(cmd[:3])} failed: {result.stderr.strip()}")
    return result


def current_repo():
    """Return (owner, name) via REST — no GraphQL needed."""
    result = run(["gh", "api", "/repos/:owner/:repo"])
    data = json.loads(result.stdout)
    return data["owner"]["login"], data["name"]


def fetch_issues_rest(owner, name):
    """Fetch all open issues via REST. Returns a list of normalised dicts."""
    result = run([
        "gh", "api", "--paginate",
        f"repos/{owner}/{name}/issues",
        "-X", "GET",
        "-F", "state=open",
        "-F", "per_page=100",
    ])
    raw = json.loads(result.stdout)
    issues = []
    for issue in raw:
        # The REST issues endpoint includes pull requests; skip them.
        if "pull_request" in issue:
            continue
        issues.append({
            "number": issue["number"],
            "title": issue["title"],
            "url": issue["html_url"],
            "body": issue.get("body") or "",
            "createdAt": issue.get("created_at", ""),
            # issueType is GraphQL-only; None triggers the label fallback below.
            "issueType": None,
            "labels": {"nodes": [{"name": lbl["name"]} for lbl in issue.get("labels", [])]},
            "assignees": {"nodes": [{"login": a["login"]} for a in issue.get("assignees", [])]},
            "milestone": issue.get("milestone"),
            # Populated by fetch_pr_issue_refs below.
            "closedByPullRequestsReferences": {"nodes": []},
        })
    return issues


def fetch_pr_issue_refs(owner, name):
    """
    Return a dict mapping issue number → list of open PR numbers that
    reference the issue via Closes/Fixes/Resolves in the PR body or title.
    """
    result = run([
        "gh", "api", "--paginate",
        f"repos/{owner}/{name}/pulls",
        "-X", "GET",
        "-F", "state=open",
        "-F", "per_page=100",
    ])
    prs = json.loads(result.stdout)
    refs = {}
    for pr in prs:
        text = (pr.get("body") or "") + " " + (pr.get("title") or "")
        for m in CLOSES_RE.finditer(text):
            issue_num = int(m.group(1))
            refs.setdefault(issue_num, []).append(pr["number"])
    return refs


def fetch_status_graphql(owner, name):
    """
    Attempt to read project Status for every open issue via GraphQL.
    Returns a dict mapping issue number → list of status strings, or None
    when GraphQL is unavailable (network block, missing token scope, etc.).
    """
    result = run([
        "gh", "api", "graphql", "--paginate", "--slurp",
        "-f", f"query={STATUS_QUERY}", "-F", f"owner={owner}", "-F", f"name={name}",
    ], check=False)
    if result.returncode != 0:
        return None
    try:
        pages = json.loads(result.stdout)
    except json.JSONDecodeError:
        return None
    status_map = {}
    for page in pages:
        if page.get("errors"):
            return None
        for node in page["data"]["repository"]["issues"]["nodes"]:
            status_map[node["number"]] = [
                (n.get("fieldValueByName") or {}).get("name")
                for n in (node.get("projectItems") or {}).get("nodes", [])
            ]
    return status_map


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
    issues = fetch_issues_rest(owner, name)

    # Attach open-PR references to each issue.
    pr_issue_refs = fetch_pr_issue_refs(owner, name)
    for issue in issues:
        prs = pr_issue_refs.get(issue["number"], [])
        issue["closedByPullRequestsReferences"]["nodes"] = [
            {"number": pr_num, "state": "OPEN"} for pr_num in prs
        ]

    # Fetch project Status via GraphQL (best-effort).
    status_map = None
    warnings = []
    if args.status:
        status_map = fetch_status_graphql(owner, name)
        if status_map is None:
            warnings.append(
                f"--status {args.status!r} requested but GraphQL is unavailable; "
                "status filter skipped — apply the board rule manually per SKILL.md §2"
            )

    open_numbers = {i["number"] for i in issues}
    excluded_labels = {l.lower() for l in DEFAULT_EXCLUDED_LABELS + args.exclude_label}
    if args.include_epics:
        excluded_labels.discard("epic")
    wanted_labels = {l.lower() for l in args.label}

    pool, excluded = [], []
    for issue in issues:
        labels = {l["name"].lower() for l in issue["labels"]["nodes"]}
        itype = None  # issueType not available via REST; falls back to labels

        statuses = []
        if status_map is not None:
            statuses = status_map.get(issue["number"], [])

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
        elif wanted_labels - labels:
            reason = f"missing label: {', '.join(sorted(wanted_labels - labels))}"
        elif args.issue_type and not (
            # issueType unavailable via REST; fall back to label matching.
            args.issue_type.lower() in labels
        ):
            reason = f"issue type label '{args.issue_type}' not present"
        elif issue["assignees"]["nodes"] and not args.include_assigned:
            who = ", ".join(a["login"] for a in issue["assignees"]["nodes"])
            reason = f"assigned to {who}"
        elif open_prs:
            reason = f"open linked PR: {', '.join(f'#{n}' for n in open_prs)}"
        elif blockers:
            reason = f"blocked by open {', '.join(f'#{n}' for n in blockers)}"
        elif args.status and status_map is not None and args.status.lower() not in {
            (s or "").lower() for s in statuses
        }:
            reason = (
                f"project status is "
                f"{', '.join(s or 'unset' for s in statuses) or 'not on a board'}"
            )

        if reason:
            excluded.append({"number": issue["number"], "reason": reason})
            continue
        pool.append({
            "number": issue["number"],
            "title": issue["title"],
            "url": issue["url"],
            "issue_type": itype,
            "labels": sorted(l["name"] for l in issue["labels"]["nodes"]),
            "milestone": (issue["milestone"] or {}).get("title") if issue.get("milestone") else None,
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
    if warnings:
        report["warnings"] = warnings
    json.dump(report, sys.stdout, indent=2)
    print()


if __name__ == "__main__":
    main()
