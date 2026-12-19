---
name: pr-creator
description: "Use when a branch needs a GitHub pull request created — no verify or review gates required. Triggers include \"create a PR\", \"open a PR\", \"make a pull request\", \"pr-creator\", \"push and open a PR\", \"open a pull request for issue #N\". Also use as a subroutine from other skills (such as auto-ship or branch-finishing) when the PR-creation step must run standalone."
license: Apache-2.0
compatibility: Requires the GitHub CLI (gh) and git.
---

# PR Creator

Create a GitHub pull request from the current branch: check commit hygiene,
push if needed, build a minimal body with a `Closes #N` issue link, run the
repo's PR body check, open the PR, and add it to the project board.

No verify-before-done or change-review preconditions are enforced here.
Callers that require those gates (such as `branch-finishing`) must invoke them
before delegating to this skill.

## When not to use it

- Verification or review are still outstanding — use `branch-finishing`, which
  enforces those gates before creating the PR.
- The branch needs a local merge rather than a PR.
- A PR already exists for this branch — update it directly or push new commits.
- The request is about reviewing, fixing or merging an existing PR — use
  `address-pr-comments`, `pr-heal` or `branch-finishing`.

## Workflow

### 1. Resolve the issue number

```bash
BRANCH=$(git branch --show-current)
ISSUE=$(echo "$BRANCH" | grep -oE '[0-9]+$')
```

Branch names follow `<type>/<issue-number>` (e.g. `feat/42`, `task/335`).
If `ISSUE` is empty or the branch name does not match the convention, ask the
user for the issue number. Do not guess.

### 2. Check commit hygiene

Scan every commit on the branch for AI attribution and title format before
pushing, with the same checker CI runs (`.githooks/ai-attribution-patterns.txt`
is `<kind> <pattern>` lines for `ig_attribution_hits` in `.githooks/lib/checks.sh`,
not a raw grep pattern file — piping it straight into `grep -f` treats its
blank separator lines as an empty pattern that matches every commit):

```bash
sh scripts/check-commits.sh origin/main..HEAD
```

If it reports a failure, stop and report which commit(s). Do not push or create
the PR — shipping AI attribution violates Principle VII.

`scripts/check-commits.sh` already verifies every commit title is
`[#N]: subject` (or Git's own `Merge`/`Revert`/`fixup!`/`squash!`/`amend!`);
it accepts no conventional-commit alternative. If it reports a failure,
invoke `write-commit` to amend the title or ask the user to approve the
fix before continuing.

### 3. Push the branch

```bash
git push -u origin "$BRANCH"
```

If the branch is already upstream and up-to-date, this is a no-op.
Never force-push.

### 4. Derive the PR title

The PR title must be `[#N]: subject` — `scripts/check-pr-body.sh`'s
`ig_check_title` (the same function CI's `pr-body` job runs) only accepts
that form (plus Git's own `Merge`/`Revert`/`fixup!`/`squash!`/`amend!`
titles); it does not accept a conventional-commit title, despite that
script's own header comment and other project docs suggesting otherwise.

Derive `subject` from the commit on the branch that best represents the
whole PR (usually the main change, not an incidental fix commit). Keep the
subject under `INGENIOUS_MAX_SUBJECT` characters (72). If the branch holds
several unrelated commits, ask the user which one the title should reflect.

### 5. Build the PR body

Before writing the Summary, read
`.agents/skills/branch-finishing/references/how-to-write-better-pull-request-summaries.md`
for the sentence structure, examples and common mistakes to avoid.

Write to a temporary file. Minimum required sections:

```markdown
## Summary

<imperative verb — what changed and why it was needed; two sentences: effect then motivation>

## Linked issue

Closes #<ISSUE>

## Changes

<bullet list of what changed, grouped by area>

## Verification

Not run — caller did not provide a verification block.

## Review

Not run — caller did not provide a review summary.

## Notes

None.
```

If a caller (e.g. `branch-finishing`) passes a verification block or review
summary, inject them into those sections instead of the placeholder text.

**No AI attribution** anywhere in the body. No `Co-Authored-By` for an AI,
no "Generated with" lines (Principle VII).

### 6. Run the PR body check

```bash
bash scripts/check-pr-body.sh "<title>" <tmp-body-file> "" "$BRANCH"
```

If the check fails, fix the reported issue and re-run. Do not proceed until
the check passes — the same check runs in CI and will block the PR.

### 7. Create the PR

```bash
gh pr create --base main --title "<title>" --body-file <tmp-body-file>
```

Capture the returned URL. If `gh` exits non-zero or returns no URL, stop and
report the error. Do not claim the PR was created without a URL in hand.

### 8. Add to the project board

```bash
PROJECT_NUMBER=${PROJECT_NUMBER:-34}
PROJECT_OWNER=${PROJECT_OWNER:-yokesh-ks}
gh project item-add "$PROJECT_NUMBER" --owner "$PROJECT_OWNER" \
  --url <pr-url> --format json --jq .id
```

If this fails, report it without rolling back the PR. The PR exists; board
placement is secondary.

### 9. Comment on the issue

```bash
gh issue comment "$ISSUE" --body "PR #<pr-number> opened: <pr-url>"
```

### 10. Report

Print the following and stop:

```
PR created: <pr-url>
Issue #<ISSUE> linked with Closes #<ISSUE>
Project board: item added (or: board placement failed — <reason>)
```

Do not claim success without having shown the URL returned by `gh pr create`.

## Agent portability

This skill uses `gh` (GitHub CLI), `git` and `bash`. Any agent with shell
access can run it. If `gh` is not installed or not authenticated, stop at
step 7 and tell the user to run `gh auth login` or `brew install gh`.

The project board values (`PROJECT_NUMBER`, `PROJECT_OWNER`) are overridable
via environment variables for use in other repositories.

## Outputs

- A GitHub pull request on the current branch.
- The PR URL, printed to the terminal.
- A comment on issue #N linking the PR.
- The PR added to project board 34.

## Red flags

- Pushing before checking for AI attribution (step 2 must come first).
- Claiming the PR was created without showing the URL from `gh pr create`.
- Passing the PR body inline with `--body` instead of `--body-file` (body
  text may contain characters that break shell quoting).
- Force-pushing the branch.
- AI attribution in any commit or the PR body.
- An empty or missing `Closes #N` in the body — the body check will catch it,
  and the issue will not auto-close on merge.
- Skipping step 6 (body check) because "it looks fine" — CI runs the same
  check and will block the PR if it fails.
