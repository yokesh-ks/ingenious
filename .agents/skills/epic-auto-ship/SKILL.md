---
name: epic-auto-ship
description: Use when you want to orchestrate the complete development lifecycle of a GitHub Epic — classifying its stories as parallel, sequential, or blocked; managing a feature branch per epic and task branches per story; running parallel or sequential build sessions; validating each story PR; merging into the epic feature branch; and reporting an execution summary. Does not merge the epic branch into main.
license: MIT
---

# epic-auto-ship

Orchestrate the complete development lifecycle of a GitHub Epic. Lifts
`auto-ship` (story-level) to Epic level: classify all open stories, build
them in the right order and concurrency, validate each PR, merge into the
epic feature branch, and report throughout.

**Core rule:** The epic feature branch is never merged into `main` by this
skill. That gate stays with the maintainer (Principle IV). `gh pr merge
--auto` is set on individual story PRs (targeting the epic branch) so that
human approval plus CI green triggers each merge automatically.

## When not to use it

- The epic has no unassigned **Todo** stories — nothing to build.
- You are already mid-implementation on a story — carry on with
  `auto-ship` or `agent-sop` → `verify-before-done` → `change-review` →
  `branch-finishing`.
- The epic has a `needs-decision` open question that blocks all stories.
- Only one story remains — use `auto-ship` directly.

## Invoking

```
/epic-auto-ship <epic-issue-number>
```

Flags:

| Flag | Meaning |
| --- | --- |
| `--dry-run` | Print the execution plan and exit; write nothing |
| `--max-parallel <n>` | Cap concurrent sessions (default: 3) |
| `--skip-epic-pr` | Skip opening the epic-level PR at the end |

## Workflow

### 1. Read the epic

```bash
R=yokesh-ks/ingenious
gh issue view <epic> --repo "$R" \
  --json number,title,body,labels,state,subIssues
```

Confirm the issue is labelled `epic` and is open. If it is closed, stop
and report.

### 2. Load all stories

```bash
gh issue list --repo "$R" --state open \
  --json number,title,labels,assignees,projectItems \
  --jq '[.[] | select(.labels[].name == "story")]'
```

Cross-reference with the epic's `subIssues`. Keep only sub-issues of this
epic. If none are open and in Todo, stop and report.

### 3. Classify stories

For each open **Todo** story with no open `blocked` label:

| Class | Condition |
| --- | --- |
| **Blocked** | Has `blocked` label or lists `Blocked by #<open>` in its body |
| **Parallel** | No dependency on another open story; can start immediately |
| **Sequential** | Depends on at least one other open story |

Print the classification table. In `--dry-run`, stop here.

```
Epic #<N>: <title>
══════════════════════════════════════════════════
Parallel (can start now)
  #<A> <title>
  #<B> <title>
Sequential (wait for dependency)
  #<C> <title>  — after #<A>
Blocked (needs human)
  #<D> <title>  — blocked by #<E> (open)
══════════════════════════════════════════════════
```

### 4. Set up the epic feature branch

Delegate to `create-branch`, passing the epic issue number and `origin/main`
as the source. `create-branch` discovers the issue type (which should be
`epic`), normalises it to a slug, validates the branch name and checks out
the branch. The resulting branch name will be `epic/<epic-number>`.

If the branch already exists, `create-branch` will report it; check it out
and rebase onto `origin/main`:

```bash
git fetch origin
git rebase origin/main
```

Then push (or push with `--force-with-lease` after a rebase):

```bash
git push -u origin epic/<epic>
```

### 5. Run parallel stories

For each **Parallel** story, invoke `auto-ship` targeting the epic feature
branch instead of `main`. Pass `--base epic/<epic>` so that
`branch-finishing` opens the story PR against that branch:

```bash
/auto-ship <story> --base epic/<epic>
```

Run up to `--max-parallel` sessions at the same time. When a parallel
session finishes (PR merged into the epic branch), immediately start the
next available story.

Track each session:

| Story | Branch | PR | Status |
| --- | --- | --- | --- |
| #<A> | `feat/slug-<A>` | #<PA> | merged ✅ |
| #<B> | `feat/slug-<B>` | #<PB> | in-progress … |

### 6. Run sequential stories

For each **Sequential** story, wait until every story it depends on has
its PR merged into the epic feature branch, then start `auto-ship` with
`--base epic/<epic>`.

If a dependency PR is closed rather than merged (rejected), post a comment
on the blocked story and label it `needs-decision`. Do not start it
automatically; report the gap.

### 7. Epic-level validation

After all Parallel and Sequential story PRs are merged into the epic
feature branch:

1. Rebase `epic/<epic>` onto `origin/main` to pick up any main-branch
   changes:

   ```bash
   git fetch origin
   git rebase origin/main
   git push --force-with-lease
   ```

2. Run the full check suite:

   ```bash
   bash scripts/check-all.sh
   ```

   Show the output verbatim (Principle III). If checks fail, run `pr-heal`
   on the epic branch's PR to fix them (do not create another story), then
   re-run this step.

3. Run `verify-before-done` on the epic itself, using the epic's
   done-when checks as acceptance criteria.

4. Run `pr-gate` on the epic feature branch. Do not proceed until it
   returns `READY`. On `BLOCKED` or `ESCALATION`, post the failures
   as a pinned comment on the epic issue and halt for maintainer input.

### 8. Open the epic PR (unless `--skip-epic-pr`)

Run `branch-finishing` on `epic/<epic>`:

- Title: `[#<epic>]: <epic title>`
- Base: `main`
- Body: execution summary (see below) + link to epic issue.
- Do **not** enable auto-merge on the epic PR — the maintainer merges
  it manually.

### 9. Report completion

Print the execution summary:

```
══════════════════════════════════════════════════
Epic #<N> execution summary
══════════════════════════════════════════════════
Stories built:   <k> of <n> open stories
Stories skipped: <m> blocked stories (needs human)
Epic branch:     epic/<N>
Epic PR:         #<PE> — <url>

Stories
  #<A> <title>  PR #<PA> merged ✅
  #<B> <title>  PR #<PB> merged ✅
  #<C> <title>  blocked ⏸  — #<D> open
Checks:          scripts/check-all.sh ✅ (<timestamp>)
══════════════════════════════════════════════════
Next step: review epic PR #<PE> and merge when ready.
```

Post this as a comment on the epic issue.

## Edge cases

| Situation | Action |
| --- | --- |
| Story needs a decision (`needs-decision` label) | Skip it; add it to the blocked list in the report |
| Dependency PR rejected (closed without merge) | Label dependent story `needs-decision`, report, continue others |
| `pdd` output missing for a story | Run `pdd` first inside `auto-ship`; epic session waits for the design decision |
| Epic branch rebase conflict | Stop, report the conflict and the conflicting files; do not force-push without resolving |
| `--max-parallel 1` | Runs all stories sequentially in dependency order |
| All stories are blocked | Report and exit without touching any branch |
| Epic is not yet refined (`Refined: no`) | Stop; run `roadmap-planning` Mode B to create stories first |

## Outputs

- `epic/<epic>` branch with all story PRs merged in.
- An epic-level PR open against `main` (unless `--skip-epic-pr`).
- Each story moved to **Done** on the project board.
- An execution summary comment on the epic issue.
- `output/scratchpad/<project>/epic-<N>-summary.md` (from this run, Git-ignored).

## Provenance

Adapted from the `auto-ship` and `workspace-setup` patterns in
https://github.com/obra/superpowers, MIT License, Copyright (c) 2024
obra. See `LICENSE`. Ingenious added Epic-level orchestration, the parallel/sequential
classifier, the `epic/<epic>` branch lifecycle, and the execution summary;
the `auto-ship` invocation and steward loop follow the original pattern.
