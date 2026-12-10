# Close the loop (step 10)

The detail behind step 10 of `branch-finishing`.

### 10a. Comment on the issue

Determine the issue number `<n>` from one of: the branch name
(e.g. `story/123` → `123`), the `Closes #N` line in the PR body, or
the linked issue on the project board.

If a PR was opened:

```bash
gh issue comment <n> --body "PR #<pr-number> opened: <pr-url>"
```

If merged locally:

```bash
gh issue comment <n> --body "Merged to main at <sha>."
```

### 10b. Suggest retrospective

If this closes the last story of an epic, suggest:

> This closes the last story in epic #E. Consider running a retrospective.
