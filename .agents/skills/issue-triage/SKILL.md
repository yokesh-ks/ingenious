---
name: issue-triage
description: Use when an issue needs to be classified and routed — applying Issue Type, area labels, Priority and Size project fields, and moving it to Todo when complete, or posting a comment listing what still needs human input. Also use to sweep all untriaged open issues ("triage the backlog", the triage-sweep scheduled run). Invoked by the triage-sweep scheduled agent or the maintainer directly.
license: Apache-2.0
compatibility: Requires the GitHub CLI (gh) and Python 3.
---

# Issue triage

Classify and route an incoming issue: infer its type and area, set project
fields, advance the board status, and post a triage comment recording
everything that was set and what still needs a human.

## When not to use it

- Creating a new issue (use `issue-create`).
- An issue is already triaged (has type, area label, Priority field set,
  and status is Todo or beyond).

## Inputs

| Input | Values | Required |
|---|---|---|
| `issue` | Issue number to triage | Yes |
| `dry-run` | `true` — print what would be done without writing | No |

## Workflow

### 1. Read the issue

```bash
R=yokesh-ks/ingenious
gh issue view <issue> --repo "$R" --json number,title,body,labels,issueType
```

Capture: `TITLE`, `BODY`, `CURRENT_LABELS`, `CURRENT_TYPE`.

### 2. Infer Issue Type

Match on headings present in the body:

| Headings present | Type |
|---|---|
| `### What happened` + `### Steps to reproduce` | Bug |
| `### Outcome` + `### Boundaries` + `### Refined` | Epic |
| `### Outcome` + `### Acceptance criteria` + `### How to verify` | Story |
| `### What and why` (and no above match) | Chore |

If `CURRENT_TYPE` is already set and matches the inferred type, skip step 3.
If the body has no recognisable headings, record **type: unresolved** and
skip step 3 — this is a gap item for the triage comment.

### 3. Apply Issue Type

```bash
gh issue edit <issue> --repo "$R" --type "<inferred-type>"
```

### 4. Infer area labels

Scan `TITLE` and `BODY` for signals. Apply every area that matches; at
least one is required.

| Area label | Signals |
|---|---|
| `area:web-ui` | `apps/web/`, React, TypeScript, Vite, Tailwind, Shadcn, SPA, component, page, route |
| `area:server` | `server/`, `crates/`, Rust, Cargo, API endpoint, database, migration |
| `area:agent` | agent, harness, Claude Code, Cursor, Cline, skill invocation, session |
| `area:skills` | `.agents/skills/`, skill, SOP, `SKILL.md` |
| `area:process` | `.github/`, CI, workflow, hook, branch protection, label, process |
| `area:docs` | `docs/`, PRD, README, `AGENTS.md`, decision record, ADR |
| `area:board` | board, project board, status, milestone, project field |
| `area:launcher` | `npx`, npm package, launcher, `ingenious exec`, distribution |

Skip areas already in `CURRENT_LABELS`.

```bash
gh issue edit <issue> --repo "$R" --add-label "<area-label>"
# repeat for each inferred area
```

### 5. Set Priority field

Scan title and body for the strongest signal:

| Signal | Priority |
|---|---|
| `P0`, `Critical`, `severity: Critical`, `data loss`, `security`, `unusable` | P0 |
| `P1`, `High`, `severity: Major`, `feature is broken` | P1 |
| `P2`, `Low`, `Minor`, `cosmetic`, `nice to have` | P2 |
| Priority dropdown value present in body (`### Priority` heading) | Use that value |

If no signal is found, record **priority: unresolved** as a gap item.

Priority is an Issue Field only — do not apply P0/P1/P2 as labels.

```bash
# Get item id on project board
P=PVT_kwHOBAdtHM4BpdXc
item=$(gh project item-list 34 --owner yokesh-ks --format json --limit 500 \
  --jq ".items[] | select(.content.number==<issue>) | .id")

# Set Priority field
gh project item-edit --project-id $P --id "$item" \
  --field-id PVTSSF_lAHOBAdtHM4BpdXczhn6_y8 \
  --single-select-option-id <option-id>
```

| Priority | Option id |
|---|---|
| P0 | `d08c3f9a` |
| P1 | `75517596` |
| P2 | `2b0747d7` |

### 6. Set Size field (stories only)

Scan the `### Size` heading in the body for `XS`, `S`, `M`, or `L`.
If absent, infer from scope:

- One function or config change → XS
- One component or endpoint → S
- One feature slice through 3–5 files → M
- Touches more than 5 files or multiple systems → L (flag for splitting)

Size is an Issue Field only — do not apply `size:*` as a label.

```bash
gh project item-edit --project-id $P --id "$item" \
  --field-id PVTSSF_lAHOBAdtHM4BpdXczhn6_0o \
  --single-select-option-id <option-id>
```

| Size | Option id |
|---|---|
| XS | `58c8132b` |
| S  | `ecae9bfa` |
| M  | `42f7c129` |
| L  | `0b773a21` |

### 7. Advance board status

Collect gap items (unresolved type, priority, or missing required template
sections). If there are **no gaps**, advance to **Todo**:

```bash
gh project item-edit --project-id $P --id "$item" \
  --field-id PVTSSF_lAHOBAdtHM4BpdXczhn47Y8 \
  --single-select-option-id f75ad846
```

If there are gaps, leave the status at **Backlog**.

### 8. Post triage comment

Always post a comment, even in dry-run (prefix with `[dry-run]`):

```
### Triage summary

**Type:** <type or ⚠️ unresolved>
**Area:** <labels set, comma-separated>
**Priority:** <P0/P1/P2 or ⚠️ unresolved>
**Size:** <XS/S/M/L or N/A for non-stories>
**Status:** <moved to Todo / left in Backlog>

**Set this run:** <comma-separated list of fields that were written>

**Still needs human input:**
- <gap item, one per line, or "nothing — issue is fully triaged">
```

```bash
gh issue comment <issue> --repo "$R" --body-file <temp-file>
```

## References

- Project board fields and ids: `docs/process/project-board.md`
- Issue templates: `.github/ISSUE_TEMPLATE/`
- Label definitions: `.github/labels.json`
- Issue creation: `issue-create` skill
