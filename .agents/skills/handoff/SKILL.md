---
name: handoff
description: Use when work stops before it is done and another agent or a later session must pick it up, such as "hand this off", "write a handoff", "I'm pausing this", "save where we are", "summarise this session for the next agent", a session nearing its context limit, or switching agents mid-story.
license: MIT
compatibility: Requires git and the GitHub CLI (gh).
---

# Handoff

Compact the current session into what the next agent needs to continue,
and nothing it can find for itself. A good handoff lets a fresh agent take
the next step within minutes; a bad one makes it redo the investigation or
trust state that has since changed.

Ingenious has two handoff forms, and this skill writes both from the same
facts:

- the **handoff comment** on the issue, in the template from
  [`docs/process/working-agreements.md`](../../../docs/process/working-agreements.md)
  §3, which the working agreements require when pausing a claimed issue;
- a longer **handoff document** for the next agent's context, when the
  comment is not enough.

## When not to use it

- The work is finished: use `verify-before-done` and `branch-finishing`.
- A quick note to yourself within the same session.

## Workflow

### 1. Gather the state, fresh

Run, do not recall: `git status --short`, `git branch --show-current`,
`git log --oneline origin/main..HEAD`, and the last check you ran with its
result. If no check ran since the last edit, say "not run".

### 2. Write the handoff document

Save it to `output/scratchpad/<project>/handoff-<ISO date>.md` (Git-ignored),
not to a tracked file. Contents:

- **Written at** (date and time), and a line telling the next agent that
  every statement was true then and must be checked before acting on it.
- **Goal:** the issue number and the one-sentence aim.
- **Done:** what is finished, with file paths.
- **State:** branch, uncommitted files, last check and its output line.
- **Left:** the remaining steps, in order.
- **Decisions and dead ends:** what was decided and why, and what was
  tried and did not work, so it is not tried again.
- **Open questions** for the maintainer.
- **Next step:** the single next action.
- **Suggested skills:** which project skills the next agent should load
  (for example `systematic-debugging`, `verify-before-done`).

Point to existing material by path or URL (PRD sections, ADRs, issues,
plans in `output/planning/`, commits) instead of copying it.

Redact secrets, tokens and personal data.

### 3. Post the handoff comment

Fill the working-agreements template from the same facts and show it to
the maintainer. Post it on the issue (`gh issue comment <N> --body-file
<file>`) only with their yes, because it is public. Keep the issue **In
Progress** if paused, or move it to **Todo** if abandoned (see
`docs/process/project-board.md`).

If the maintainer names what the next session is for, shape both documents
around that focus.

## Outputs

- `output/scratchpad/<project>/handoff-<date>.md`.
- A handoff comment on the issue, once approved.

## Red flags

- State written from memory rather than from commands run now.
- Pasting whole plans, diffs or logs that already live somewhere.
- "Tests pass" with no command and output line.
- Posting the comment without the maintainer's yes.

## Provenance

Adapted from `handoff` in https://github.com/mattpocock/skills, path
`skills/productivity/handoff/`, commit
`f72828b1963140a33111a18bb3c4c64ebac305bc`, MIT License, Copyright (c) 2026
Matt Pocock. See `LICENSE`. Ingenious kept the dated, check-before-trusting
document, references over copies, suggested skills and redaction. It moved
the file into `output/scratchpad/`, added the working-agreements handoff
comment and board status, and made the state come from fresh commands.
