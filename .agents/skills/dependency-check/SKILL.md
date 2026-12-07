---
name: dependency-check
description: Use when you want to detect file-level conflicts between parallel in-progress branches before work starts or before a merge — computes changed-file sets per branch, reports overlapping files and conflicting branch pairs, flags hot files, recommends a landing order, and outputs a machine-readable summary suitable for use inside auto-ship. Also use for the dependency-drift-check scheduled run across all open PRs.
license: MIT
compatibility: Requires the GitHub CLI (gh) and git.

---

# dependency-check

Detect file-level conflicts between parallel branches before work starts
or before a merge. Computes the changed-file set for each branch, reports
overlaps, flags shared hot files, and recommends an execution order that
minimises conflict surface.

**Core rule:** this skill only reads — it never writes to any branch or
index. All findings are advisory; the agent or maintainer decides how to
act on them.

## When not to use it

- Branches are purely sequential (one depends on the other) — no overlap
  is possible by definition.
- Only one branch is in progress — nothing to compare.
- You need a full merge-conflict preview (line-level) — run
  `git merge --no-commit --no-ff <branch>` on a throwaway checkout
  instead.

## Invoking

```
/dependency-check [--base <base-ref>] [--epic <epic-number>] [<branch> ...]
```

| Option | Meaning |
| --- | --- |
| `--base <ref>` | Ref to diff each branch against (default: `origin/main`) |
| `--epic <n>` | Auto-discover all In Progress branches for Epic #n (see step 2b) |
| `<branch> ...` | Explicit list of branches to compare |

At least one of `--epic` or one or more branch names is required.

## Workflow

### 1. Resolve the base ref

```bash
BASE="${BASE:-origin/main}"
git fetch origin --quiet
```

If `--base` is given, use that value. Otherwise use `origin/main`.
Confirm the ref exists:

```bash
git rev-parse --verify "$BASE" > /dev/null 2>&1 || {
  echo "Base ref '$BASE' not found." >&2; exit 1
}
```

### 2. Collect branches

**2a — Explicit list:** use the branch names given on the command line.
Confirm each exists:

```bash
git rev-parse --verify "origin/$BRANCH" > /dev/null 2>&1 \
  || git rev-parse --verify "$BRANCH" > /dev/null 2>&1
```

**2b — Epic discovery (`--epic <n>`):** find all open In Progress issues
that are sub-issues of the epic, then map each to its branch by scanning
open PRs:

```bash
R=yokesh-ks/ingenious
# Get open sub-issues of the epic
gh issue list --repo "$R" --state open \
  --json number,title,assignees,labels \
  --jq "[.[] | select(.labels[].name == \"story\")]"

# For each sub-issue, find its open PR branch
gh pr list --repo "$R" --state open --json number,headRefName,body \
  --jq ".[] | select(.body | test(\"(Closes|Fixes|Refs) #<sub>\")) | .headRefName"
```

Collect all discovered branch names. If none are found, report and exit.

### 3. Compute changed-file sets

For each branch, compute the set of files it changes relative to the base:

```bash
git diff --name-only "$BASE"..."$BRANCH"
```

Store as `FILES[branch]` — an array of paths.

Print per-branch summary:

```
Branch feat/slug-318 (12 files)
  apps/web/src/features/session/components/SessionView.tsx
  apps/web/src/features/session/hooks/useSession.ts
  ...
```

### 4. Detect overlaps

Compare every pair of branches. For each pair `(A, B)`:

```bash
OVERLAP=$(comm -12 <(printf '%s\n' "${FILES[A]}" | sort) \
                    <(printf '%s\n' "${FILES[B]}" | sort))
```

If `OVERLAP` is non-empty, record the pair and the overlapping files.

### 5. Flag hot files

Check each changed file against the hot-file list:

```
AGENTS.md
docs/PRD.md
apps/web/src/api/types.ts
.claude/settings.json
server/crates/api-types/src/lib.rs
```

If any branch touches a hot file, mark it `⚠️ hot` in the report.

### 6. Recommend execution order

Build a dependency graph from the overlaps: a branch that changes a file
*first* (fewest upstream dependencies) should land first.

**Algorithm:**
1. Build an adjacency list: for each overlapping pair `(A, B)`, add an
   edge `A → B` if `A` has fewer total changed files (less likely to cause
   conflicts when landing first). If equal, use alphabetical order.
2. Topological sort (Kahn's algorithm) to produce a landing order.
3. If the graph has a cycle (mutual overlap), mark both branches
   `⚠️ conflict-cycle` and recommend manual resolution before proceeding.

### 7. Print the report

```
══════════════════════════════════════════════════
dependency-check — <timestamp>
Base: origin/main  Branches: <n>
══════════════════════════════════════════════════

Branch overview
  feat/slug-318   12 files  (no hot files)
  feat/slug-319    8 files  ⚠️ hot: AGENTS.md
  feat/slug-320   21 files  ⚠️ hot: apps/web/src/api/types.ts, AGENTS.md

Overlaps
  feat/slug-318 ✗ feat/slug-320  — 3 files
    apps/web/src/features/session/hooks/useSession.ts
    apps/web/src/api/types.ts
    AGENTS.md
  feat/slug-319 ✗ feat/slug-320  — 1 file
    AGENTS.md
  feat/slug-318 ✗ feat/slug-319  — 0 files  ✅ clean

Recommended landing order
  1. feat/slug-318  (least overlap surface)
  2. feat/slug-319  (clean against #318)
  3. feat/slug-320  (depends on both)

══════════════════════════════════════════════════
```

If no overlaps are found:

```
══════════════════════════════════════════════════
dependency-check — <timestamp>
Base: origin/main  Branches: <n>
No file-level overlaps detected. All branches are safe to run in parallel.
══════════════════════════════════════════════════
```

### 8. Machine-readable output

When called with `--json`, print a JSON object to stdout (in addition to
the human report on stderr):

```json
{
  "base": "origin/main",
  "branches": ["feat/slug-318", "feat/slug-319", "feat/slug-320"],
  "overlaps": [
    {
      "pair": ["feat/slug-318", "feat/slug-320"],
      "files": [
        "apps/web/src/features/session/hooks/useSession.ts",
        "apps/web/src/api/types.ts",
        "AGENTS.md"
      ],
      "hot": true
    }
  ],
  "hot_files_touched": {
    "feat/slug-319": ["AGENTS.md"],
    "feat/slug-320": ["apps/web/src/api/types.ts", "AGENTS.md"]
  },
  "recommended_order": ["feat/slug-318", "feat/slug-319", "feat/slug-320"],
  "cycle": false
}
```

`auto-ship` uses this JSON output to decide whether to run branches
in parallel or force sequential ordering.

## Integration with auto-ship

`auto-ship` calls `dependency-check --epic <n> --json` at step E3
(classify stories). The JSON output's `recommended_order` and `overlaps`
fields replace the simpler parallel/sequential heuristic when branch
information is available.

## Edge cases

| Situation | Action |
| --- | --- |
| Branch does not exist | Skip it; warn in the report |
| All branches are clean against each other | Report "safe to run in parallel" |
| Cycle in overlap graph | Mark cycle members `⚠️ conflict-cycle`; recommend manual sequencing |
| `--epic` finds no In Progress branches | Report "no branches found" and exit 0 |
| Hot file touched by every branch | Warn once; list all branches; recommend landing sequentially |

## Outputs

- Human-readable overlap report printed to stdout.
- JSON summary to stdout when `--json` is passed (machine-readable for
  `auto-ship`).
- Exit 0 when complete (overlaps are advisory, not errors).
- Exit 1 only on bad inputs (unknown branch, missing base ref).

## Provenance

Adapted from the `workspace-setup` branch-analysis pattern in
https://github.com/obra/superpowers, MIT License, Copyright (c) 2024
obra. See `LICENSE`. Ingenious added the overlap-detection algorithm, hot-file
flagging, topological landing-order recommendation, and the JSON output
format for `auto-ship` integration; the git diff invocation and fetch
pattern follow the original.
