# Review memory

Reviewer → **Memory** keeps what reviews should remember: team
conventions, architecture notes and feedback on earlier reviews. Each entry
has a type (convention, architecture or feedback), a source (written on the
page, a resolved review thread, or a repository's `REVIEW.md`) and applies
either to every repository or to one.

## Using the page

- **Add an entry:** pick what it applies to, its type, and write it (up to
  2000 characters).
- **Edit** and **Delete** sit on each entry.
- **Search** matches the text of entries; the filters narrow by repository,
  type and source.
- **Clear** deletes every entry the list shows: all of them with no filter,
  or only those matching the search and filters. It asks once before
  deleting.

## How reviews use it

When **Use memory in reviews** is on, a review reads the entries for every
repository and those for the repository it reviews, the most recently
changed first, up to about 8 KB, and follows them where they apply. The
job's log says how many entries it kept in mind. Turning it off keeps the
entries but leaves them out of reviews.

## Where entries come from

Besides entries you add by hand, two sources feed memory. Each has its own
switch in the settings, and both are on by default.

- **Import REVIEW.md** turns each list item or paragraph of a repository's
  `REVIEW.md` into a convention entry for that repository, prefixed with the
  heading it sits under. The repositories are the ones Reviewer watches and
  any it has reviewed. When the file changes, its entries are rewritten from
  the new file, so an edit to an imported entry lasts only until then; when
  the file is gone, its entries are removed. A review that already follows
  the repository's `REVIEW.md` leaves these entries out, so the guide isn't
  read twice.
- **Learn from resolved threads** looks at pull requests Reviewer reviewed
  in the last 14 days. When a thread that started on one of its reviews is
  resolved after someone replied, the last reply becomes a feedback entry
  for that repository. Each thread is captured once, so deleting its entry
  keeps it deleted.

Both run every 30 minutes while Reviewer is on, and **Sync now** runs them
straight away. The **Memory sync** panel shows each repository's import
(imported, unchanged, no REVIEW.md or failed, with its entry count and when
it was checked) and the last look at threads: when, how many pull requests,
and how many entries it captured. Both need a GitHub token.

## Retention

**Delete after days unchanged** removes entries not changed for that many
days, and **Most entries kept** removes the oldest entries beyond that
number (1000 by default). 0 turns either limit off. The limits apply when
they are saved, when an entry is added and every couple of minutes while
the host runs.

## API

- `GET /api/reviewer/memory?scope=global|owner/name&kind=&source=&q=`
- `POST /api/reviewer/memory` with `{ "repo": "owner/name" | null, "kind", "content" }`
- `PUT /api/reviewer/memory/{id}` with the same body, and `DELETE /api/reviewer/memory/{id}`
- `POST /api/reviewer/memory/clear` with `{ "scope", "kind", "source", "query" }`
  (any may be left out) answers `{ "removed": n }`
- `GET` and `PUT /api/reviewer/memory/settings` with
  `{ "use_in_reviews", "retention_days", "max_entries", "capture_threads", "import_review_md" }`
- `GET /api/reviewer/memory/sync` answers the last sync's status, and
  `POST /api/reviewer/memory/sync` runs one now and answers the new status
