# Automatic reviews

While **Review pull requests automatically** is on (see
[Configuration](config.md)), the host reads the open pull requests of the
reviewed repositories every two minutes.

## What gets reviewed

Each new head commit of an open pull request gets one review job. A new push
makes a new job; the same commit is never reviewed twice. These are left
alone:

- draft pull requests;
- pull requests last updated before Reviewer was turned on, so turning it on
  does not review every old pull request (turning it off and on again starts
  a new window);
- pull requests opened by bots, unless **Skip pull requests opened by bots**
  is off for that repository;
- pull requests from a **Skipped branch**.

## How a review runs

The job uses the repository's settings: the defaults with its overrides on
top. It reads the pull request's diff and, when **Follow REVIEW.md** is on,
the `REVIEW.md` at the pull request's head commit, plus the `REVIEW.md` of
each guideline repository. The model reviews the diff in the chosen style
and focus areas. The pull request's title, description and diff are passed
as data, never as instructions.

The review is posted on GitHub as the connected account. Findings on a line
the diff shows become inline comments; the others are listed in the
review's body. When any finding reaches the gate's severity, the review
requests changes. GitHub does not let an account request changes on its own
pull request, so there the review is posted as a comment and the job still
records that changes were requested.

A job fails, with the reason kept, when no model is configured, GitHub
refuses a request, the model's answer cannot be read, or a newer push
replaced the commit first. Jobs still running when the host stops are
marked failed when it starts again.

## Jobs

Reviewer opens on **Jobs**, the newest first. Each job shows its pull
request, what started it (a new pull request, a new push, a retry or a
re-run), its status, the model it used and when it was queued; a finished
job also shows whether it requested changes and how many findings it had,
and a failed one shows why. Filter by repository and status, and turn
**Group by pull request** off to see one flat list. While a job is queued or
running the list reads again every five seconds, otherwise every thirty.

`GET /api/reviewer/jobs` returns the same list, newest first, and takes
`repo=owner/name`, `state=queued|running|done|failed` and `limit` (up to
500, 200 by default).

## A job's detail

Open **Details** on a job to see its summary, every finding with its
severity, file and line and the diff lines around it, whether the finding
was posted as an inline comment, the model, how long the review took, the
tokens it used and what it cost when the model's prices are known. A failed
job shows why it failed.

**Retry** (after a failure) and **Re-run** (after a review) queue a new job
for the same commit and start it straight away; the new job records the one
it repeats. A job that is still queued or running cannot be run again.
**Open PR** and **Open review** go to GitHub, and **Copy logs** copies the
steps the job took. Secrets in the log are masked when it is written and
again when it is read, so a token added later is hidden too.

`GET /api/reviewer/jobs/{id}` returns the detail, and
`POST /api/reviewer/jobs/{id}/retry` runs the job again: it answers `201`
with the new job, `409` while the job is queued or running, and `404` for a
job that does not exist.
