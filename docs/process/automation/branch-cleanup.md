# branch-cleanup

| Field | Value |
|-------|-------|
| **Schedule** | Every Sunday at 05:30 UTC (`30 5 * * 0`) |
| **Skill invoked** | `branch-cleanup` |
| **Prompt** | `/branch-cleanup propose Repository: yokesh-ks/ingenious. This is the weekly scheduled run: propose only. Follow .agents/skills/branch-cleanup/SKILL.md.` |

## Trigger conditions

Merged PRs older than 7 days; feature branches for Done epics.

## Permissions needed

`git branch -r`, `gh pr list --state merged`, `gh issue view`, `gh issue comment`

## Expected output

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

## Never does

Delete branches, force-push, close issues, act without explicit maintainer reply.

---

[Back to index](index.md)
