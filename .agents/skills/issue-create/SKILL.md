---
name: issue-create
description: Use when an agent needs to create a GitHub issue (Epic, Story, Bug, or Chore) with correct type, fields, sub-issue link, and project board status. Every skill that currently calls `gh issue create` directly will invoke this skill instead.
license: Apache-2.0
compatibility: Requires the GitHub CLI (gh), git and Python 3.
---

# Issue create

Single entry point for all agent-driven GitHub issue creation. Ensures
every issue is created with the correct type, body structure, labels,
Priority/Size project fields, sub-issue link, and board status.

## When not to use it

- Editing or closing an existing issue (use `gh issue edit` / `gh issue close` directly).
- Creating a pull request.

## Inputs

| Input | Values | Required |
|---|---|---|
| `type` | `Epic` \| `Story` \| `Bug` \| `Chore` | Yes |
| `title` | String — must pass title validation below | Yes |
| `body` | Markdown string with the correct template headings | Yes |
| `parent` | Issue number of the parent epic | No (stories only) |
| `area` | One or more of `area:agent`, `area:web-ui`, `area:board`, `area:server`, `area:launcher`, `area:skills`, `area:process`, `area:docs` | Yes |
| `priority` | `Critical` \| `High` \| `Low` (maps to P0/P1/P2) | Stories and bugs |
| `size` | `XS` \| `S` \| `M` \| `L` | Stories |
| `milestone` | GitHub milestone title | Epics only |

## Workflow

### 1. Validate the title

The title must match one of:
- `[#N]: <subject>` where N is a known issue number (preferred)
- `type(scope)?: <subject>` where type is `feat`, `fix`, `docs`, `chore`, `refactor`, `test`, `build`, `ci`, `perf` or `revert`

Subject cap: 72 characters. No trailing period. If validation fails, stop
and return the error — do not create the issue.

### 2. Assemble the body

Use the headings from the matching template. Each template field's `label`
becomes a `### <label>` heading, in order:

**Epic:** `### Outcome`, `### PRD references`, `### Milestone`,
`### Boundaries`, `### Done when`, `### Dependencies`, `### Refined`,
`### Open questions`, `### Suggested area`

**Story:** `### Epic`, `### Outcome`, `### Acceptance criteria`,
`### PRD references`, `### Size`, `### Priority`, `### Dependencies`,
`### Likely areas`, `### How to verify`, `### Next step`, `### Suggested area`

**Bug:** `### What happened`, `### What was expected`,
`### Steps to reproduce`, `### Version or commit`, `### OS`, `### Browser`,
`### Logs or screenshots`, `### Severity`, `### Regression test idea`,
`### Suggested area`

**Chore:** `### What and why`, `### Done when`, `### Suggested area`

### 3. Write body to a temp file

```bash
BODY_FILE=$(mktemp /tmp/issue-body-XXXXXX.md)
cat > "$BODY_FILE" << 'BODY'
<assembled body>
BODY
```

### 4. Create the issue

```bash
R=yokesh-ks/ingenious

gh issue create \
  --repo "$R" \
  --type "<type>" \
  --title "<title>" \
  --label "<type-label>,<area-label(s)>" \
  --body-file "$BODY_FILE" \
  [--milestone "<milestone>"] \
  --format json --jq .number
```

Capture the returned issue number as `ISSUE_NUM`.

Type → label mapping: Epic → `epic`, Story → `story`, Bug → `bug`,
Chore → `chore`.

Priority and Size are Issue Fields on the project board — do not apply them
as labels. Set them in step 6 via `gh project item-edit`.

### 5. Link as sub-issue (stories only)

If `parent` is given:

```bash
gh issue edit "$ISSUE_NUM" --repo "$R" --parent <parent>
```

### 6. Add to project board and set fields

```bash
P=PVT_kwHOBAdtHM4BpdXc

# Add to project (idempotent)
item=$(gh project item-add 34 --owner yokesh-ks \
  --url "https://github.com/$R/issues/$ISSUE_NUM" \
  --format json --jq .id)

# Status → Backlog (auto-set by workflow, but set explicitly for safety)
gh project item-edit --project-id $P --id "$item" \
  --field-id PVTSSF_lAHOBAdtHM4BpdXczhn47Y8 \
  --single-select-option-id fdb23e39
```

Set Priority field (stories and bugs). Option ids are listed below; they are
specific to project 34 and documented in `docs/process/project-board.md`.

| Input | P-label | Board option |
|---|---|---|
| `Critical` | `P0` | P0 |
| `High` | `P1` | P1 |
| `Low` | `P2` | P2 |

Set Size field (stories only):

| Size | Option id |
|---|---|
| XS | `58c8132b` |
| S  | `ecae9bfa` |
| M  | `42f7c129` |
| L  | `0b773a21` |

```bash
gh project item-edit --project-id $P --id "$item" \
  --field-id PVTSSF_lAHOBAdtHM4BpdXczhn6_0o \
  --single-select-option-id <size-option-id>
```

### 7. Return

Output the issue number and URL so the calling skill can use them:

```
Created: #<ISSUE_NUM> https://github.com/yokesh-ks/ingenious/issues/<ISSUE_NUM>
```

Clean up: `rm -f "$BODY_FILE"`

## Automation

Agents that can run shell scripts may invoke
[scripts/issue_create.py](scripts/issue_create.py) directly instead of
following the manual steps above. It accepts the same inputs as CLI flags
(`--type`, `--title`, `--body`, `--parent`, `--area`, `--priority`,
`--effort`, `--milestone`) and handles validation, temp file, project
field updates and cleanup internally.

## References

- [scripts/issue_create.py](scripts/issue_create.py)
- Issue templates: `.github/ISSUE_TEMPLATE/`
- Project board fields and ids: `docs/process/project-board.md`
- Label definitions: `.github/labels.json`
- Commit/title convention: `AGENTS.md` § Conventions
