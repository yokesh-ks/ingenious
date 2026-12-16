# triage-sweep

| Field | Value |
|-------|-------|
| **Schedule** | Every 6 hours (`0 */6 * * *`) |
| **Skill invoked** | `issue-triage` |
| **Prompt** | `/issue-triage --sweep Repository: yokesh-ks/ingenious. This is the scheduled triage sweep. Follow .agents/skills/issue-triage/SKILL.md.` |

## Trigger conditions

- Issues in Backlog with missing type or area label
- Issues with no acceptance criteria (Story type, missing `### Acceptance criteria` heading)

## Permissions needed

`gh issue edit` (labels, type), `gh issue comment`

## Expected output per issue

```
### Triage summary
Type: Story
Area: area:skills, area:process
Status: moved to Todo
Set this run: Type, area:skills, area:process, Status
Still needs human input: nothing — issue is fully triaged
```

## Never does

Push commits, open PRs, close issues, delete anything.

---

[Back to index](index.md)
