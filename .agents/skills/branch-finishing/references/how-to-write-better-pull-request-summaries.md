# How to write better pull request summaries

The Summary section is the first thing a reviewer reads. A good summary
lets them understand the change without opening the diff.

**Sources:** Google Engineering Practices —
[CL descriptions](https://google.github.io/eng-practices/review/developer/cl-descriptions.html);
GitHub — [Best practices for pull requests](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/getting-started/best-practices-for-pull-requests);
Acro Commerce — [How to write better pull request summaries](https://www.acrocommerce.com/article/how-to-write-better-pull-request-summaries).

---

## Before you write

**Self-review first.** Read through your own diff before writing the summary.
Self-review catches mistakes early and makes the summary easier to write —
you will know what actually changed rather than what you intended to change.
A summary written before self-review is often stale by the time the diff is
ready. (Source: Acro Commerce)

---

## The two things every summary must cover

### 1. What changed (one sentence)

Lead with an imperative verb. State the effect of the change, not the
mechanism.

| Weak | Strong |
|---|---|
| "Changed the login flow." | "Replace the cookie-based session store with a JWT approach." |
| "Fixed a bug." | "Fix a null-pointer crash when the user's avatar URL is empty." |
| "Updated the config." | "Add a `LOG_LEVEL` environment variable so operators can tune verbosity without redeployment." |

The first sentence is what appears in git history summaries and release notes.
Make it stand alone.

### 2. Why it exists (one or two sentences)

Code shows what the software does. The summary must carry what the code
cannot: the reason this change was made, the trade-off considered, and the
context a future reader would need to judge it.

> "The old cookie store required sticky sessions on the load balancer,
> which blocked horizontal scaling. JWT tokens let any node handle any
> request."

Skip the why only when the reason is entirely obvious from the linked issue
(e.g. a one-line typo fix).

---

## Common mistakes

| Mistake | Why it fails | Fix |
|---|---|---|
| "Fix bug" / "Phase 1" / "Various updates" | Gives reviewers nothing to work from; invisible in history. | Write the effect, not the category. |
| Restating the diff | "Added `auth.go`, updated `config.go`, removed `legacy.go`" duplicates the Changes section. | Describe intent and effect, not files. |
| Skipping motivation | "Refactors session handling." | Add one sentence on why the old approach fell short. |
| Over-long for small changes | A three-paragraph essay for a one-line fix wastes the reviewer's time. | Match length to scope: small fix → one sentence; large rework → three sentences max. |
| Stale after review changes | A summary written before review may no longer match the final diff. | Re-read the summary before merging. |

---

## Sentence-by-sentence structure

```
<Imperative verb> <what the change does>. <Why this was needed / what problem
it solves>. [<Trade-off or known limitation, if any>.]
```

**Example (feature):**
> Add a `rate-limit` middleware to the API gateway. Without it, a single
> client can saturate the server during peak load; this change caps each IP
> at 100 requests per minute with a 429 response on excess.

**Example (bug fix):**
> Fix a division-by-zero panic in the percentile calculator when the input
> slice is empty. The crash surfaced on cold-start health checks before any
> data was ingested.

**Example (chore):**
> Upgrade `vite` from 4.5 to 5.4 to pick up the security patch for
> CVE-2024-XXXX. No API changes; the build output is identical.

---

## Review notes (use the Notes section)

If the change has a part that needs extra attention — a permissions change, an
irreversible migration, a temporary workaround — say so in the **Notes** section,
not the Summary. Keep the Summary about the change itself.

---

## Screenshots and visual evidence

For UI changes, API responses, or any output a reviewer cannot reproduce
instantly, include a screenshot or terminal capture. Even a Postman response
showing a new field is enough to let the reviewer verify the intent without
running the code. Put these in the **Notes** section or attach them to the PR
directly on GitHub. (Source: Acro Commerce)

---

## Testing instructions

Do not assume reviewers know how to test the change. In the **Verification**
section, include:
- How to run the automated checks (`npm test`, `cargo test`, etc.).
- Manual steps to exercise the new behaviour, if any.
- What "working" looks like (expected output, response, UI state).

A reviewer who cannot reproduce the change locally cannot give a confident
approval. (Source: Acro Commerce)

---

## What belongs elsewhere

| Content | Section |
|---|---|
| File list / diff summary | Changes |
| Automated test output, CI results | Verification |
| Manual testing steps and expected output | Verification |
| Screenshots / API response captures | Notes (or GitHub attachment) |
| Code review findings and resolution | Review |
| Caveats, follow-ups, reviewer callouts | Notes |
| Issue number | Linked issue (`Closes #N`) |
