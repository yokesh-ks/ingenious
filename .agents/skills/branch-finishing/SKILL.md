---
name: branch-finishing
description: Use when a story is implemented, verified and reviewed, and the branch is ready to land. Triggers include "finish this branch", "open a PR", "merge this", "push and PR", "I'm done with this branch", "land this change", "ship it", or noticing that verify-before-done and change-review have both passed.
license: MIT
compatibility: Requires the GitHub CLI (gh) and git.

---

# Branch finishing

Once a story is implemented, verified and reviewed, bring the work back in
safely: verify again, determine the base branch, offer the user exactly
the options below, carry out the chosen one following Ingenious's commit and PR
conventions, link the issue and project board, and clean up the workspace.

**Core rule:** the user decides how the branch lands. Never merge to
`main`, force-push or delete a branch without explicit approval.

## When not to use it

- The work is not done: verification has not passed or review findings are
  open. Run `verify-before-done` and `change-review` first.
- The user only wants to push without finishing (a plain `git push` is not
  this skill).
- Release tagging and publishing (`release-launch`, not this skill).

## Workflow

### 1. Preconditions

Both must hold before proceeding:

1. **`verify-before-done` passed on HEAD.** Look for a Verification block
   from the current turn (after the last edit). If there is none, stop:
   "Verification has not been run on HEAD. Run `verify-before-done` first."
2. **`change-review` has no open Critical or Important findings.** If
   review has not been run, or open findings remain, stop: "Review has open
   findings (or has not been run). Run `change-review` and resolve findings
   first."

If either is missing, stop and say which. Do not offer the options.

### 2. Detect the environment

Run from the directory you are in:

```bash
WORKTREE_PATH=$(pwd -P)
GIT_DIR=$(cd "$(git rev-parse --git-dir)" && pwd -P)
GIT_COMMON=$(cd "$(git rev-parse --git-common-dir)" && pwd -P)
BRANCH=$(git branch --show-current)   # empty means detached HEAD
```

Classify:

| Condition | Environment |
| --- | --- |
| `BRANCH` is non-empty, `GIT_DIR` equals `GIT_COMMON` | Normal checkout on a branch |
| `BRANCH` is non-empty, `GIT_DIR` differs from `GIT_COMMON` | Worktree on a branch |
| `BRANCH` is empty | Detached HEAD (managed externally) |

Record `WORKTREE_PATH` now; you will need it for cleanup. Also record
`MAIN_CHECKOUT=$(dirname "$GIT_COMMON")`, the main checkout's working tree
(the parent of the common git dir); you will need it in step 9b.

### 3. Determine the base branch

```bash
BASE_BRANCH=main
git fetch origin "$BASE_BRANCH"
```

The base branch is `main` unless the branch was cut from something else.
Confirm with the user which base branch to use and set `$BASE_BRANCH`
accordingly; this value is used in steps 4, 6d and 7a.

Compute the display values used in the options below:

```bash
BASE_SHORT_SHA=$(git rev-parse --short "$BASE_BRANCH")
HEAD_SHORT_SHA=$(git rev-parse --short HEAD)
COMMIT_COUNT=$(git rev-list --count "$BASE_BRANCH"..HEAD)
```

### 4. Present the options

**Normal checkout or worktree (branch exists):**

> The branch `<branch>` has N commit(s) over `$BASE_BRANCH` (base `<short SHA>`).
>
> 1. **Merge locally** — merge into `$BASE_BRANCH` in this checkout, rerun checks,
>    do not push.
> 2. **Push and open a PR** — push the branch and create a pull request
>    linked to the issue.
> 3. **Keep as is** — leave the branch and workspace; report how to resume.
>
> Which option?

**Detached HEAD:**

> HEAD is detached at `<short SHA>` with N commit(s) over `$BASE_BRANCH`.
> A branch is needed before a PR or merge. Options:
>
> 1. **Push and open a PR** — create a branch from HEAD, push and open a
>    PR linked to the issue.
> 2. **Keep as is** — leave the workspace; report how to resume.
>
> Which option?

Present exactly these options in exactly this order. Wait for the user's
answer. Do not proceed until they choose. Discarding the work is not
listed; the user must ask for it explicitly.

### 5. Commit hygiene

Before any push or merge, scan every commit message on the branch for AI
attribution (Principle VII) and check each title is `[#N]: subject` or a
conventional commit. The commands, patterns and fixes are in
[references/commit-hygiene.md](references/commit-hygiene.md).

**If attribution is found:** stop and report which commit(s) and line(s).
Propose a fix; **never force-push without explicit approval.** Do not continue
to step 6, 7 or 8 until the messages are clean. If a title does not match,
invoke `write-commit` to amend it, or ask the user to approve a manual amend.


### 6. Option: push and open a PR

#### 6a. Create a branch (detached HEAD only)

If HEAD is detached, invoke `create-branch` to create the branch. It will
invoke `issue-create` first if no issue number is available, then derive
the branch name from the issue type and number and check it out.

Do not use `git switch -c` manually — `create-branch` owns branch naming.

#### 6b. Push

```bash
git push -u origin <branch>
```

#### 6c. Build the PR body

Use `references/pr-template.md` as the template. Fill in:

- **Summary:** lead with an imperative verb — what changed and why it was
  needed. Two sentences is usually right: the effect, then the motivation.
  Do not restate the file list; that belongs in Changes. Read
  `references/how-to-write-better-pull-request-summaries.md` for examples
  and common mistakes before writing this section.
- **Linked issue:** `Closes #N` (use `Closes` for the issue this branch
  implements; use `Refs #N` for related issues that are not closed by this
  PR).
- **Changes:** bullet list of what changed, grouped by area.
- **Verification:** the evidence block from `verify-before-done` (step 1).
- **Review:** the summary from `change-review`.
- **Notes:** anything the reviewer should know, or "None."

The PR title must be in conventional-commit form: `type(scope): subject`.

**No AI attribution lines.** Do not add `Co-Authored-By` trailers for an
AI, "Generated with" lines, or any other AI attribution anywhere in the PR
body. This is Principle VII.

#### 6d. Create the PR

Write the body to a temporary file, run the CI check on it, and use
`--body-file`. Agent harnesses may append their own attribution line to
PR bodies; the check catches it before it is published.

```bash
bash scripts/check-pr-body.sh "<conventional title>" <tmp> "" "$(git branch --show-current)"  # labels arg is empty — PR doesn't exist yet
gh pr create --base "$BASE_BRANCH" --title "<conventional title>" --body-file <tmp>
```

#### 6e. Add the PR to the project board

Add the PR to project 34 with `gh project item-add`; if the PR does not
link the issue (no `Closes #N`), set the issue to **In Review** by hand. The
commands and the board ids are in
[references/project-board-step.md](references/project-board-step.md).


#### 6f. Report

Print the PR URL and confirm the issue link and board status.

### 7. Option: merge locally

#### 7a. Merge

```bash
git switch "$BASE_BRANCH"
git pull origin "$BASE_BRANCH"
git merge --no-ff <branch>
```

If the merge fails, stop and report. Do not force it.

#### 7b. Rerun checks

Run `scripts/check-all.sh` (every CI check from `AGENTS.md` →
**Development and validation**) on the merged result. If any fail, warn the user: the merge
introduced a problem. Do not push.

#### 7c. Report

Print the merge commit SHA and the check results. Do not push unless the
user asks.

### 8. Option: keep as is

Report:

> Branch `<branch>` is at `<short SHA>` with N commit(s) over `$BASE_BRANCH`.
> Workspace: `<path>`.
> To resume: `cd <path>` (or switch to the worktree).

No cleanup. No push. No merge.

### 9. Clean up

**Only after a successful merge (step 7) or PR creation (step 6).** Never
after "keep as is." Warn and stop if `git status --porcelain` shows uncommitted
changes; remove a `workspace-setup` worktree only when clean; delete the local
branch only after a local merge, with `git branch -d` (never `-D`); never delete
a branch that is not merged into `main` without the user saying so. Commands:
[references/cleanup.md](references/cleanup.md).

### 10. Close the loop

Comment the PR link or merge SHA on the issue, and suggest a retrospective
when this closes the last story of an epic. Commands in
[references/close-the-loop.md](references/close-the-loop.md).

## Common rationalisations

| Excuse | Reality |
| --- | --- |
| "Verification passed earlier." | Earlier is before the last edit. Check step 1 again. |
| "The review had only minor findings." | Minor or not, open findings block finishing. Resolve them. |
| "I'll just merge quickly." | Present the options and wait. The user decides. |
| "Force-push will clean up the history." | Never without explicit approval. Propose; don't act. |
| "The attribution trailer is harmless." | Principle VII. Remove it before pushing. |
| "I'll delete the branch to tidy up." | Only merged branches, only with `-d`, only after the user chose merge or PR. |
| "The worktree is in the way." | Only remove after merge or PR, never after "keep". |

## Red flags

Stop and go back if you notice any of these:

- about to merge to `main` without the user choosing option 1;
- about to push without the user choosing option 2;
- about to force-push or rewrite history without explicit approval;
- a `Co-Authored-By` or "Generated with" line in any commit or the PR body;
- about to remove a worktree or delete a branch after "keep as is";
- about to remove a worktree with uncommitted changes;
- `git branch -D` instead of `git branch -d`;
- no Verification block in the PR body;
- no `Closes #N` or `Refs #N` in the PR body.

## Outputs

- A pull request (option 2), a local merge (option 1) or a status report
  (option 3).
- The PR body follows `references/pr-template.md`.
- The issue is commented with the PR link or merge SHA.
- The PR is added to project 34.
- The worktree is removed (after merge or PR only, if one existed).

## Gotchas

- **Never merge to `main` directly.** Branch protection blocks direct pushes; the PR is the only merge path. `branch-finishing` opens the PR and stops — it does not merge (Principle IV).
- **Both preconditions are hard gates.** A missing `verify-before-done` or open `change-review` finding means stop, not "proceed with a note". The user may override after reading the gap; the skill may not.
- **Commit convention is enforced by the hook.** Commit titles must match `[#N]: subject` or the `commit-msg` hook will reject them. The issue number comes from the branch name — a branch without an issue number in the name will cause the commit to be blocked.
- **Worktree removal is deferred.** The worktree is removed only after the PR is merged or the user explicitly keeps the branch. If the merge fails CI and the PR is updated, the worktree must still exist.
- **Do not add AI attribution.** No `Co-Authored-By` lines for Claude, no "Generated with" text in the PR body or commit message (Principle VII). The `commit-guard.sh` hook and CI both check for these patterns.

## Provenance

Adapted from the `finishing-a-development-branch` skill in
https://github.com/obra/superpowers, path
`skills/finishing-a-development-branch/`, commit
`2ce8aa15d05bd57213e6f746f953aafb7ded7a8b`, MIT License, Copyright (c) 2025
Jesse Vincent. See `LICENSE`. Ingenious kept the environment detection, the
three user options, the merge-then-retest flow and the worktree cleanup
guard. It added Ingenious's commit conventions, AI attribution scanning against
`.githooks/ai-attribution-patterns.txt`, the PR template with verification
and review sections, project board integration, the `Closes #N` linking
requirement, and the precondition gate on `verify-before-done` and
`change-review`. It dropped superpowers' PR body conventions, replacing
them with Ingenious's.
