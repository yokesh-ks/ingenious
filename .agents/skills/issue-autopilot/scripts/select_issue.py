#!/usr/bin/env python3
"""Build the eligible issue pool for issue-autopilot and order it by seed.

Fetches every open issue in the current GitHub repository via REST, drops
the ones that fail the mechanical eligibility rules, and prints a JSON
report whose ``order`` list is ordered by age (oldest first), with a seeded
shuffle.

The agent walks ``order`` and selects the first issue that also passes
the judgement checks in SKILL.md; that keeps every eligible issue equally likely while staying reproducible for a given
seed and pool.

Run it through the interpreter, isolated::

    python3 -I .agents/skills/issue-autopilot/scripts/select_issue.py [flags]

Flags:
    --seed N              reuse a seed (default: a fresh random one, printed)
    --label NAME          keep only issues with this label (repeatable; all must match)
    --issue-type NAME     keep only issues of this GitHub issue type (case-insensitive);
                          an issue with no type matches a label of that name
    --exclude-label NAME  add a label to the exclusion list (repeatable)
    --exclude N           exclude an issue number, e.g. from history (repeatable)
    --status NAME         keep only issues whose project Status is NAME
                          (default: Todo). Attempts GraphQL; if unavailable,
                          skips the filter with a structured log warning.
    --include-assigned    do not exclude assigned issues
    --include-epics       do not exclude epics

Exit codes: 0 report printed (the pool may be empty), 2 usage or GitHub error.
Nothing is written to disk and nothing on GitHub is changed.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import re
import secrets
import subprocess
import sys
from typing import Any, Dict, List, Optional, Tuple

DEFAULT_EXCLUDED_LABELS = ["blocked", "needs-decision", "no-ai", "epic"]
DEFAULT_STATUS = "Todo"






HOT_FILES = ["AGENTS.md", "docs/PRD.md", "apps/web/src/api/types.ts"]

BLOCKED_BY = re.compile(r"blocked\s+by\s+#(\d+)", re.IGNORECASE)
CLOSES_RE = re.compile(r"(?:closes|fixes|resolves)\s+#(\d+)", re.IGNORECASE)

# GraphQL used only as a best-effort source for Status and Priority project fields.
STATUS_QUERY = """
query($owner: String!, $name: String!, $endCursor: String) {
  repository(owner: $owner, name: $name) {
    issues(states: OPEN, first: 50, after: $endCursor) {
      pageInfo { hasNextPage endCursor }
      nodes {
        number
        createdAt
        projectItems(first: 10) {
          nodes {
            status: fieldValueByName(name: "Status") {
              ... on ProjectV2ItemFieldSingleSelectValue { name }
            }
          }
        }
      }
    }
  }
}
"""

# In-memory cache for GitHub API responses within a single run.
_api_cache: Dict[str, str] = {}


def log(message: str, level: str = "INFO", **fields: Any) -> None:
    """Emit a structured JSON Lines log entry to stderr.

    Keeps stdout free for the machine-readable JSON report.
    """
    entry: Dict[str, Any] = {
        "time": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "level": level,
        "message": message,
    }
    entry.update(fields)
    print(json.dumps(entry), file=sys.stderr)


def fail(message: str) -> None:
    print(f"select_issue: {message}", file=sys.stderr)
    sys.exit(2)


def run(cmd: List[str], check: bool = True) -> subprocess.CompletedProcess:
    cache_key = " ".join(cmd)
    if cache_key in _api_cache:
        cached = _api_cache[cache_key]
        result = subprocess.CompletedProcess(cmd, 0, cached, "")
        log("api.cache_hit", level="DEBUG", cmd=cache_key[:120])
        return result
    result = subprocess.run(cmd, capture_output=True, text=True)
    if result.returncode == 0:
        _api_cache[cache_key] = result.stdout
    if check and result.returncode != 0:
        fail(f"{' '.join(cmd[:3])} failed: {result.stderr.strip()}")
    return result


def current_repo() -> Tuple[str, str]:
    """Return (owner, name) via REST — no GraphQL needed."""
    result = run(["gh", "api", "/repos/:owner/:repo"])
    data = json.loads(result.stdout)
    return data["owner"]["login"], data["name"]


def fetch_issues_rest(owner: str, name: str) -> List[Dict[str, Any]]:
    """Fetch all open issues via REST. Returns a list of normalised dicts."""
    result = run([
        "gh", "api", "--paginate",
        f"repos/{owner}/{name}/issues",
        "-X", "GET",
        "-F", "state=open",
        "-F", "per_page=100",
    ])
    raw = json.loads(result.stdout)
    issues: List[Dict[str, Any]] = []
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
            "priority": None,
            "status": None,
        })
    return issues


def fetch_pr_issue_refs(owner: str, name: str) -> Dict[int, List[int]]:
    """
    Return a dict mapping issue number -> list of open PR numbers that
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
    refs: Dict[int, List[int]] = {}
    for pr in prs:
        text = (pr.get("body") or "") + " " + (pr.get("title") or "")
        for m in CLOSES_RE.finditer(text):
            issue_num = int(m.group(1))
            refs.setdefault(issue_num, []).append(pr["number"])
    return refs


def fetch_status_and_priority_graphql(
    owner: str, name: str
) -> Tuple[Optional[Dict[int, List[str]]], Optional[Dict[int, Optional[str]]]]:
    """
    Attempt to read project Status and Priority for every open issue via GraphQL.
    Returns (status_map, priority_map) or (None, None) when GraphQL is
    unavailable (network block, missing token scope, etc.).
    """
    result = run([
        "gh", "api", "graphql", "--paginate", "--slurp",
        "-f", f"query={STATUS_QUERY}", "-F", f"owner={owner}", "-F", f"name={name}",
    ], check=False)
    if result.returncode != 0:
        log("graphql.unavailable", level="WARN", stderr=result.stderr.strip()[:200])
        return None, None
    try:
        pages = json.loads(result.stdout)
    except json.JSONDecodeError:
        return None, None
    status_map: Dict[int, List[str]] = {}
    priority_map: Dict[int, Optional[str]] = {}
    for page in pages:
        if page.get("errors"):
            return None, None
        for node in page["data"]["repository"]["issues"]["nodes"]:
            number = node["number"]
            items = (node.get("projectItems") or {}).get("nodes", [])
            statuses = [
                (n.get("fieldValueByName") or {}).get("name")
                for n in items
            ]
            priorities = [
                (n.get("fieldValueByName") or {}).get("name")
                for n in items
                if (n.get("fieldValueByName") or {}).get("name") in PRIORITY_WEIGHT
            ]
            status_map[number] = statuses
            priority_map[number] = priorities[0] if priorities else None
    return status_map, priority_map


def order_key(seed: int, number: int) -> str:
    return hashlib.sha256(f"{seed}:{number}".encode()).hexdigest()


def priority_rank(priority: Optional[str]) -> int:
    """Return sort rank for a priority (lower = higher priority)."""
    if priority is None:
        return UNKNOWN_PRIORITY_RANK
    return PRIORITY_WEIGHT.get(priority, UNKNOWN_PRIORITY_RANK)


def check_hot_files(issue: Dict[str, Any]) -> List[str]:
    """Return hot-file references found in the issue body."""
    body = issue.get("body") or ""
    found: List[str] = []
    for hot in HOT_FILES:
        if hot in body:
            found.append(hot)
    return found


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--seed", type=int)
    p.add_argument("--label", action="append", default=[])
    p.add_argument("--issue-type")
    p.add_argument("--exclude-label", action="append", default=[])
    p.add_argument("--exclude", action="append", type=int, default=[])
    p.add_argument("--status", default=DEFAULT_STATUS)
    p.add_argument("--include-assigned", action="store_true")
    p.add_argument("--include-epics", action="store_true")
    args = p.parse_args()

    seed = args.seed if args.seed is not None else secrets.randbelow(2 ** 31)
    log("selection.start", level="INFO", seed=seed, repo_owner="", repo_name="")

    owner, name = current_repo()
    log("selection.repo", level="INFO", owner=owner, repo=name)
    issues = fetch_issues_rest(owner, name)
    log("selection.fetched", level="INFO", open_issues=len(issues))

    # Attach open-PR references to each issue.
    pr_issue_refs = fetch_pr_issue_refs(owner, name)
    for issue in issues:
        prs = pr_issue_refs.get(issue["number"], [])
        issue["closedByPullRequestsReferences"]["nodes"] = [
            {"number": pr_num, "state": "OPEN"} for pr_num in prs
        ]

    # Fetch project Status and Priority via GraphQL (best-effort).
    status_map: Optional[Dict[int, List[str]]] = None
    priority_map: Optional[Dict[int, Optional[str]]] = None
    graphql_warnings: List[str] = []
    if args.status:
        status_map, priority_map = fetch_status_and_priority_graphql(owner, name)
        if status_map is None:
            graphql_warnings.append(
                f"--status {args.status!r} requested but GraphQL is unavailable; "
                "status filter skipped — apply the board rule manually per SKILL.md §2"
            )
            log("graphql.status_filter_skipped", level="WARN", status=args.status)

    open_numbers = {i["number"] for i in issues}
    excluded_labels = {l.lower() for l in DEFAULT_EXCLUDED_LABELS + args.exclude_label}
    if args.include_epics:
        excluded_labels.discard("epic")
    wanted_labels = {l.lower() for l in args.label}

    pool: List[Dict[str, Any]] = []
    excluded: List[Dict[str, Any]] = []
    for issue in issues:
        labels = {l["name"].lower() for l in issue["labels"]["nodes"]}
        itype = None  # issueType not available via REST; falls back to labels

        statuses: List[str] = status_map.get(issue["number"], []) if status_map else []
        priority: Optional[str] = priority_map.get(issue["number"]) if priority_map else None
        issue["priority"] = priority
        issue["status"] = statuses[0] if statuses else None

        open_prs = [
            pr["number"] for pr in issue["closedByPullRequestsReferences"]["nodes"]
            if pr["state"] == "OPEN"
        ]
        blockers = sorted(
            int(n) for n in BLOCKED_BY.findall(issue.get("body") or "")
            if int(n) in open_numbers
        )

        reason: Optional[str] = None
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

        # Hot-file guardrail: warn if the issue references protected files.
        hot = check_hot_files(issue)
        if hot:
            log("selection.hot_file_reference", level="WARN",
                issue=issue["number"], title=issue["title"], hot_files=hot)

        pool.append({
            "number": issue["number"],
            "title": issue["title"],
            "url": issue["url"],
            "issue_type": itype,
            "priority": priority,
            "status": issue["status"],
            "labels": sorted(l["name"] for l in issue["labels"]["nodes"]),
            "milestone": (issue["milestone"] or {}).get("title") if issue.get("milestone") else None,
            "createdAt": issue.get("createdAt", ""),
        })

    # Priority-aware ordering: P0 > P1 > P2, then age (oldest first),
    # seeded shuffle within each priority bucket.
    buckets: Dict[int, List[Dict[str, Any]]] = {0: [], 1: [], 2: [], UNKNOWN_PRIORITY_RANK: []}
    for issue in pool:
        rank = priority_rank(issue.get("priority"))
        buckets.setdefault(rank, []).append(issue)

    ordered_pool: List[Dict[str, Any]] = []
    for rank in sorted(buckets):
        bucket = buckets[rank]
        # Sort by age (oldest first) within the bucket.
        bucket.sort(key=lambda i: i.get("createdAt", ""))
        # Seeded shuffle within the bucket for reproducibility.
        bucket.sort(key=lambda i: order_key(seed, i["number"]))
        ordered_pool.extend(bucket)

    report: Dict[str, Any] = {
        "repository": f"{owner}/{name}",
        "seed": seed,
        "generated_at": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "open_issues": len(issues),
        "pool_size": len(ordered_pool),
        "filters": {
            "excluded_labels": sorted(excluded_labels),
            "labels": sorted(wanted_labels),
            "issue_type": args.issue_type,
            "status": args.status,
            "include_assigned": args.include_assigned,
            "include_epics": args.include_epics,
            "excluded_numbers": sorted(args.exclude),
        },
        "order": ordered_pool,
        "excluded": sorted(excluded, key=lambda e: e["number"]),
    }
    if graphql_warnings:
        report["warnings"] = graphql_warnings
    log("selection.complete", level="INFO", pool_size=len(ordered_pool),
        excluded_count=len(excluded))
    json.dump(report, sys.stdout, indent=2)
    print()


if __name__ == "__main__":
    main()