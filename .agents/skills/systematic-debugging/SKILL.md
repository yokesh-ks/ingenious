---
name: systematic-debugging
description: Use when a bug, test failure, CI failure, build break, flaky test, performance regression or unexpected behaviour needs fixing and the root cause is not yet known. Triggers include "debug this", "diagnose", "why is this failing", "it's broken", "this test is flaky", "it got slow", a stack trace or error output pasted with no explanation, and a second fix attempt after the first one did not work.
license: MIT
compatibility: Requires git, Rust (cargo), Node.js with npm and curl.
---

# Systematic debugging

Find the root cause before changing code. A fix made without a reproduction
and a confirmed cause is a guess: it may hide the symptom, move the bug, or
break a sibling caller that shares the same path.

The core of the method is a feedback loop: one command that goes red on this
bug and green once it is fixed. With a tight loop the cause is found by
mechanical steps. Without one, reading code only produces theories.

## When not to use it

- The cause is already known and stated (a typo, a missing import named in
  the error): fix it, then run `verify-before-done`.
- New behaviour, not broken behaviour: use `tdd` or the `agent-sop`
  `code-assist` flow.
- Many CI failures plus review comments on one PR: use `pr-heal`, which
  calls back here for any failure it cannot classify.
- Brainstorming an open design question with no failing behaviour: use
  `adhd`.

## Workflow

### 1. Read the evidence

Read the whole error, stack trace and warning output, not the first line.
Note file paths, line numbers, error codes and the exact command that
failed. Check what changed recently: `git log --oneline -15`,
`git diff origin/main...HEAD --stat`, new dependencies, config edits.

**Redact secrets** before showing any output or captured payload: write
`<REDACTED>` in their place. Keep credentials in environment variables, not
in commands you show.

### 2. Build a feedback loop

Spend most of the effort here. Try, roughly in this order:

1. A failing test at the seam that reaches the bug (`cargo test -p <crate>
   <name>`, `cd apps/web && npx vitest run <file>`).
2. A `curl` script against the running server.
3. A CLI call with a fixture input, diffed against a known-good output.
4. A headless browser script that drives the UI and asserts on the DOM,
   console or network.
5. A replay of a captured request, event log or session log.
6. A throwaway harness that calls the failing function with mocked
   neighbours.
7. A loop over many random inputs for "sometimes wrong" bugs.
8. `git bisect run <script>` when the bug appeared between two known
   commits.
9. A differential run: the same input through the old and new version.
10. As a last resort, a script that walks a human through the manual steps
    and captures what they see.

Then tighten it: make it faster (narrow the test scope), sharper (assert the
exact symptom, not "did not crash") and deterministic (pin time, seed random
numbers, isolate the file system). For flaky bugs the goal is a higher
reproduction rate: loop the trigger, add load, narrow timing windows.

**Done when** you can name one command, have already run it and shown its
output, and it is red on the user's exact symptom, gives the same verdict
each run, finishes in seconds and runs unattended.

If no loop can be built, stop and say so. List what you tried and ask for
access to an environment that reproduces it, a redacted captured artefact
(log, HAR file, session log), or permission to add temporary
instrumentation. Do not move on to hypotheses without a loop.

### 3. Reproduce and minimise

Run the loop and confirm it fails the way the user described, not with a
nearby but different failure: the wrong bug gets the wrong fix. Then cut
inputs, callers, config and steps one at a time, rerunning after each cut,
until every remaining part is needed for the failure.

Compare with working code too. Find a similar path in the codebase that
works and list every difference between it and the broken one, however
small.

### 4. Hypothesise

Write 3 to 5 ranked hypotheses before testing any. Each must make a
prediction: "If X is the cause, changing Y makes the bug disappear."
A hypothesis with no prediction is a hunch; sharpen it or drop it.

Show the ranked list to the user. They often know which one a recent change
points to. Do not block on an answer if they are away.

### 5. Instrument

Each probe tests one prediction and changes one variable. Prefer a debugger
or REPL, then targeted logs at the boundary between components. In a
multi-layer path (web client → API → service → agent → sandbox), log what
enters and leaves each layer once, to find where it breaks, before reading
any single layer in depth.

Tag every temporary log with a unique prefix, for example `[DEBUG-a4f2]`,
so cleanup is one `grep`. For performance regressions, measure a baseline
first and bisect; logs rarely find a slowdown.

### 6. Fix with a regression test

1. Turn the minimised reproduction into a failing test at a seam that
   exercises the real call pattern (see `tdd` for what makes a good seam).
   If no such seam exists, say so: that is itself a finding about the
   architecture.
2. Watch it fail for the right reason.
3. Make one change that addresses the cause, at the point where all
   callers pass through. No unrelated clean-up in the same change.
4. Watch the test pass, then rerun the original loop from step 2.

### 7. Stop after three failed fixes

If a fix does not work, go back to step 4 with what you learned. Count the
attempts. After three, stop fixing. Repeated failures that each surface a
new problem somewhere else point to a design problem, not a missing patch.
Tell the user what you tried, what each attempt showed, and ask whether to
rethink the approach; consider `decision-records` if the answer changes a
recorded choice.

### 8. Clean up and report

- The original loop is green.
- The regression test passes, or the missing seam is written down.
- `grep -rn "DEBUG-a4f2"` (your prefix) finds nothing.
- Throwaway harnesses are deleted or kept under `output/scratchpad/`.
- The confirmed hypothesis goes in the commit or PR body, so the next
  person learns from it.

Run `verify-before-done` before saying the bug is fixed.

## Outputs

- A regression test next to the code it covers (`__tests__/` in
  `apps/web`, `#[cfg(test)]` or `tests/` in `server/`).
- Optional notes in `output/scratchpad/<project>/debug-<slug>.md`
  (Git-ignored).

## Red flags

Stop and go back to step 2 if you catch yourself:

- editing code before a red-capable command exists;
- saying "let me just try" or "it's probably X";
- making several changes and then running the tests once;
- skipping the regression test because the fix "obviously works";
- trying a fourth fix after three failed ones;
- calling a failure environmental or pre-existing without evidence
  (`verify-before-done` covers that claim).

| Excuse | Reality |
| --- | --- |
| "It's a simple bug." | Simple bugs have causes too; the loop is quick for them. |
| "No time for process." | Guess-and-check takes longer than finding the cause once. |
| "I'll write the test after." | A fix with no failing test first may not fix the reported bug. |
| "One more attempt." | After three, the problem is the design, not the patch. |

## Provenance

Adapted from two MIT-licensed skills; see `LICENSE` for both texts.

- `systematic-debugging` in https://github.com/obra/superpowers, path
  `skills/systematic-debugging/`, commit
  `22f0b463e7a5e579904dd6211a520321035526f7`, Copyright (c) 2025 Jesse
  Vincent.
- `diagnosing-bugs` in https://github.com/mattpocock/skills, path
  `skills/engineering/diagnosing-bugs/`, commit
  `f72828b1963140a33111a18bb3c4c64ebac305bc`, Copyright (c) 2026 Matt
  Pocock.

Ingenious kept the feedback-loop-first method, ranked falsifiable
hypotheses, tagged debug logs and the three-fix stop. It dropped the
supporting technique files and plugin cross-references, and wired the
workflow to `tdd`, `verify-before-done`, `pr-heal` and the repository's own
test commands.
