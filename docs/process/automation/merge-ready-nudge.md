# merge-ready-nudge

| Field | Value |
|-------|-------|
| **Schedule** | Daily at 09:00 UTC (`0 9 * * *`) |
| **Skill invoked** | None — reads and comments only |
| **Prompt** | `Repository: yokesh-ks/ingenious. List every open non-draft PR where CI is green and at least one human has approved (reviewDecision: APPROVED, mergeable: MERGEABLE). If any exist, post or update a single summary comment on the repository's most recent open issue labelled area:process (or open a new one titled "Merge-ready PRs — <date>" if none exists): list each PR number, title and author. If no PRs are ready, do nothing. Never merge, never enable auto-merge.` |

## Trigger conditions

Runs unconditionally; posts only when at least one PR is CI green + approved + mergeable.

## Permissions needed

`gh pr list`, `gh pr view`, `gh issue list`, `gh issue comment`, `gh issue create`

## Expected output

```
### Merge-ready PRs — 2026-12-13 09:00 UTC

The following PRs are approved and CI green, waiting for maintainer merge:

- #<n> — <title> (@<author>)
- #<m> — <title> (@<author>)

To merge: gh pr merge --squash <number>
```

If no PRs are ready, the task exits silently with no comment posted.

## Never does

Merge PRs, enable auto-merge, close issues, push code, act on unapproved PRs.

---

[Back to index](index.md)
