---
name: pr-heal
description: Use when a PR has open CI failures, open review comments, or both and they all need to be fixed and addressed in one pass. Triggers include "fix CI and address PR comments", "heal the PR", "fix all CI failures", "pr-heal", "address all PR feedback and fix CI", "the PR has failing checks and review comments". Also use when a previous pr-heal run was interrupted and needs to resume.
license: Apache-2.0
compatibility: Requires the GitHub CLI (gh), git and Python 3.
---

# PR Heal

One integrated pipeline that fixes all open CI failures and addresses all
open PR review comments on the current branch's pull request.

Three layers run in order: **memory** (read a per-PR ledger so the pipeline
is resumable), **plan** (triage review comments before writing any code),
**execute** (fix CI, address comments, escalate anything that cannot be
auto-fixed).

## When not to use it

- Watching a merged PR or babysitting a PR waiting for review: use `steward`.
- Review comments only, CI already green: use `address-pr-comments`.
- Reviewing code yourself: use `change-review` request mode.
- A CI failure that is known to require a human decision before any code can
  change: file an issue, do not invoke this skill.

---

## Preconditions

1. `gh auth status` — must succeed. If not, stop and tell the maintainer to
   run `gh auth login`.
2. `gh pr view --json number,url,headRefName` — the current branch must have
   an open PR. If not, push and open one first.

Do not proceed if either check fails.

---

## Workflow

### 1. Read the ledger

```bash
python3 .agents/skills/pr-heal/scripts/read_ledger.py <pr_number>
```

The script searches for a `<!-- ig-ci-ledger -->` comment on the PR and
prints its JSON payload, or `{}` if none exists. The payload structure is:

```json
{
  "head_sha": "<sha>",
  "ci_attempts": [
    {"job": "<name>", "fingerprints": ["<sha256>", ...], "status": "fixed|stuck"}
  ],
  "threads_replied": ["<thread_id>", ...]
}
```

**Push-conflict guard:** compare `head_sha` in the ledger against the
current HEAD SHA (`git rev-parse HEAD`). If they differ, discard all prior
fingerprints and start fresh — the code changed and prior CI results are
stale. Write an updated ledger with the new `head_sha` and empty arrays.

### 2. Fetch PR state

```bash
python3 .agents/skills/pr-heal/scripts/fetch_pr_state.py <pr_number>
```

Outputs JSON with:
- `check_runs`: all failing check-runs for the PR's HEAD SHA (name, status,
  conclusion, log URL).
- `review_threads`: all unresolved review threads (thread ID, comment body,
  diff hunk, file path, line number, reviewer login).

Download each failing check-run log via its log URL (`gh api`). Save each
log to the scratchpad: `output/scratchpad/pr-heal/<pr_number>/<job>.log`.

### 3. Fingerprint CI failures

For each failing job not already in the ledger as `"status": "fixed"`:

```bash
python3 .agents/skills/pr-heal/scripts/fingerprint_ci_log.py \
  output/scratchpad/pr-heal/<pr_number>/<job>.log
```

The script strips variable lines (timestamps, run IDs, `##[group]` markers,
blank lines), takes the first 60 surviving error lines, and prints a
SHA-256. See `scripts/fingerprint_ci_log.py` for the stripping rules.

Compare each fingerprint against `ci_attempts[job].fingerprints` in the
ledger. A job whose current fingerprint already appears in the ledger is
**stuck**: add it to the escalation siding (step 7) and skip it. All others
enter the fix queue.

### 4. Triage review comments

Skip any thread whose ID appears in `threads_replied` in the ledger.

For each remaining unresolved thread, classify it into one of three buckets
using the comment body, its diff hunk, and the fix-queue job list from
step 3:

| Bucket | Meaning | Confidence rule |
| --- | --- | --- |
| **(a) code-change** | Requires a code edit. | Comment requests a change and no CI fix covers it. |
| **(b) text-reply** | Requires a reply only (Q&A, clarification, "will not fix"). | Comment asks a question or offers an opinion with no clear code ask. |
| **(c) already-fixed** | The CI fix in progress will address this. | Comment anchors to a file+line that a queued CI fix will touch. |

**Classifier safety rule:** when confidence is low, place in bucket (b),
never bucket (c). A misclassified (c) that is silently resolved without the
reviewer seeing a reply destroys trust. Err on the side of a text reply.

### 5. Present plan — human gate

Print a triage table:

```
CI fix queue   (<N> jobs)
  fix  <job name>   [fingerprint: <short sha>]
  ...

Review comment triage  (<N> threads)
  (a) code-change  <reviewer>  <path:line>  "<one-line summary>"
  (b) text-reply   <reviewer>  <path:line>  "<one-line summary>"
  (c) already-fixed <reviewer> <path:line>  "<one-line summary>"

Escalation siding  (<N> stuck jobs — will be posted as blocked items)
```

Then prompt: **"Approve this plan? [y/N]"**

**Change nothing** until the maintainer answers. If they override a bucket
classification, follow their decision. If they answer N, stop.

### 6. Execute

Run all three tracks. Each track is independent; run them in the order that
makes sense given dependencies.

#### Track A — Fix CI

For each job in the fix queue:

1. Fetch the log again at the latest run (the queue may have been built a
   few minutes ago).
2. Re-fingerprint. If the fingerprint now matches a prior attempt in the
   ledger, route to the siding and skip.
3. Read only the files named in the CI failure output. Do not touch
   unrelated files.
4. Apply the minimal targeted fix.
5. Commit with a conventional title and no AI attribution (Principle VII).
6. Run `verify-before-done` after each commit.
7. Trigger only the specific failing check (not the full suite):
   push the branch (`git push`) and wait for that check's re-run via
   `gh pr checks --watch` or poll `gh api .../check-runs` until it
   completes.
8. Download the new log and re-fingerprint. If still failing with the same
   fingerprint, the job is now stuck: route to the siding. If failing with
   a *new* fingerprint, the fix made partial progress — record the new
   fingerprint in the ledger and loop once more. If passing, mark the job
   `"status": "fixed"` in the ledger.
9. Update the ledger after each job outcome (step 8b).

**Blast-radius limit:** if a proposed fix touches more than 10 files or
would delete any file, stop, describe the change, and ask the maintainer
before proceeding.

#### Track B — Reply to text-only threads

For each bucket-(b) thread:

- Compose a reply: answer the question, give the technical reason for
  "will not fix", or acknowledge and link a follow-up issue.
- Do not post performative phrases ("Great catch!", "You're absolutely
  right!").
- Post the reply:
  ```bash
  python3 .agents/skills/address-pr-comments/scripts/reply_thread.py \
    <thread_id> <body>
  ```
  Do **not** pass `--resolve`. The thread stays open for the reviewer to
  close.
- Record the thread ID in `threads_replied` in the ledger.

#### Track C — Resolve already-fixed threads

Do not resolve any bucket-(c) thread until the linked CI check is
confirmed green (Track A step 7). Once it is:

```bash
python3 .agents/skills/address-pr-comments/scripts/reply_thread.py \
  <thread_id> "Fixed in \`<sha>\`." --resolve
```

Record the thread ID in `threads_replied`.

#### Track D — Fix code-change comments

For each bucket-(a) thread, apply the same approach as Track A: read only
the files in scope, apply the minimal fix, commit, run `verify-before-done`,
push, reply in-thread with "Fixed in `<sha>`." and `--resolve`, record in
the ledger.

### 7. Upsert siding comment

After execution, if any jobs are stuck:

```bash
python3 .agents/skills/pr-heal/scripts/upsert_comment.py \
  <pr_number> ig-blocked-items <body_file>
```

The body is a human-readable table:

```markdown
<!-- ig-blocked-items -->
## Blocked items

| Job | Error excerpt | Attempted fix | Suggested next action |
| --- | --- | --- | --- |
| <name> | <first 5 error lines> | <what was tried> | <suggestion> |
```

The script searches for the sentinel tag, patches the existing comment if
found, or creates a new one. See `scripts/upsert_comment.py`.

### 8. Update ledger

After step 7, write the final ledger state:

```bash
python3 .agents/skills/pr-heal/scripts/upsert_comment.py \
  <pr_number> ig-ci-ledger <ledger_json_file>
```

### 9. Report

Produce a summary table:

| Item | Type | Action | Commit | Reply | Status |
| --- | --- | --- | --- | --- | --- |
| `web` CI | fix | targeted edit | `abc1234` | — | green |
| `server` CI | fix | stuck → siding | — | — | blocked |
| Thread 111 | (a) code | fixed | `def5678` | ✓ resolved | done |
| Thread 222 | (b) reply | replied | — | ✓ open | done |
| Thread 333 | (c) CI-fixed | resolved | — | ✓ resolved | done |

Include evidence: the exit code of `verify-before-done`, the new check-run
conclusion from `gh pr checks`, and the reply URLs (Principle III).

---

## Agent portability

This skill uses `gh` CLI and bash scripts. All steps work in any agent that
can run bash. The scripts are in `.agents/skills/pr-heal/scripts/`; run
each via `bash <path>`, never by bare path.

The skill does not require parallel tool calls. If your agent supports
parallel execution, Track B and Track D can run in parallel after the
human gate. If not, run them sequentially — the outcome is the same.

---

## Red flags

Stop and recheck if you notice any of these:

- About to write or commit code before the maintainer approved the plan
  (step 5).
- About to resolve a bucket-(c) thread before its linked CI check is
  confirmed green.
- About to resolve a thread you placed in bucket (b).
- About to touch files not named in the CI failure output or the review
  comment's diff hunk.
- About to loop on the same CI failure more than once with the same
  fingerprint.
- About to skip the ledger read at step 1 on a "fresh" run — always
  check for a prior ledger first.
- About to add AI attribution to a commit or reply.
- About to post "Great catch!" or any performative phrase.

---

## Outputs

- CI fix commits pushed to the PR branch (`verify-before-done` passed).
- In-thread replies on GitHub; bucket-(a) and (c) threads resolved.
- Escalation siding comment on the PR (if any failures are stuck).
- Updated ledger comment on the PR.
- Summary table with evidence of every outcome (Principle III).
