# Issue triage: sweep mode

`/issue-triage --sweep` is what the `triage-sweep` scheduled task runs. It
picks the issues, runs steps 1–8 of `SKILL.md` on each, and prints one
summary. `R=yokesh-ks/ingenious`.

1. **List candidates.**
   `gh issue list --repo "$R" --state open --limit 200 --json number,title,labels,updatedAt`
   and each one's type (`gh api repos/$R/issues/<n> --jq .type.name`).
2. **Keep an issue only when all hold:**
   - It is missing an Issue Type, has no `area:*` label, or (when the board
     is readable) has no Priority or sits in **Backlog**.
   - It has no `epic` label or Epic type, and it is not a pull request.
   - It was not already triaged since it last changed. Read its comments
     (`gh api repos/$R/issues/<n>/comments`); skip it when the newest one
     starting `### Triage summary` has `created_at` within 5 minutes of the
     issue's `updated_at` or later (the triage run itself bumps
     `updated_at`). Without this, an issue with gaps gets the same comment
     every run.
3. **Cap the run** at the 20 oldest candidates; say how many were left for
   the next run.
4. **Triage each** with steps 1–8. One issue failing does not stop the
   sweep; record the error and go on.
5. **Summary on stdout only** (no extra comment): issues checked, triaged,
   skipped as already triaged, failed, and per issue what was set and what
   gaps remain.

Board not readable (`missing required scopes [read:project]`): still set
type and area labels; record Priority, Size and status as gaps ("board not
readable") in each triage comment, and leave the board alone. Say so at the
top of the summary.
