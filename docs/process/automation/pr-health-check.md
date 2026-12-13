# pr-health-check

| Field | Value |
|-------|-------|
| **Schedule** | Every hour, 08:00–18:00 UTC, Monday–Friday (`0 8-18 * * 1-5`) |
| **Skill invoked** | `pr-heal` |
| **Prompt** | `/pr-heal Repository: yokesh-ks/ingenious. This is the hourly PR health check. For every open non-draft PR on the repository: fix auto-fixable CI failures (lint, format, type errors) and address open review comments. Escalate failures that cannot be auto-fixed to a pinned siding comment. Never merge or push to main.` |

## Trigger conditions

- CI failing > 1 hour on an open PR
- Review comments not addressed > 24 hours

## Permissions needed

`gh pr list`, `gh pr view`, `gh run list`, `git checkout`, `git push` (branch only), `gh issue comment`, `gh pr review`

## Expected output per PR

```
PR #<n> — <title>
  CI: failing 2h 14m — lint error → fixed ✅
  Review comments: 1 addressed ✅
  Escalated: 0
```

```
PR #<n> — <title>
  CI: failing 3h — test suite crash → cannot auto-fix ⚠️
  Escalation comment posted on PR.
```

## Never does

Merge PRs, push to `main`, dismiss reviews, enable auto-merge, run on draft PRs.

---

[Back to index](index.md)
