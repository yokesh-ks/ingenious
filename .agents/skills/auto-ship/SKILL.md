---
name: auto-ship
description: Use when you want to build a GitHub Epic or Story end-to-end automatically. For an Epic, classifies stories as parallel/sequential/blocked, manages an epic feature branch, runs story sessions in the right order and concurrency, validates each PR, opens an epic PR, and reports a summary. For a Story, claims the issue, builds it using the standard pipeline, opens a PR with auto-merge enabled, and stewards the PR through CI and review until it merges or closes.
license: Apache-2.0
compatibility: Requires the GitHub CLI (gh), git and Python 3.
metadata:
  context: fork
---

# auto-ship

Build a GitHub Epic or Story end-to-end. Pass an **Epic** issue number to
orchestrate all of its stories; pass a **Story** issue number to build that
one story. The skill auto-detects the issue type from its labels.

**Core rule:** GitHub auto-merge is the merge gate for story PRs. The
epic PR is never merged by this skill — that gate stays with the
maintainer (Principle IV).

## When not to use it

- You are already mid-implementation on a branch — carry on with
  `agent-sop` → `verify-before-done` → `change-review` → `branch-finishing`.
- The Epic has no unassigned **Todo** stories and you passed an epic number.
- The story requires a design decision that is not yet made — stop at
  `pdd` output and wait for the maintainer.

## Invoking

```
/auto-ship <issue-number>            # epic or story — auto-detected
/auto-ship <issue-number> --base <branch>   # story targeting a custom base
```

Flags:

| Flag | Applies to | Meaning |
| --- | --- | --- |
| `--base <branch>` | Story | Open the PR against this branch instead of `main` |
| `--dry-run` | Epic | Print the execution plan and exit; write nothing |
| `--max-parallel <n>` | Epic | Cap concurrent story sessions (default: 3) |
| `--skip-epic-pr` | Epic | Skip opening the epic-level PR at the end |

For scheduled pickup:

```
/schedule every 1h /auto-ship <issue-number>
```

---

## Epic workflow

Runs when the issue has the `epic` label.

### E1. Read the epic

```bash
R=yokesh-ks/ingenious
gh issue view <epic> --repo "$R" \
  --json number,title,body,labels,state,subIssues
```

Confirm the issue is labelled `epic` and is open. If it is closed, stop
and report.

### E2. Load all stories

```bash
gh issue list --repo "$R" --state open \
  --json number,title,labels,assignees,projectItems \
  --jq '[.[] | select(.labels[].name == "story")]'
```

Cross-reference with the epic's `subIssues`. Keep only sub-issues of this
epic. If none are open and in Todo, stop and report.

### E3. Classify stories

For each open **Todo** story:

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

### E4. Set up the epic feature branch

Delegate to `create-branch`, passing the epic issue number and
`origin/main` as the source. The resulting branch name will be
`epic/<epic-number>`.

If the branch already exists, check it out and rebase onto `origin/main`:

```bash
git fetch origin
git rebase origin/main
git push -u origin epic/<epic>          # or --force-with-lease after rebase
```

### E5. Run parallel stories

For each **Parallel** story invoke the story workflow (§ Story workflow
below) targeting the epic feature branch:

```
/auto-ship <story> --base epic/<epic>
```

Run up to `--max-parallel` sessions concurrently. When a session finishes
(PR merged into the epic branch), immediately start the next available
story.

Track each session:

| Story | Branch | PR | Status |
| --- | --- | --- | --- |
| #<A> | `feat/slug-<A>` | #<PA> | merged ✅ |
| #<B> | `feat/slug-<B>` | #<PB> | in-progress … |

### E6. Run sequential stories

Wait until every story a sequential story depends on has its PR merged
into the epic feature branch, then start `auto-ship <story> --base epic/<epic>`.

If a dependency PR is closed rather than merged, post a comment on the
blocked story, label it `needs-decision`, and report the gap.

### E7. Epic-level validation

After all Parallel and Sequential story PRs are merged:

1. Rebase `epic/<epic>` onto `origin/main`:

   ```bash
   git fetch origin
   git rebase origin/main
   git push --force-with-lease
   ```

2. Run the full check suite and show output verbatim (Principle III):

   ```bash
   bash scripts/check-all.sh
   ```

   On failure, run `pr-heal` on the epic branch's PR, then re-run.

3. Run `verify-before-done` using the epic's done-when checks.

4. Run `pr-gate`. On `BLOCKED` or `ESCALATION`, post failures as a
   pinned comment on the epic issue and halt for maintainer input.

### E8. Open the epic PR (unless `--skip-epic-pr`)

Run `branch-finishing` on `epic/<epic>`:

- Title: `[#<epic>]: <epic title>`
- Base: `main`
- Body: execution summary (§ E9) + link to epic issue.
- Do **not** enable auto-merge — the maintainer merges it manually.

### E9. Report completion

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

Post this as a comment on the epic issue. Write a local copy to
`output/scratchpad/<project>/epic-<N>-summary.md`.

---

## Story workflow

Runs when the issue has the `story` label (or any non-epic type), and also
when the epic workflow invokes `auto-ship <story> --base epic/<epic>`.

### S1. Find the story

If called from the epic workflow, the story number is already known. Skip
to S2.

If called with a bare epic number and no `--base` (legacy single-story
mode), run the picker script to find the next claimable story:

```bash
python3 .agents/skills/auto-ship/scripts/pick_issue.py <epic-issue-number>
```

The script prints `<number> <title>` for the first unassigned, unblocked
**Todo** story that references the Epic, or exits 1 with "No claimable
stories found." If it exits 1, stop and report.

### S2. Claim and set up the workspace

Run `workspace-setup` for the story. It will:
- Create the branch (`feat/slug-<number>` or appropriate type).
- Record the baseline.
- Assign the issue and move it to **In Progress** on the project board.

### S3. Build

Run `agent-sop` using the story's acceptance criteria:

- If no prior `pdd` output under `output/planning/`: run `pdd` first,
  then `code-task-generator`, then `code-assist`.
- If `pdd` output exists: run `code-task-generator` then `code-assist`.
- Run `plan-analysis` after `code-task-generator` and before `code-assist`.

### S4. Verify

Run `verify-before-done`. Do not proceed until it passes with real command
output. Fix any failures before moving on.

### S5. Review

Run `change-review` (request mode). Address any Critical or Important
findings before moving to S6.

### S6. Run the PR gate

Run `pr-gate`. Do not proceed until it returns `READY`. On `BLOCKED`, fix
failures and re-run. On `ESCALATION`, post the unfixable failures as a
comment on the story issue and halt for maintainer input.

### S7. Open the PR

Run `branch-finishing` and choose **Push and open a PR**. Pass `--base
<branch>` if set. The skill will scan for AI attribution, create the PR
linked to the story issue, and add it to project board 34.

### S8. Enable auto-merge

Immediately after the PR URL is printed:

```bash
gh pr merge --auto --squash
```

Print: "Auto-merge enabled. PR will merge once CI is green and a human
approves."

If `gh pr merge --auto` fails (auto-merge not enabled on the repo), print
the error and fall through to steward-only mode.

#### CI failure after human approval

When a fix is pushed after a human has already approved, post:

> CI failed after your approval was recorded. I've pushed a fix and
> re-enabled auto-merge. Please re-approve once CI is green.

Then re-run `gh pr merge --auto --squash`.

### S9. Watch the PR

Invoke `steward` on the now-open PR. It will monitor CI and review
comments for up to 7 days or until the PR is merged or closed. The
steward does **not** merge the PR.

### S10. Report completion

Report:

- Final state (merged / closed).
- Commit SHA or closure reason.
- Story issue status (should be **Done** via project board automation).
- Whether the Epic has remaining open stories.

---

## Edge cases

| Situation | Action |
| --- | --- |
| Story needs a decision (`needs-decision` label) | Stop after `pdd`, post findings, wait for maintainer |
| Story is blocked (`blocked` label) | Skip it; pick the next unblocked one |
| `pdd` reveals scope outside the PRD | Stop, update the PRD first (Principle I) |
| Auto-merge not supported by the repo | Steward posts a "ready to merge" comment when CI + approval are met |
| Epic has no open stories | Report and exit |
| Epic is not yet refined (`Refined: no`) | Stop; run `roadmap-planning` Mode B to create stories first |
| Dependency PR rejected (closed without merge) | Label dependent story `needs-decision`, report, continue others |
| Epic branch rebase conflict | Stop, report the conflict and the conflicting files; do not force-push without resolving |
| `--max-parallel 1` | Runs all stories sequentially in dependency order |
| All stories are blocked | Report and exit without touching any branch |

## Outputs

**Epic run:**
- `epic/<epic>` branch with all story PRs merged in.
- An epic-level PR open against `main` (unless `--skip-epic-pr`).
- Each story moved to **Done** on the project board.
- An execution summary comment on the epic issue.
- `output/scratchpad/<project>/epic-<N>-summary.md`.

**Story run:**
- A merged PR (or a PR open and watched by `steward`).
- Story issue moved to **Done** on the project board.
- `output/scratchpad/<project>/baseline.md` (from `workspace-setup`).
- A comment on the story issue with the PR link.

## Gotchas

- **Never merge the epic PR.** The epic PR waits for the maintainer. `auto-ship` enables GitHub auto-merge on story PRs only; the epic-level merge is a human gate (Principle IV).
- **Parallel story sessions share hot files.** Stories that touch `AGENTS.md`, `docs/PRD.md`, `server/crates/api-types/src/lib.rs` or `.claude/settings.json` will conflict. Run `dependency-check` before classifying stories as parallel; mark overlapping stories sequential.
- **A failing story blocks the epic.** If a story session's `pr-gate` check is `BLOCKED`, the epic pauses. Use `pr-heal` on the failing PR rather than skipping it or reordering stories.
- **`--dry-run` before large epics.** Pass `--dry-run` on any epic with more than five stories to review the execution plan before sessions start. Reclassify before running.
- **Claimed issues stay claimed.** If the skill is interrupted mid-epic, affected story issues remain assigned and In Progress. Resume by passing the same epic number; do not re-claim stories that already have a PR.
