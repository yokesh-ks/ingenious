# Issue Standards

This document is the single reference for how issues are created and managed in
Ingenious Forge. It covers issue types, required fields, naming conventions,
labels, sub-issue rules, project board status flow, and label policy.

---

## Issue Types

Ingenious Forge uses **GitHub Issue Types** (not labels) to classify work.
Each type has a dedicated issue template in `.github/ISSUE_TEMPLATE/`.

| Type | GitHub Issue Type | Template file | When to use |
|------|-------------------|---------------|-------------|
| **Epic** | `Epic` | `epic.yml` | A large body of work that delivers one user-visible outcome, tracked as sub-issue stories. Two outcomes = two epics. A single layer ("Backend", "Database") is not an epic. |
| **Story** | `Story` | `story.yml` | One deliverable, user-visible change with at most three acceptance criteria. A vertical slice working end-to-end through every layer it touches. |
| **Bug** | `Bug` | `bug.yml` | Something that works differently from the PRD or the docs. |
| **Task** | `Task` | *(none — use chore.yml)* | Internal upkeep with no user-facing change (dependencies, tooling, cleanup). Filed through the **Chore** template. |

> **Note:** The `chore.yml` template applies the `chore` label, but the GitHub Issue Type is `Task`. This is intentional — chores are tasks, not a separate type.

---

## Required Fields per Type

### Epic
| Field | Required | Description |
|-------|----------|-------------|
| **Outcome** | ✅ | One or two sentences on what a user/developer can do when done, in PRD's words. |
| **PRD references** | ✅ | Every capability traces to a PRD section (Principle I). |
| **Milestone** | ✅ | The PRD §9 phase this epic belongs to (Phase 0–4). |
| **Boundaries** | ✅ | What is in scope and what is out, each with a PRD reference or the epic it belongs to. |
| **Done when** | ✅ | 2–5 checks a reviewer can run or observe. More than 5 means the epic holds two outcomes; split it. |
| **Dependencies** | ✅ | One line per blocker: `Blocked by #<n>`. Write `None` if there are none. |
| **Refined** | ✅ | New epics start at `no`. Set to `yes` only after its stories are approved and created. |
| **Open questions** | ❌ | Questions or decisions still needed, each with a recommendation: settle now, spike, or defer to story. |
| **Suggested area** | ❌ | Triage applies the matching area labels. |

### Story
| Field | Required | Description |
|-------|----------|-------------|
| **Epic** | ✅ | The parent epic. The story is linked as its sub-issue. |
| **Outcome** | ✅ | One sentence on what the user can see or do after this story. |
| **Acceptance criteria** | ✅ | At most 3 testable bullets, each something a reviewer can run or look at. More than 3 means split it. |
| **PRD references** | ✅ | The PRD section this story traces to (Principle I). |
| **Size** | ✅ | XS (one function/config), S (one component/endpoint), M (feature slice through 3–5 files), L (split before starting). |
| **Priority** | ✅ | P0 (needed for MVP), P1 (needed for v1.0), P2 (later release). As in PRD §6. |
| **Dependencies** | ✅ | One line per blocker: `Blocked by #<n>`. Write `None` if there are none. |
| **Likely areas** | ❌ | Paths or modules this story is likely to touch. |
| **How to verify** | ✅ | Commands to run or a manual check that shows the outcome works. |
| **Next step** | ✅ | `pdd` when a design choice is still open; `code-task-generator then code-assist` when outcome, criteria and areas are clear. |
| **Suggested area** | ❌ | Triage applies the matching area labels. |

### Bug
| Field | Required | Description |
|-------|----------|-------------|
| **What happened** | ✅ | What you saw, including any error message. |
| **What was expected** | ✅ | What should have happened, with the PRD section or doc that says so if known. |
| **Steps to reproduce** | ✅ | Numbered steps to reproduce the issue. |
| **Version or commit** | ❌ | Version or commit SHA where the bug was observed. |
| **OS** | ❌ | macOS, Linux, or Windows (WSL). PRD §7 platforms. |
| **Browser** | ❌ | Chrome, Edge, Firefox, Safari, or Other/not applicable. PRD §7 supports latest two versions of each. |
| **Logs or screenshots** | ❌ | Paste logs as text; drag screenshots in. |
| **Severity** | ✅ | Critical (data loss, security, Forge unusable), Major (feature broken, workaround exists), Minor (cosmetic/small annoyance). |
| **Regression test idea** | ❌ | A test that would fail now and pass once fixed. |
| **Suggested area** | ❌ | Triage applies the matching area labels. |

### Chore (Task)
| Field | Required | Description |
|-------|----------|-------------|
| **What and why** | ✅ | The change and the reason it is needed now. |
| **Done when** | ✅ | Checks a reviewer can run or observe. |
| **Suggested area** | ❌ | Triage applies the matching area labels. |

---

## Naming Convention

Issue titles must follow **one of two forms**:

1. **Preferred (issue-number form):** `[#N]: short imperative subject`
   - Example: `[#323]: write docs/process/issue-standards.md`
   - `N` is the issue number (filled in after creation).

2. **Conventional commit style:** `type(scope): subject`
   - Example: `docs(process): write issue-standards.md`
   - `type` is one of: `feat`, `fix`, `docs`, `chore`, `refactor`, `test`, `build`, `ci`, `perf`, `revert`.

**Rules for both forms:**
- Subject ≤ 72 characters.
- No trailing period.
- No AI attribution (no "Generated with", "Assisted by", "Co-Authored-By" for AI).
- Imperative mood: "write", "fix", "add", not "writes", "fixed", "adding".

---

## Issue Fields

Fields are set on the **GitHub Project board** (Project 34) and mirrored by labels for triage.

| Field | Type | Applies to | Values | Set by |
|-------|------|------------|--------|--------|
| **Priority** | Single select | Stories, Bugs | P0, P1, P2 | Triage (label → field) |
| **Size** | Single select | Stories | XS, S, M, L | Triage (label → field) |
| **Phase** | Single select | All | 0 Foundation, 1 MVP, 2 v1.0, 3 Board, 4 Cloud | Triage / roadmap-planning |
| **Start date** | Date | Epics, Stories | ISO 8601 date | Maintainer / roadmap-planning |
| **Target date** | Date | Epics, Stories | ISO 8601 date | Maintainer / roadmap-planning |

### How agents set fields via `gh api`

```bash
# Set Priority field on a project item
gh project item-edit --project-id $P --id "$ITEM_ID" \
  --field-id $PRIORITY_FIELD_ID --single-select-option-id $P0_OPTION_ID

# Set Size field
gh project item-edit --project-id $P --id "$ITEM_ID" \
  --field-id $SIZE_FIELD_ID --single-select-option-id $M_OPTION_ID

# Set Phase field
gh project item-edit --project-id $P --id "$ITEM_ID" \
  --field-id $PHASE_FIELD_ID --single-select-option-id $PHASE_1_OPTION_ID
```

Field IDs and option IDs are documented in [`docs/process/project-board.md`](project-board.md#commands-for-agents).

---

## Sub-Issue Rules

### When to use `--parent` (GitHub sub-issues)

- **Epic → Story**: Every story **must** be a sub-issue of its epic. The `epic` field in the story template creates this link.
- **Story → Task**: A story may have sub-issue tasks when the work decomposes into multiple independent pieces that are not user-visible on their own (e.g., "backend API" + "frontend component" for one story). Use sparingly.

### When a checklist in the body is acceptable instead

- **Within a story**: The acceptance criteria checklist (`- [ ]`) is the primary way to track completion of a story's 1–3 criteria.
- **Within an epic**: The "Done when" checklist tracks the epic's 2–5 observable checks.
- **Within a chore**: The "Done when" checklist tracks the chore's observable checks.

**Do not** use checklists to track work that should be a sub-issue. If a checklist item:
- Has its own acceptance criteria, or
- Can be assigned to a different person, or
- Spans multiple files/areas independently

…then it should be a sub-issue (Story → Task or Epic → Story).

### Hierarchy summary

```
Epic (Issue Type: Epic)
  └── Story (Issue Type: Story, sub-issue of Epic)
        └── Task (Issue Type: Task, sub-issue of Story) — optional, for internal decomposition
```

---

## Project Board Status Flow

Every issue and PR lives on the **IngeniousForge project board** (Project 34).
Status moves **forward only** through these states:

| Status | Meaning | Entered by |
|--------|---------|------------|
| **Backlog** | Captured, not yet planned or refined | Workflow: item added to project |
| **Todo** | Refined and ready to start; dependencies met | Maintainer or `roadmap-planning` |
| **In Progress** | Claimed: assigned and a branch/worktree exists | Agent at `workspace-setup` |
| **In Review** | PR open, waiting for review and maintainer approval | Workflow: PR linked to issue |
| **Done** | Merged or closed | Workflow: item closed, PR merged |

### Status transition rules

- **Backlog → Todo**: Maintainer or `roadmap-planning` moves it after refinement (epic refined, story has acceptance criteria, size ≤ M, dependencies resolved).
- **Todo → In Progress**: Agent claims the issue, assigns itself, creates branch/worktree via `workspace-setup`, and sets status.
- **In Progress → In Review**: Automatic when a PR is linked to the issue.
- **In Review → Done**: Automatic when PR is merged (squash-merged) or issue is closed.
- **Reopening**: Sends the item back to **Todo** (not Backlog).

### Who moves what

| Transition | Actor |
|------------|-------|
| Backlog → Todo | Maintainer or `roadmap-planning` |
| Todo → In Progress | Agent (self-assign at `workspace-setup`) |
| In Progress → In Review | GitHub Actions workflow (PR linked) |
| In Review → Done | GitHub Actions workflow (PR merged/closed) |
| Any → Todo (reopen) | Maintainer |

---

## Label Policy

Labels in `.github/labels.json` are the **source of truth** for label definitions.
Use only these labels; add new ones to the file first, then sync with `node scripts/sync-labels.mjs --apply`.

### Label categories

| Category | Labels | Status |
|----------|--------|--------|
| **Type** | `epic`, `story`, `bug`, `chore` | **Active** — applied by issue template; retained alongside GitHub Issue Types for filtering. |
| **Area** | `area:agent`, `area:web-ui`, `area:board`, `area:server`, `area:launcher`, `area:skills`, `area:process`, `area:docs` | **Active** — applied by triage, used for filtering and ownership. |
| **Flag** | `blocked`, `stale`, `needs-decision`, `good first issue`, `help wanted` | **Active** — signal state or invitation. |
| **Priority** | ~~`P0`, `P1`, `P2`~~ | **Removed** — replaced by the Priority Issue Field on project board. Set via `issue-create` / `issue-triage`. |
| **Size** | ~~`size:XS`, `size:S`, `size:M`, `size:L`~~ | **Removed** — replaced by the Size Issue Field on project board. Set via `issue-create` / `issue-triage`. |

### Label application rules

1. **Exactly one Type label** is applied by the issue template (`epic`, `story`, `bug`, or `chore`).
2. **One or more Area labels** are applied by triage based on the "Suggested area" field.
3. **Priority and Size** are Issue Fields on the project board, set by `issue-create` and `issue-triage` — not labels.
4. **Flag labels** are applied by anyone at any time to signal state.
5. **No other labels** should be used.

### Syncing labels

```bash
# Dry run: compare GitHub labels with .github/labels.json
node scripts/sync-labels.mjs

# Apply changes (create/update labels)
node scripts/sync-labels.mjs --apply

# List labels not in the file (prune candidates)
node scripts/sync-labels.mjs --prune

# Delete pruned labels (needs maintainer approval)
node scripts/sync-labels.mjs --apply --prune --yes
```

---

## Linking from AGENTS.md

This document is linked from `AGENTS.md` under **Issue tracking**:

```markdown
See [`docs/process/issue-standards.md`](docs/process/issue-standards.md) for the complete issue creation and management standards.
```

---

## Validation

- `node scripts/check-links.mjs` must exit 0 (no broken links).
- `scripts/check-all.sh` must exit 0 (all CI checks pass).
