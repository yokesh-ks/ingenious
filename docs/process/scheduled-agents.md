# Scheduled Agents

Ingenious runs five cloud-scheduled agents to proactively maintain pipeline health without manual monitoring. Each agent is a recurring Claude Code cloud task created with the `schedule` skill and runs with the permissions defined in [`agent-permissions.md`](agent-permissions.md).

**Principle:** no scheduled agent creates PRs, pushes code, or deletes branches without maintainer approval. All writes are advisory (comments, labels, project field updates) unless the agent is explicitly re-run with maintainer consent.

---

## Agents

### triage-sweep

| Field | Value |
|-------|-------|
| **Schedule** | Every 6 hours (`0 */6 * * *`) |
| **Skill invoked** | `issue-triage` |
| **Prompt** | `For every open issue in the Backlog column of project 34 that has no area label or no Issue Type set, run /issue-triage <number>. Skip issues already triaged (type set, area label present, status ≥ Todo).` |

**Trigger conditions:**
- Issues in Backlog with missing type, area label, or priority field
- Issues with no acceptance criteria (Story type, missing `### Acceptance criteria` heading)

**Permissions needed:** `gh issue edit` (labels, type), `gh project item-edit` (Priority, Size fields), `gh issue comment`

**Expected output per issue:**
```
### Triage summary
Type: Story
Area: area:skills, area:process
Priority: P1 (Issue Field)
Size: S (Issue Field)
Status: moved to Todo
Set this run: Type, area:skills, area:process, Priority (field), Size (field), Status
Still needs human input: nothing — issue is fully triaged
```

**Never does:** push commits, open PRs, close issues, delete anything.

---

### pr-health-check

| Field | Value |
|-------|-------|
| **Schedule** | Every 2 hours during working hours (`0 8-18 * * 1-5`) |
| **Skill invoked** | `pr-heal` (auto-fixable CI), or comment nudge only |
| **Prompt** | `Check all open PRs on the ingenious-forge repository. For each PR: (1) if CI has been failing for > 1 hour and the failure looks auto-fixable (lint, format, type error), invoke /pr-heal on it; (2) if there are unaddressed review comments older than 24 hours, post a nudge comment tagging the PR author; (3) if CI is green and a human has approved, enable auto-merge with gh pr merge --auto --squash. Never push code, never merge directly.` |

**Trigger conditions:**
- CI failing > 1 hour on an open PR
- Review comments not addressed > 24 hours
- PR is mergeable (CI green + approved) but auto-merge not enabled

**Permissions needed:** `gh pr list`, `gh pr view`, `gh run list`, `gh issue comment`, `gh pr merge --auto`

**Expected output per PR:**
```
PR #<n> — <title>
  CI: failing 2h 14m — lint error (auto-fixable) → invoking /pr-heal
  Review comments: 0 unaddressed
  Auto-merge: not set → enabling
```

**Never does:** push code directly, merge PRs, dismiss reviews, delete branches.

---

### daily-epic-health

| Field | Value |
|-------|-------|
| **Schedule** | Daily at 08:00 UTC (`0 8 * * *`) |
| **Skill invoked** | None — reads and comments only |
| **Prompt** | `For each In Progress Epic on the ingenious-forge project board: check the last commit timestamp on its feature/<n> branch, count open task PRs, check CI on each open PR, list tasks with no git activity in the last 2 days. Post a progress comment on each Epic issue. If no activity in 3 days, add the stale label.` |

**Trigger conditions:** runs unconditionally on schedule; reports only when stale or at-risk conditions are found.

**Permissions needed:** `git log`, `gh issue list`, `gh pr list`, `gh run list`, `gh issue comment`, `gh issue edit --add-label stale`

**Expected output per epic:**
```
### Daily epic health — 2026-12-05

Epic #317 — workflow automation suite
  Feature branch: feature/317 — last commit 4h ago ✅
  Open task PRs: 2 (#328 CI green ✅, #329 CI failing ⚠️)
  Tasks with no activity > 2 days: none ✅
  Status: on track
```

**Stale condition output:**
```
  Status: ⚠️ stale — no commits or comments in 3 days
  Action: adding `stale` label
```

**Never does:** push commits, close epics, merge PRs, delete branches.

---

### dependency-drift-check

| Field | Value |
|-------|-------|
| **Schedule** | Every 4 hours (`0 */4 * * *`) |
| **Skill invoked** | `dependency-check` |
| **Prompt** | `For each In Progress Epic on the project board, run /dependency-check --epic <n> --json. If the JSON output reports any overlapping file pairs, post a conflict-risk comment on each affected story issue listing the overlapping files and the recommended landing order.` |

**Trigger conditions:** runs unconditionally; posts only when overlaps are detected.

**Permissions needed:** `git diff --name-only`, `gh issue list`, `gh pr list`, `gh issue comment`

**Expected output when overlap found:**
```
### Conflict-risk alert — dependency-drift-check 2026-12-05 12:00 UTC

Branches feat/slug-318 and feat/slug-320 share 3 files:
  - apps/web/src/features/session/hooks/useSession.ts
  - apps/web/src/api/types.ts  ⚠️ hot file
  - AGENTS.md  ⚠️ hot file

Recommended landing order: feat/slug-318 → feat/slug-319 → feat/slug-320

No action needed from you unless you want to reorder work. This is advisory.
```

**Never does:** reorder branches, push code, edit issues beyond posting a comment.

---

### branch-cleanup

| Field | Value |
|-------|-------|
| **Schedule** | Sundays at midnight UTC (`0 0 * * 0`) |
| **Skill invoked** | None — proposes only, never acts |
| **Prompt** | `List all remote branches whose PR was merged more than 7 days ago and branches under feature/ whose Epic issue is in Done status. Post a cleanup proposal as a comment on the relevant Epic or story issue listing the branches. Do not delete anything. Wait for explicit maintainer approval before any deletion.` |

**Trigger conditions:** merged PRs older than 7 days; feature branches for Done epics.

**Permissions needed:** `git branch -r`, `gh pr list --state merged`, `gh issue view`, `gh issue comment`

**Expected output:**
```
### Branch cleanup proposal — 2026-12-07

Branches safe to delete (PR merged > 7 days ago):
  feat/slug-301  — PR #305 merged 2026-11-28
  feat/slug-302  — PR #306 merged 2026-11-29

Feature branches for Done epics:
  feature/310  — Epic #310 closed 2026-11-30

To delete, reply with: "delete feat/slug-301 feat/slug-302 feature/310"
No deletion happens without your explicit reply.
```

**Never does:** delete branches, force-push, close issues, act without explicit maintainer reply.

---

## Managing schedules

```bash
# List all scheduled agents
/schedule list

# Pause an agent
/schedule pause triage-sweep

# Resume a paused agent
/schedule resume triage-sweep

# Run once immediately (for testing)
/schedule run triage-sweep now

# Delete a scheduled agent
/schedule delete branch-cleanup
```

## Adding a new scheduled agent

1. Document it in this file following the table format above.
2. State its trigger conditions, permissions needed, and expected output.
3. Confirm it never pushes code, opens PRs, or deletes branches without approval.
4. Invoke `/schedule` to create it.
5. Run it once immediately to verify output.
6. Update this file with evidence of the first run.

## References

- `schedule` skill — creates and manages cloud scheduled tasks
- [`agent-permissions.md`](agent-permissions.md) — what agents may do without asking
- [`working-agreements.md`](working-agreements.md) — how agents claim work and avoid collisions
- `issue-triage` skill — used by `triage-sweep`
- `pr-heal` skill — used by `pr-health-check`
- `dependency-check` skill — used by `dependency-drift-check`
