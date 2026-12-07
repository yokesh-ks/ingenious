---
name: create-branch
description: "Use when asked to create, prepare, or switch to a Git branch for a GitHub issue. Triggers include \"create a branch for issue #N\", \"set up a branch for #N\", \"prepare the branch\", \"get a branch ready\", or when another skill (such as auto-ship or workspace-setup) needs a branch derived from an issue's type and number. Use for any GitHub issue type without hardcoding supported types."
license: Apache-2.0
compatibility: Requires the GitHub CLI (gh) and git.

---

# Create Branch

Create a Git branch from a GitHub issue's live type and number. This skill owns issue-type discovery, slug normalization, branch-name generation, Git preflight checks, branch creation, checkout and verification. It does not implement the issue, manage pull requests or deploy changes.

## Core rule

Generate the branch name as:

`<issue-type-slug>/<issue-number>`

The issue type is dynamic — discover it from GitHub; never maintain a fixed list.

Examples: `story/42`, `bug/17`, `technical-debt/124`, `research-development/125`.

## When not to use it

- Starting implementation work: use `workspace-setup`, which handles worktree creation, baseline recording and broader isolation checks. `create-branch` can be called from within `workspace-setup` for the branch-naming step.
- Pushing or opening a pull request: out of scope.

## Workflow

### 0. Require an issue

An issue is always required. If the caller did not provide an issue number or URL:

1. Invoke `issue-create` with the task description to create one. Gather the minimum required inputs (`type`, `title`, `area`) from the user or the calling skill before invoking.
2. Use the returned issue number for the rest of this workflow.

Do not create a branch without an issue. Do not proceed to step 1 until an issue number is in hand.

### 1. Resolve the repository and issue

1. Confirm the current directory is inside the target Git repository.
2. Retrieve the issue from GitHub — prefer the `gh` CLI:

   ```bash
   gh issue view <number> --json number,title,issueType
   ```

   If `issueType` is not exposed by the installed CLI version, use the GraphQL API:

   ```bash
   gh api graphql -f query='{ repository(owner:"<owner>",name:"<repo>") {
     issue(number:<N>) { number title issueType { name } } } }'
   ```

3. Read the issue's actual `issueType.name`. Do not infer type from labels, title, body, parent or existing branch names.
4. If the issue cannot be found, type metadata is unavailable or the repository cannot be determined, stop and explain what is missing. Do not guess.

### 2. Normalize the issue type to a slug

1. Unicode-normalize (NFKD) and remove combining marks.
2. Convert to lowercase.
3. Replace each run of whitespace, underscores or hyphens with one hyphen.
4. Remove characters that are not ASCII letters, digits or hyphens.
5. Collapse repeated hyphens and trim leading/trailing hyphens.

Construct: `<slug>/<issue-number>` — preserve the numeric ID exactly.

If normalization produces an empty slug, stop and ask for clarification. If two configured issue types produce the same slug, report the collision and ask; do not silently choose one. Do not use a hardcoded type map.

### 3. Validate the branch name

```bash
git check-ref-format --branch "<candidate>"
```

If validation fails, report the candidate and reason. Do not silently alter the name beyond the normalization rules.

### 4. Resolve the source branch

Precedence:
1. An explicitly requested source branch (verify it exists first).
2. A source branch required by the repository's workflow — a child issue may branch from its parent Epic's branch; derive that branch name by applying this same algorithm to the parent's type and number, then verify it exists.
3. The repository's configured development/base branch (`main` for this repo).
4. If no reliable source can be identified, ask the user.

Never assume source from issue type alone. If the source branch is missing locally but exists remotely, create from the remote-tracking ref without resetting or changing the source branch locally.

### 5. Preflight the working tree

```bash
git status --short
git branch --show-current
git branch --list "<candidate>"
git branch -r --list "*/<candidate>"
```

Rules:
- If the target branch is already checked out, verify it and report — do not recreate it.
- If a local branch with that name exists, do not overwrite it. Report its upstream relationship and ask what to do.
- If only a remote branch exists, do not create a competing local branch blindly — ask or follow project policy.
- If the working tree has staged or unstaged changes, stop and ask the user to handle them. Never stash automatically.
- Do not push automatically.

### 6. Create and check out the branch

```bash
git switch --no-track -c "<candidate>" "<source-ref>"
```

Do not use force flags. If the command fails, report the state and error — do not attempt destructive recovery.

### 7. Verify

```bash
git branch --show-current
git status --short
git show-ref --verify "refs/heads/<candidate>"
git merge-base "<candidate>" "<source-ref>"
```

Confirm the active branch is the requested candidate and was created from the intended source. Do not claim success until all four pass.

## Output

Return:
- **Issue:** `#<number>` and title
- **Issue type:** exact GitHub issue type name
- **Branch:** generated branch name
- **Source:** source branch/ref used
- **Status:** created / already checked out / reused / blocked
- Any required next action for the user

Do not claim a branch was pushed or a PR created unless those were separately requested and verified.

## Integration contract

`auto-ship` and other skills must delegate branch creation and naming to this skill rather than reimplementing it. The caller provides the issue reference, repository context and any explicit source-branch requirement; this skill returns the verified branch name and status.

If a caller cannot invoke this skill programmatically, it must follow the same normalization algorithm (`<issue-type-slug>/<issue-number>`) without duplicating or modifying it. Document any deviation as a known gap.

## Agent portability

This skill uses `gh` CLI and standard Git commands, which are available to all coding agents. The GraphQL fallback in step 1 covers CLI versions that do not expose `issueType` as a JSON field. No subagent spawning or parallel tool calls are required.

## Red flags

- Proceeding to step 1 without an issue number — invoke `issue-create` first.
- Inferring the branch type from issue labels or the title instead of `issueType.name`.
- Skipping `git check-ref-format` before creation.
- Creating the branch with a force flag or without an explicit source ref.
- Claiming success before running all four verification commands.
- Pushing or stashing automatically.

## Acceptance checks

1. Every currently configured issue type produces `<normalized-type>/<number>`.
2. A newly added issue type works without changing this skill.
3. Multi-word names normalize to hyphenated slugs.
4. Punctuation and accented characters normalize consistently.
5. Missing issue type metadata stops safely.
6. Two issue types that normalize to the same slug are detected and reported.
7. Invalid Git refs are rejected by `git check-ref-format`.
8. An existing local branch is never overwritten.
9. An existing remote branch is handled without creating a conflicting branch.
10. Dirty working trees are preserved; the agent never stashes automatically.
11. An explicit source branch is validated and honoured.
12. Parent-issue branch selection follows repository policy, not assumptions.
13. The resulting branch is checked out and verified before success is reported.
14. The skill works standalone and when invoked by `auto-ship` or `workspace-setup`.
15. When called without an issue number, `issue-create` is invoked and its returned number is used.
