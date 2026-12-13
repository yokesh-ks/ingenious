# issue-autopilot

| Field | Value |
|-------|-------|
| **Schedule** | Every 2 hours (`0 */2 * * *`) |
| **Skill invoked** | `issue-autopilot` |
| **Prompt** | `/issue-autopilot Repository: yokesh-ks/ingenious. Before picking an issue: count open PRs whose title or branch was created by a previous autopilot run (branch name matches feat/* or fix/* and was opened by the bot). If 3 or more are open and unreviewed, skip this run and post a comment on the most recent one: "Autopilot paused — 3 open PRs waiting for review." Otherwise, prefer issues labelled P0 or P1 first; fall back to P2/P3 if none are eligible. Follow .agents/skills/issue-autopilot/SKILL.md.` |

## Trigger conditions

- Todo issues exist in the backlog with no open blockers
- Fewer than 3 open autopilot PRs are waiting for review

## Skips run when

- 3 or more autopilot-opened PRs are open and unreviewed — prevents unbounded PR accumulation

## Priority order

1. `P0` issues
2. `P1` issues
3. `P2` / `P3` (random among eligible, if no higher-priority issues exist)

## Permissions needed

`gh issue list`, `gh issue edit` (assign, label), `gh project item-edit`, `gh pr create`, `gh pr list`, `gh issue comment`, standard build and lint commands (`npm`, `cargo`, `biome`)

## Expected output

```
### issue-autopilot run — 2026-12-13 10:00 UTC

Open autopilot PRs: 1 (< 3 cap) — proceeding.
Selected: #<n> — <title> (P1)
  Eligible pool: 7 issues (2 P0/P1, 5 P2/P3)

  workspace-setup → branch feat/<n> created ✅
  code-assist → implementation complete ✅
  pr-gate → all checks green ✅
  change-review → no blocking findings ✅
  branch-finishing → PR #<m> opened, auto-merge enabled ✅

Waiting for maintainer review on PR #<m>.
```

```
### issue-autopilot run — 2026-12-13 12:00 UTC

Open autopilot PRs: 3 — cap reached, skipping this run.
Comment posted on PR #<m>.
```

## Never does

Merge PRs, push to `main`, close issues without a merged PR, pick issues with open blockers or not in Todo status, start a run when 3+ autopilot PRs are unreviewed.

---

[Back to index](index.md)
