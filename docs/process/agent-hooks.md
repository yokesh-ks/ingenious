# Agent pre-execution hooks

Hooks that catch process violations **before** a command runs, so the agent
corrects itself immediately instead of failing at the git hook or in CI.
They are an optional layer on top of the git hooks (B1) and the permission
deny rules (B3), which remain the actual enforcement.

The four hooks below are specified in an agent-agnostic way. The Claude Code
adapter is wired in `.claude/settings.json` and `.claude/hooks/`; see the
**Porting to another agent** section for how to implement them elsewhere.

## Overview

| Hook | Event | Script | Blocking? |
| --- | --- | --- | --- |
| Commit guard | `PreToolUse` (Bash) | `.claude/hooks/commit-guard.sh` | Yes (deny) |
| Main-branch guard | `PreToolUse` (Bash) | `.claude/hooks/main-guard.sh` | Yes (deny) |
| Bypass guard | `PreToolUse` (Bash) | `.claude/hooks/bypass-guard.sh` | Yes (deny) |
| Branch-drift hook | `PreToolUse` (Bash) | `.claude/hooks/branch-drift-hook.sh` | No (advisory) |
| CI-gate hook | `PreToolUse` (Bash) | `.claude/hooks/ci-gate-hook.sh` | Yes (deny) |
| Verify gate | `Stop` | `.claude/hooks/verify-nudge.sh` | Conditional (see below) |

All hooks **fail open**: if they cannot parse the command, find `jq`, or
read a required file, they exit without blocking and log the reason to
stderr. Enforcement still happens in the git hooks and CI.

## Hook details

### Commit guard

**Trigger:** `git commit`, `gh pr create`, `gh pr edit`.

**What it checks:** Runs the shared `ig_attribution_hits` function from
`.githooks/lib/checks.sh` against the full command text. Any match on the
patterns in `.githooks/ai-attribution-patterns.txt` triggers a deny.

**Deny message example:**

```
AI attribution blocked (AGENTS.md Principle VII). Remove these lines:
  > Co-Authored-By: Claude <noreply@anthropic.com>
```

**`if` conditions:** `Bash(git commit *)`, `Bash(gh pr create *)`,
`Bash(gh pr edit *)`.

### Main-branch guard

**Trigger:** `git commit`, `git push`.

**What it checks:** Reads the branch of the folder the command runs in
(the hook payload's `cwd`, so a worktree on a feature branch is not
mistaken for the main checkout the harness started in) with
`git -C <cwd> symbolic-ref --short HEAD`. If the branch is `main` or
`master`, it denies the command.

**Deny message example:**

```
Working on 'main' is blocked. Use workspace-setup to create a branch
(see .agents/skills/workspace-setup/).
```

**`if` conditions:** `Bash(git commit *)`, `Bash(git push *)`.

### Bypass guard

**Trigger:** any Bash command containing `--no-verify`,
`-c core.hooksPath=`, or `-n` (including combined forms such as `-nm`)
on `git commit`.

**What it checks:** Pattern-matches the command text for hook-bypass
flags. The deny rules in `.claude/settings.json` cover the same flags
but emit a generic block; the hook provides a clearer, contextual message.

**Deny message example:**

```
--no-verify skips the project's git hooks. Remove it; the hooks enforce
commit conventions and attribution rules (AGENTS.md Principle VII).
```

**`if` conditions:** `Bash(*--no-verify*)`, `Bash(*-c core.hooksPath=*)`,
`Bash(git commit *-n*)`.

### Branch-drift hook

**Trigger:** `git commit`.

**What it checks:** Counts the commits the current branch is ahead of its
base ref (the nearest `feature/<n>` branch, or `origin/main` as fallback).
If the count meets or exceeds `BRANCH_DRIFT_THRESHOLD` (default: 20),
emits an advisory suggesting a rebase.

**Advisory message example:**

```
Branch-drift warning: feat/slug-318 is 23 commits ahead of origin/main
(threshold: 20). Consider rebasing onto origin/main before the diff grows
harder to merge. Run: git rebase origin/main
```

**Never blocks.** Always exits 0. The reminder is delivered via
`hookSpecificOutput.additionalContext`.

**`if` condition:** `Bash(git commit *)`.

### CI-gate hook

**Trigger:** `gh pr create`.

**What it checks:** Uses `gh pr list --head <branch>` to look for an
existing PR on the current branch. If one is found and its
`statusCheckRollup` contains any `FAILURE` or `TIMED_OUT` conclusion,
denies the new PR creation.

**Deny message example:**

```
CI is failing on the existing PR (#42) for branch feat/slug-318. Fix CI
before opening another PR. Run: gh pr view 42 --web  or
gh run list --branch feat/slug-318
```

**Exits 2 (deny)** when an existing PR has failing CI. Fails open on any
`gh` or `jq` error.

**`if` condition:** `Bash(gh pr create *)`.

### Verify gate (Stop hook)

**Trigger:** the agent is about to stop (end of turn).

**What it checks:** If `git diff` or `git status` shows tracked file
changes **and** the session transcript contains no verification command
(`scripts/check-all.sh`, `verify-before-done`, `validate-sop.sh`,
`test-hooks.sh`, or individual `check-*.sh` scripts):

- **Blocking path** (when `output/scratchpad/` exists): exits 2 with a
  deny message. The agent must run verification before it can stop.
- **Advisory path** (when `output/scratchpad/` does not yet exist):
  exits 0 with `hookSpecificOutput.additionalContext` as a reminder only.

The advisory path preserves backward compatibility with sessions that
pre-date `verify-before-done` and have no scratchpad directory.

**Deny message (blocking path):**

```
Files were modified but no verification evidence exists. Run
scripts/check-all.sh (or invoke verify-before-done) and ensure
output/scratchpad/ has a baseline before claiming completion.
```

**Advisory message (legacy path):**

```
Files were modified but no verification command ran. Run
scripts/check-all.sh or invoke verify-before-done before claiming
completion.
```

## Configuration

The hooks are registered in `.claude/settings.json` under the `hooks` key.
Each `PreToolUse` entry uses an `if` condition to filter which Bash
commands trigger it, and all scripts use `${CLAUDE_PROJECT_DIR}` so they
resolve correctly regardless of the working directory.

## Dependencies

- **`jq`** — all hook scripts use it to parse the JSON input from stdin
  and to produce JSON output. If `jq` is not found, the hook fails open.
- **`.githooks/lib/checks.sh`** — the commit guard sources this library
  for `ig_attribution_hits`. The pattern file
  `.githooks/ai-attribution-patterns.txt` is read through it.

## Porting to another agent

Each hook can be reimplemented for any coding agent that supports
pre-execution hooks. The table below lists the trigger, input and decision
for each hook.

| Hook | Trigger | Input | Decision |
| --- | --- | --- | --- |
| Commit guard | Before running a shell command that starts with `git commit`, `gh pr create` or `gh pr edit` | The full command string | **Block** if `ig_attribution_hits` (from `.githooks/lib/checks.sh`) returns any matches against the command text. Report the matched lines. |
| Main-branch guard | Before running a shell command that starts with `git commit` or `git push` | The git branch of the folder the command runs in, not the folder the hook starts in (`git -C <cwd> symbolic-ref --short HEAD`) | **Block** if the branch is `main` or `master`. Suggest `workspace-setup`. |
| Bypass guard | Before running a shell command containing `--no-verify`, `-c core.hooksPath=`, or `-n` on a `git commit` | The full command string | **Block** unconditionally (the trigger conditions are the violation). Explain why the flag is not allowed. |
| Branch-drift hook | Before running `git commit` | The working directory; compute `git rev-list --count <base>..<branch>` | **Advisory only** (never block). If count ≥ `BRANCH_DRIFT_THRESHOLD` (default 20), remind the agent to rebase. |
| CI-gate hook | Before running `gh pr create` | The working directory; run `gh pr list --head <branch> --state open` | **Block** if an existing PR on the branch has failing CI (`FAILURE` or `TIMED_OUT` in `statusCheckRollup`). |
| Verify gate | When the agent is about to finish / stop | Git diff/status and the session transcript; `output/scratchpad/` existence | **Block** (exit 2) when `output/scratchpad/` exists and no verification evidence is found. **Advisory** (exit 0) when the scratchpad directory does not yet exist. |

### Reimplementation notes

1. The commit guard **must** call `ig_attribution_hits` from
   `.githooks/lib/checks.sh` (or source the function directly). Do not
   duplicate the pattern list — it is maintained in
   `.githooks/ai-attribution-patterns.txt`.
2. All hooks must fail open: if they cannot parse input or a dependency is
   missing, they must allow the command and log a warning.
3. The verify nudge blocks (exit 2) only when `output/scratchpad/` exists
   and no verification evidence is found in the transcript or scratchpad.
   It must still exit 0 (advisory) when the scratchpad directory does not
   yet exist, to preserve backward compatibility with pre-verify sessions.
