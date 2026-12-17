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
  `{ "use_in_reviews", "retention_days", "max_entries" }`
