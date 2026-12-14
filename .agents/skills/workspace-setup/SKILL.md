---
name: workspace-setup
description: "Use when about to start implementation, a bug fix, a refactor or any other change work in this repository, before the first edit. Triggers include \"implement issue #N\", \"work on issue #N\", \"start on <feature>\", \"fix <bug>\", \"get set up to …\", \"create a branch for …\", \"make a worktree\", or noticing that you are on main, on someone else's branch, or in a checkout with uncommitted changes you did not make."
license: MIT
compatibility: Requires git, the GitHub CLI (gh), Rust (cargo) and Node.js with npm.
---

# Workspace setup

Give change work its own worktree branched from `origin/main`, then record a
clean baseline before the first edit. Every piece of change work gets a
worktree — no exceptions. Isolation keeps `main` and other agents' work
intact. The baseline lets you tell new failures from ones that were already
there.

**Core rule:** detect before you create. Never nest a worktree, and never
touch changes you did not make.

## When not to use it

- Read-only work: answering questions, reviews, summaries, planning under
  `output/` with no repository edits.
- You are already partway through the task in a workspace this skill (or
  the user) set up; carry on there.
- Ingenious Board's product worktree manager (PRD §6.3). This skill is for
  developing Ingenious, not a Ingenious feature.

## Workflow

### 1. Detect existing isolation

Run from the directory you were started in:

```bash
GIT_DIR=$(cd "$(git rev-parse --git-dir)" && pwd -P)
GIT_COMMON=$(cd "$(git rev-parse --git-common-dir)" && pwd -P)
SUPER=$(git rev-parse --show-superproject-working-tree)
BRANCH=$(git branch --show-current)   # empty means detached HEAD
git status --porcelain
git worktree list
```

- `GIT_DIR` differs from `GIT_COMMON` and `SUPER` is empty: you are already
  in a linked worktree. Do **not** create another one. Report it:
  - on a branch: "Already isolated at `<path>` on branch `<branch>`.";
  - detached HEAD: "Already isolated at `<path>` (detached HEAD, managed
    externally). A branch is needed before finishing."

  If the branch name does not follow step 2 (a harness often picks names
  like `claude/github-issue-27-f9ae37`) and the branch has no upstream yet
  (`git rev-parse --abbrev-ref @{u}` fails), rename it now:
  `git branch -m <name from step 2>`. CI's `pr-body` check fails a PR from
  a non-conforming branch. If it is already pushed with an open PR, keep
  it and tell the user: renaming a pushed branch closes its PR. Go to
  step 5.
- `SUPER` is not empty: you are in a submodule, not a worktree. Treat it
  as a normal checkout.
- Otherwise you are in the main checkout. Continue.

### 2. Resolve the issue and determine the branch name

An issue is always required before creating a worktree or branch.

**If no issue number was provided**, invoke `issue-create` first. Gather the
minimum inputs (`type`, `title`, `area`) from the user or the task
description, then create the issue and use the returned number below.

**Once an issue number is in hand**, ask `create-branch` to resolve the
branch name only — issue-type discovery, slug normalisation and
`git check-ref-format` validation — but do **not** let it create or check
out the branch yet. The worktree (step 4) will pass the resolved name to
`git worktree add` and then invoke `create-branch` from inside it.

### 3. Fetch the base

```bash
git fetch origin main
```

Always branch from `origin/main`, never from the current branch or another
feature branch, unless the user asks for a different base. If the fetch
fails (offline, no remote), say so and ask whether to continue from the
local `main`.

### 4. Create the worktree

Every piece of change work gets its own worktree — no exceptions, no asking.

```bash
git check-ignore -q .worktrees/ || { echo "add .worktrees/ to .gitignore first"; exit 1; }
git worktree add .worktrees/<slug> origin/main || { echo "git worktree add failed — check sandbox permissions"; exit 1; }
cd .worktrees/<slug>
```

`<slug>` is the resolved branch name with `/` replaced by `-`. Keep the
trailing slash in the ignore check: without it Git cannot match the
`.worktrees/` pattern before the directory exists. If `.worktrees/` is not
ignored, stop and tell the user rather than creating it. If `git worktree add`
is refused (sandbox or permissions), say so and stop — do not fall back to
working in place.

If your agent has its own worktree tool (for example a worktree command or
flag), use it: it manages placement and cleanup that a manual
`git worktree add` would bypass.

**After** the worktree exists, invoke `create-branch` from inside it. Pass
the resolved branch name and `origin/main` as the base. `create-branch`
creates and checks out the branch inside the worktree.

Never stash, reset, discard or commit changes you did not make.

### 5. Set up the project

Read setup commands from `AGENTS.md` → **Development and validation**; do
not guess them from manifest files. Then check which manifests exist, so you
can say if `AGENTS.md` is missing a step:

| Manifest | Expected setup (only if `AGENTS.md` lists it) |
| --- | --- |
| `Cargo.toml` | `cargo fetch` or `cargo build` |
| `package.json` | install with the package manager `AGENTS.md` names |
| neither | no install step |

If a manifest exists but `AGENTS.md` lists no setup for it, report the gap
instead of inventing a command.

### 6. Record the baseline

Run the validation commands listed in `AGENTS.md` → **Development and
validation** that apply before any change is made (tests, lint, build).
Commands that only apply to files you will change, such as
`validate_sop.py <file>`, have nothing to check yet: list them as "not
applicable at baseline".

Write `output/scratchpad/<project>/baseline.md` in the workspace, where
`<project>` is the branch slug (the same name `code-assist` will use):

```markdown
# Baseline: <branch>

- Path: <absolute workspace path>
- Branch: <branch> (base origin/main at <full SHA>)
- Date: <ISO 8601>

| Command | Exit code | Result |
| --- | --- | --- |
| <command> | <code> | <pass, or failing items> |

Pre-existing failures: <list, or "none">
```

If `AGENTS.md` lists no applicable checks, the table is replaced by the
sentence "No automated checks exist." Never write that a suite ran or
passed when it did not.

### 7. Report

Tell the user, in this order:

- workspace path and branch;
- base SHA (`git rev-parse origin/main`);
- setup run, or "no setup step";
- baseline summary, plus "Pre-existing failures: …" if there are any;
- the baseline file's path.

If baseline checks fail, ask whether to proceed or investigate first.

### 8. Hand off

When the work comes from an issue, claim it on the project board: assign
the issue to the git user (`gh issue edit <n> --add-assignee @me`) and set
its Status to **In Progress**, with the commands in
`docs/process/project-board.md`. If `gh` is not authenticated, say that the
issue is not claimed.

Then continue with the change work (`agent-sop` `code-assist` or the task
itself). A worktree created here is removed with `git worktree remove` once
its branch is merged or abandoned, and only with the user's agreement.

## Outputs

- A worktree under `.worktrees/<slug>/` branched from `origin/main`, with a
  branch named `<type>/<slug>[-<issue>]` checked out inside it.
- `output/scratchpad/<project>/baseline.md` (Git-ignored).

## Common rationalisations

| Excuse | Reality |
| --- | --- |
| "I'm obviously not in a worktree." | Harness worktrees and submodules both fool a glance. Run step 1. |
| "I can't read the issue, so I can't set up." | `create-branch` reads the issue type; pass it the number and let it do that work. |
| "I'll stash their changes and put them back." | The stash stack is shared and pops go wrong. Use a worktree. |
| "Other branches here use another pattern." | Harness-made branches are not the convention. Rename them before the first push (step 1). |
| "No tests exist, so there's no baseline." | Write the file and say "No automated checks exist." |
| "Branching from where I am is fine." | Fetch and branch from `origin/main`. |

## Red flags

Stop and go back a step if you notice any of these:

- about to run `git worktree add` without having run step 1;
- about to run `git stash`, `git reset`, `git checkout -- <file>` or
  `git clean` on changes you did not make;
- creating a branch without an issue number — invoke `issue-create` first if one is missing;
- naming a branch manually instead of invoking `create-branch`;
- invoking `create-branch` before the worktree exists — resolve the name first, create the worktree, then invoke it from inside;
- skipping the worktree and working in the main checkout for any reason;
- a base other than a freshly fetched `origin/main` that the user did not
  ask for;
- editing files before `baseline.md` exists.

## Provenance

Adapted from the `using-git-worktrees` skill in
https://github.com/obra/superpowers, path `skills/using-git-worktrees/`,
commit `2ce8aa15d05bd57213e6f746f953aafb7ded7a8b`, MIT License, Copyright
(c) 2025 Jesse Vincent. See `LICENSE`. Ingenious kept isolation detection with
the submodule guard, preferring the agent's own worktree tool and the
clean-baseline step. It added mandatory worktree creation from `origin/main`,
the branch naming convention, the baseline file, and reading setup and checks
from `AGENTS.md` in place of the generic multi-language setup list.
