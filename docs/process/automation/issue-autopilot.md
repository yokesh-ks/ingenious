# issue-autopilot

| Field | Value |
|-------|-------|
| **Schedule** | Every 2 hours (`0 */2 * * *`) |
| **Skill invoked** | `issue-autopilot` |
| **Prompt** | `/issue-autopilot Repository: yokesh-ks/ingenious. This is the scheduled run every 2 hours. Follow .agents/skills/issue-autopilot/SKILL.md.` |

## Trigger conditions

- Todo issues exist in the backlog with no open blockers

## Permissions needed

`gh issue list`, `gh issue edit` (assign, label), `gh project item-edit`, `gh pr create`, `gh pr list`, `gh issue comment`, standard build and lint commands (`npm`, `cargo`, `biome`)

## Expected output

```
### issue-autopilot run — 2026-12-13 10:00 UTC

Selected: #<n> — <title>
  Eligible pool: 7 issues

  workspace-setup → branch feat/<n> created ✅
  code-assist → implementation complete ✅
  pr-gate → all checks green ✅
  change-review → no blocking findings ✅
  branch-finishing → PR #<m> opened, auto-merge enabled ✅

Waiting for maintainer review on PR #<m>.
```

## Never does

Merge PRs, push to `main`, close issues without a merged PR, pick issues with open blockers or not in Todo status.

---

[Back to index](index.md)
