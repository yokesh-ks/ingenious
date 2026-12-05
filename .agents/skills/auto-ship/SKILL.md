---
name: auto-ship
description: Use when you want to automatically pick up the next story from an Epic and drive it end-to-end: claim the issue, build it, open a PR with auto-merge enabled, then watch CI and review comments until the branch lands or is closed.
---

# auto-ship

Pick the next claimable story from a given Epic, build it using the
standard skill pipeline, open a pull request with GitHub auto-merge
enabled, and steward the PR through CI and review until it merges or
closes.

**Core rule:** GitHub auto-merge is the merge gate. The agent enables it;
a human's approval (plus CI green) triggers the actual merge. The agent
never merges directly (Principle IV).

## When not to use it

- You are already mid-implementation on a branch — carry on with
  `agent-sop` → `verify-before-done` → `change-review` → `branch-finishing`.
- The Epic has no unassigned **Todo** stories — nothing to pick up.
- The story requires a design decision that is not yet made — stop at
  `pdd` output and wait for the maintainer.

## Invoking

```
/auto-ship <epic-issue-number>
```

For fully automated pickup on a schedule, combine with the `schedule`
skill:

```
/schedule every 1h /auto-ship <epic-issue-number>
```

## Workflow

### 1. Find the next story

Run the picker script:

```bash
bash .agents/skills/auto-ship/scripts/pick-issue.sh <epic-issue-number>
```

The script prints `<number> <title>` for the first unassigned, unblocked
**Todo** story that references the Epic, or exits 1 with "No claimable
stories found." If it exits 1, stop and report.

### 2. Claim and set up the workspace

Run `workspace-setup` for the picked issue. It will:
- Create the branch (`feat/slug-<number>` or appropriate type).
- Record the baseline.
- Assign the issue and move it to **In Progress** on the project board.

### 3. Build

Run `agent-sop` using the story's acceptance criteria:

- If the story has no prior `pdd` output under `output/planning/`:
  run `pdd` first, then `code-task-generator`, then `code-assist`.
- If `pdd` output already exists: run `code-task-generator` then
  `code-assist` directly.
- Run `plan-analysis` after `code-task-generator` and before `code-assist`
  to check for gaps.

### 4. Verify

Run `verify-before-done`. Do not proceed until it passes with real command
output. If checks fail, fix them before moving on.

### 5. Review

Run `change-review` (request mode). Address any Critical or Important
findings before moving to step 6.

### 6. Run the PR gate

Run `pr-gate`. Do not proceed until it returns `READY`. On `BLOCKED`,
fix the reported failures and re-run. On `ESCALATION`, post the
unfixable failures as a comment on the story issue and halt for
maintainer input.

### 7. Open the PR

Run `branch-finishing` and choose **Push and open a PR**. The skill will:
- Scan for AI attribution and conventional title.
- Create the PR linked to the story issue.
- Add the PR to project board 34.

### 8. Enable auto-merge

Immediately after the PR URL is printed, enable GitHub's native auto-merge:

```bash
gh pr merge --auto --squash
```

This arms the PR so that GitHub merges it automatically the moment:
- All required CI status checks pass, **and**
- At least one human has approved the PR.

Print: "Auto-merge enabled. PR will merge once CI is green and a human
approves."

If `gh pr merge --auto` fails (auto-merge not enabled on the repo),
print the error and fall through to steward-only mode: the steward
will post a comment when both conditions are met.

#### CI failure after human approval

When the agent pushes a fix commit after a human has already approved,
GitHub dismisses the approval (if "Dismiss stale reviews on push" is
on). Post a comment on the PR:

> CI failed after your approval was recorded. I've pushed a fix and
> re-enabled auto-merge. Please re-approve once CI is green.

Then re-run `gh pr merge --auto --squash`.

### 9. Watch the PR

Invoke `steward` on the now-open PR. It will:
- Monitor CI — diagnose and fix failures, push fixes, re-verify.
- Monitor review comments — use `address-pr-comments` to triage, fix
  and reply in-thread.
- Run for up to 7 days or until the PR is merged or closed.

The steward does **not** merge the PR; GitHub auto-merge does.

### 10. Report completion

When the PR is merged or closed, report:

- Final state (merged / closed).
- Commit SHA or closure reason.
- Story issue status (should be **Done** via project board automation).
- Whether the Epic has remaining open stories.

If stories remain, suggest: "Run `/epic-steward <epic>` again to pick
the next story."

## Edge cases

| Situation | Action |
| --- | --- |
| Story needs a decision (`needs-decision` label) | Stop after `pdd`, post findings, wait for maintainer |
| Story is blocked (`blocked` label) | Skip it; pick the next unblocked one |
| `pdd` reveals scope outside the PRD | Stop, update the PRD first (Principle I) |
| Auto-merge not supported by the repo | Steward posts a "ready to merge" comment when CI + approval are met |
| Epic has no open stories | Report and exit |

## Outputs

- A merged PR (or a PR open and watched by `steward`).
- Story issue moved to **Done** on the project board.
- `output/scratchpad/<project>/baseline.md` (from `workspace-setup`).
- A comment on the story issue with the PR link.
