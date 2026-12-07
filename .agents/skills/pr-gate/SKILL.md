---
name: pr-gate
description: Use before creating or updating a Pull Request to validate code changes locally. Dynamically inspects the stack, detects affected packages, runs all applicable checks (build, lint, type-check, format, tests, deps), fixes failures, and reports PR readiness. Triggers include "run pr-gate", "validate before PR", "check before opening a PR", "local CI check", "pre-PR validation". Also invoked as a subroutine by auto-ship before raising or updating PRs.
license: Apache-2.0
compatibility: Requires git, Node.js with npm, Rust (cargo) and the GitHub CLI (gh).
---

# PR Gate

Catch preventable failures locally before they reach GitHub CI.
Run every applicable check for the current change, fix failures,
and produce a clear pass/fail PR readiness report.

**Core principle:** Local First → GitHub CI → Human Approval → Merge.
A green local run is necessary but never sufficient; always state that
GitHub CI must still pass before the PR can merge.

## When not to use it

- Checks have already been run by `verify-before-done` in the same session
  and no new commits have been added since — reuse that output instead.
- The only change is to documentation files with no build impact (pure
  Markdown, `docs/`, `README.md`) — skip build/test, run only the repo
  hygiene checks (`check-all.sh`).
- An earlier `pr-gate` run was green and no files have changed since —
  report the cached result with its timestamp.

## Workflow

Work through every step in order. Never skip a step silently.
If a step cannot be completed, say why and what should be done manually.

---

### 1. Inspect the repository

Collect the information needed for every later step in one pass.

#### 1a. Identify modified files

```bash
BASE=$(git merge-base HEAD origin/main 2>/dev/null || git merge-base HEAD main)
git diff --name-only "$BASE"..HEAD
```

If the merge-base cannot be found, fall back to `git diff --name-only HEAD~1..HEAD`
and note the fallback in the report.

#### 1b. Detect the tech stack

Read these markers in order and record each one found:

| Marker | Stack |
|---|---|
| `package.json` at root or in a workspace | Node / npm, yarn or pnpm |
| `Cargo.toml` at root or in `server/` | Rust / Cargo |
| `pyproject.toml` or `setup.py` | Python |
| `go.mod` | Go |
| `*.sln` or `*.csproj` | .NET |

For Node projects, detect the package manager:
```bash
[ -f "pnpm-lock.yaml" ] && echo pnpm
[ -f "yarn.lock" ]      && echo yarn
[ -f "package-lock.json" ] && echo npm
```

#### 1c. Detect monorepo structure

Check for workspace roots:
```bash
# npm / yarn workspaces
node -e "const p=require('./package.json'); console.log(JSON.stringify(p.workspaces||[]))" 2>/dev/null
# pnpm workspaces
[ -f "pnpm-workspace.yaml" ] && cat pnpm-workspace.yaml
# Cargo workspace
grep -l '\[workspace\]' Cargo.toml 2>/dev/null
```

If a monorepo is detected, determine which packages are affected by the
modified files (step 1a). Only run checks for affected packages; always
include root-level checks.

#### 1d. Read CI workflow files

```bash
ls .github/workflows/*.yml 2>/dev/null || echo "No CI workflows found"
```

For each workflow file, extract the shell commands it runs. These are the
ground truth for what must pass. Align local checks to match them exactly.
Never claim a check is passing if the CI workflow runs a stricter variant.

---

### 2. Discover applicable checks

Build the check list dynamically. For each check below, detect whether it
applies; skip only when no tooling or config exists for it.

#### Check discovery table

| Check | Applies when | Command to discover |
|---|---|---|
| Repo hygiene | Always (this repo) | `bash scripts/check-all.sh` |
| Web build | `apps/web/` modified | `cd apps/web && npm run build` |
| Web lint/format | `apps/web/` modified | `cd apps/web && npx biome check .` |
| Web tests | `apps/web/` modified | `cd apps/web && npm test` |
| Rust build | `server/` modified | `cd server && cargo build --workspace` |
| Rust lint | `server/` modified | `cd server && cargo clippy --workspace --all-targets` |
| Rust format | `server/` modified | `cd server && cargo fmt --check` |
| Rust tests | `server/` modified | `cd server && cargo test --workspace` |
| API types drift | `server/src/api-types` modified | `cd server && UPDATE_API_TYPES=1 cargo test -p api-types` |
| Git hooks | Any commit work | `bash scripts/test-hooks.sh` |
| Skill compliance | `.agents/skills/` modified | `python3 .agents/skills/skill-creator/scripts/check_skill.py` |
| SOP compliance | `*.sop.md` modified | SOPs validated per `check-sop.sh` logic |
| Links | `docs/` or `AGENTS.md` modified | `node scripts/check-links.mjs` |

For projects outside this repository's known stack, inspect `package.json`
scripts (`build`, `test`, `lint`, `typecheck`, `format`) and `Makefile`
targets, and add them to the check list.

Never hardcode a command without first confirming it exists in the project.

---

### 3. Establish a baseline

Before running any check, record which failures are pre-existing
(present on `main` or the branch's base) versus newly introduced.

```bash
# Save current branch
CURRENT=$(git branch --show-current)

# Stash any uncommitted changes
git stash -u -m "pr-gate baseline stash" 2>/dev/null

# Check out base
git checkout "$BASE" --detach 2>/dev/null || git checkout origin/main --detach

# Run the same check list (§2) against the base; capture output
# ... for each check, record pass/fail

# Return to the branch
git checkout "$CURRENT"
git stash pop 2>/dev/null
```

**Shortcut:** If `workspace-setup` was already run in this session and
recorded a baseline, read its output instead of re-running.

Label every failure in the report as either:
- **New** — did not fail on the base.
- **Pre-existing** — also failed on the base.

A pre-existing failure is not the author's responsibility to fix in this
PR, but it MUST be reported, never silently ignored.

---

### 4. Run validations

Run every check from the discovery table (§2) in this order:

1. Repo hygiene (`check-all.sh`)
2. Build (fastest signal)
3. Lint / format
4. Type checking
5. Unit tests
6. Integration tests (if any are found)
7. Dependency checks (if `npm audit`, `cargo audit` or equivalent exist)
8. Any other project-specific checks found in the CI workflow

For each check, record:
- Command run (exact shell command, not a summary)
- Exit code
- Relevant output (errors, warnings, file:line references)
- Duration

**Never** claim a check passed without showing the command and its output.
**Never** silently skip a check — either run it or explain why it was skipped.

---

### 5. Fix failures

For each **new** failure:

1. Read the error output carefully. Identify the root cause.
2. Apply a targeted fix — only change what the error points to.
3. Do not suppress lint rules, disable type checks, or add `// @ts-ignore`
   unless the CI workflow itself does so.
4. Do not commit during this step. All fixes stay as working-tree changes.

For each **pre-existing** failure: document it in the report as pre-existing
and do not change it.

If a failure cannot be auto-fixed (requires a design decision, missing
dependency, broken upstream, or unclear root cause):
- Document it in the report under **Escalation needed**.
- Do not block the rest of the checks for it.
- Do not claim the gate is green while an unfixable new failure exists.

---

### 6. Revalidate

After applying all fixes, re-run only the checks that failed in step 4.

Show the full command and output for each re-run. A check is green only
when its exit code is 0 and the output contains no errors.

---

### 7. Generate the report

Print a structured report to the terminal. See the template in
`references/report-template.md`.

The report must include:

1. **Stack detected** — languages, package manager, monorepo packages.
2. **Files changed** — count and list (truncate at 20 with `… N more`).
3. **Checks run** — table with check name, command, status (✓ / ✗ / skipped), duration.
4. **Failures** — each failure with its label (new / pre-existing), error
   summary, and the fix applied (or escalation note).
5. **PR readiness verdict**:
   - `READY` — all new checks green; zero new failures remain.
   - `BLOCKED` — one or more new failures remain unfixed.
   - `ESCALATION` — one or more failures cannot be auto-fixed.
6. **Reminder** — always append: "Local checks passed. GitHub CI must still
   pass before this PR can merge."

Never print `READY` while any new failure is unresolved.

---

## Integration with auto-ship

`auto-ship` invokes `pr-gate` between `verify-before-done` and
`branch-finishing`. When called as a subroutine:

1. Run steps 1–7 as normal.
2. Return one of `READY`, `BLOCKED` or `ESCALATION` to the caller.
3. On `BLOCKED`: the caller halts and must wait for a manual fix or
   escalation.
4. On `ESCALATION`: the caller posts a siding comment on the PR (or draft
   PR) listing the unfixable failures, then halts for maintainer input.

The caller must not proceed to `branch-finishing` or `pr-creator` until
`pr-gate` returns `READY`.

---

## Agent portability

This skill uses `git`, `bash`, and the project's own scripts. It does not
depend on any external service beyond what the project already uses. Any
agent with shell access can run it.

Required tools (this repo): `git`, `bash`, `node`, `cargo`, `npx biome`,
`gh` (for CI workflow inspection only). Missing tools are reported per
check, not silently skipped.

---

## Red flags

- Running checks without first detecting whether they apply — produces
  false failures on unaffected packages.
- Claiming `READY` without showing exit-0 output for every check.
- Silently skipping a check because the command is not found.
- Hardcoding `npm` when the project uses `pnpm` or `yarn`.
- Modifying baseline files (`package-lock.json`, `Cargo.lock`) as a "fix"
  — that changes the dependency graph and needs maintainer review.
- Committing or pushing during the gate run — `pr-gate` only validates; it
  never commits or opens a PR.
- Reporting `READY` and omitting the GitHub CI reminder.

---

## Outputs

- Terminal report with per-check results and PR readiness verdict.
- Working-tree fixes for auto-fixable failures (uncommitted).
- Structured verdict (`READY` / `BLOCKED` / `ESCALATION`) for callers.
