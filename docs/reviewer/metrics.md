# Review metrics

Reviewer → **Metrics** shows how Reviewer's pull requests move, week by
week (#543). Weeks run Monday to Sunday in the host's time zone, and the
page shows the last 4, 12 or 26 of them, this week included.

- **Time to first review** is how long a pull request waited from being
  opened to Reviewer's first finished review of it. A week counts the pull
  requests whose first review finished that week, and the figure is their
  median.
- **Time to merge** is how long a reviewed pull request took from being
  opened to being merged, counted in the week it was merged.
- **Findings fixed** counts findings that are gone from Reviewer's review
  of a newer commit of the same pull request: the same file and title
  (ignoring case and spacing) no longer turn up. Running a review of the
  same commit again fixes nothing. **Raised** counts every finding posted in
  a review of a new commit.

The three figures at the top are over all the weeks shown, and each chart
has one bar per week. With no reviews or merges in the weeks shown, the page
says so instead.

## Where the times come from

Reviewer notes when a pull request was opened as it queues its first
review. While Reviewer is on, the host also reads each reviewed pull
request from GitHub once, and open ones again at most once an hour, ten at a
time, to learn when it was opened, merged or closed. Opening the page asks
GitHub for nothing. Pull requests reviewed before this was added get their
times on the host's next few passes.

## API

- `GET /api/reviewer/metrics?weeks=12` (1 to 52) answers the weeks, oldest
  first, each with `start`, `first_reviews`, `first_review_ms`, `merged`,
  `merge_ms`, `findings_raised` and `findings_fixed`, and the same figures
  over every week shown. A median is `null` when nothing in it has a known
  opening time.
