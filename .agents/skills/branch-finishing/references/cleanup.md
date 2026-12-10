# Clean up (step 9)

The detail behind step 9 of `branch-finishing`. Run only after a successful merge (step 7) or PR creation (step 6), never after "keep as is".

**Only after a successful merge (step 7) or PR creation (step 6).** Never
after "keep as is."

### 9a. Check for uncommitted work

```bash
git status --porcelain
```

If there are uncommitted changes, warn and do not clean up. Ask the user
what to do with them.

### 9b. Remove the worktree (if one was created by `workspace-setup`)

Only if the current directory is a linked worktree (step 2: `GIT_DIR`
differs from `GIT_COMMON`):

```bash
cd "$MAIN_CHECKOUT"
git worktree remove "$WORKTREE_PATH"
```

If removal fails (uncommitted files, in use), report and leave it.

### 9c. Delete the local branch (after merge only)

After a local merge, if the branch is fully merged into `main`:

```bash
git branch -d <branch>
```

Use `-d` (safe delete), never `-D`. If it refuses, the branch is not fully
merged; leave it and tell the user.

After a PR, do not delete the local branch: GitHub deletes it on merge.

### 9d. Never delete unmerged branches

A branch that is not merged into `main` is never deleted without the user
saying so. Even if the PR is open, the branch stays.
