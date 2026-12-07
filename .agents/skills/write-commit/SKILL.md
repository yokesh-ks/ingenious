---
name: write-commit
description: Use when asked to write a commit message, stage changes, or commit. Triggers include "write a commit message", "stage and commit", "commit staged changes", "compose commit". For end-to-end branch landing (verify → review → PR), use `branch-finishing` instead.
license: Apache-2.0
compatibility: Requires git and the GitHub CLI (gh).
---

# Write Commit

Analyze staged and unstaged changes, derive the issue number from the branch,
compose a commit message in the project's required format, then execute the
commit. For full branch landing use `branch-finishing` instead.

## Commit format

This project uses a single required format:

```
[#N]: <subject>
```

- `N` — the GitHub issue number, extracted from the current branch name
- `subject` — imperative mood, ≤ 72 characters, no trailing period

Examples:
```
[#42]: add session resume endpoint
[#17]: fix null pointer in git diff parser
[#335]: add write-commit skill
```

**Only** `[#N]: subject` is accepted. Never use conventional commit
format (`feat:`, `fix:` etc.) — the hook rejects it.

**Never add** `Co-Authored-By` lines for AI assistants. Human
`Co-Authored-By` lines are allowed.

## Workflow

### 1. Resolve the issue number

Extract from the current branch name:

```bash
git branch --show-current
```

Branch names follow `<type>/<issue-number>` (e.g. `feat/42`, `task/335`).
Take the part after the last `/`:

```bash
git branch --show-current | cut -d'/' -f2
```

If the result is not a number, ask the user for the issue number.
Do not guess or omit it.

### 2. Inspect the working tree

```bash
git status --short
git diff --stat
git diff --cached --stat
```

Identify:
- Files already staged
- Files changed but not staged
- Untracked files that belong to the work

If nothing is staged, run `git add -u` to stage all changed tracked files.
Do not add untracked files automatically — only stage files already tracked by Git.

### 3. Compose the subject line

Rules:
- Begin with an imperative verb (add, fix, remove, update, rename, …)
- Describe *what* the change does, not *why*
- ≤ 72 characters total (including the `[#N]: ` prefix)
- No trailing period
- Subject starts with a lowercase imperative verb (e.g. `[#42]: add …`, not `[#42]: Add …`)

### 4. Confirm

Show the composed commit message and the list of staged files, then wait
for the user to approve before proceeding. Do not commit without approval.

```
Staged files:
  <list from git diff --cached --name-only>

Commit message:
  [#N]: <subject>

Proceed? (yes / edit / cancel)
```

If the user asks to edit, update the subject and show the message again.
If the user cancels, stop and report what was staged.

### 5. Execute

Before committing, scan staged file names for secrets:

```bash
git diff --cached --name-only
```

If any staged file is `.env`, `*.pem`, `*.key`, `id_rsa`, `credentials.*`
or similar, stop immediately and warn the user. Do not commit.

Then scan the staged diff for AI attribution patterns:

```bash
git diff --cached | grep -iE "co-authored-by.*(claude|copilot|openai|chatgpt|gemini|anthropic|aider|devin|bot@)|generated with|assisted by the code-assist"
```

If any match is found, stop and report the matching lines. Do not commit.

Then commit:

```bash
git commit -m "[#N]: <subject>"
```

Do not add `--no-verify`. Do not force-skip hooks.

### 6. Verify

```bash
git log --oneline -1
git status --short
```

Show both outputs. The first line must be the new commit in `[#N]: <subject>` form.
Do not claim success until these commands have run and their output is shown.

**Output:** the commit SHA and title from `git log --oneline -1`.

## Red flags

- Proceeding without an issue number.
- Adding AI `Co-Authored-By` lines or attribution phrases.
- Committing without showing the message and waiting for approval first.
- Claiming success without showing `git log --oneline -1` output.
- Using `--no-verify` or any flag that bypasses hooks.

## Acceptance checks

1. The commit title matches `[#N]: <subject>` exactly.
2. The subject is ≤ 72 characters and has no trailing period.
3. The issue number comes from the branch name or the user, never guessed.
4. No staged secrets.
5. `git log --oneline -1` output is shown after the commit.
6. No AI attribution lines in the commit.
