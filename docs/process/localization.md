# Localization

How interface text is written, translated and checked (Multi-Language
addendum, ADR
[0026](../decisions/0026-localize-every-surface-from-one-json-catalogue-with-english-fallback.md)).

## Writing text

- Every word a reader sees comes from `locales/en.json` through `t()`,
  `tf()` or `tn()`. `apps/ui/app/tests/catalogue.rs` fails on text
  written in place and on a key that `en.json` lacks.
- Numbers, money, dates and relative times go through the app's
  `i18n::number`, `money`, `date`, `relative` and the rest.
- Icons come from `components::icon`, which hides them from screen
  readers. A control that shows only an icon names itself with a
  translated `aria-label`.

## Adding, translating and reviewing strings

Each language is `locales/<code>.json`, keyed like `en.json`, with
`locales/<code>.meta.json` beside it. The metadata names the language in
its own script and records, for every translated key, a fingerprint of the
English it was made from and its status, `draft` or `reviewed`
(issue #644).

1. **Add a string:** add its key to `locales/en.json` and use it in the
   view. Other languages show the English until they translate it.
2. **Translate:** add the key to `locales/<code>.json`, then record it as a
   draft:

   ```sh
   cd apps/ui && cargo run -q -p i18n --example translations -- stamp <code>
   ```

   With no keys named, this records every translated key that has no
   current record.
3. **Review:** a native speaker reads the drafts in the app, fixes them,
   then records them as reviewed, by key or all at once:

   ```sh
   cargo run -q -p i18n --example translations -- stamp <code> --reviewed [keys..]
   ```

4. **Change English:** a changed English text makes its translations
   stale. `translations -- check`, which `scripts/check-ui.sh` runs,
   lists them. Update the translation, then stamp it again.

The check fails on a translation with no record. Stale and draft strings
are reported, not refused, so English can change without blocking work.
A language is released only after a native speaker has reviewed it.

## The technical glossary

`locales/glossary.json` is the one glossary for the Rust UI, Android and
the Chrome extension (issue #645):

- **`keep`** lists terms that stay exactly as written in every language,
  such as `API`, `JWT`, `GitHub` and `MCP`. A translation that changes
  one fails `translations -- check`.
- **`terms`** gives each language's preferred words for the rest, such as
  `sesión` for "session". The check counts strings that use another word;
  `translations -- check --terms` lists them for the reviewer.
- Code in backticks and command-line flags such as `--amend` stay as
  written, in strings and in help pages, and the pseudo-locale leaves them
  untouched.

Code, file names, identifiers, stack traces, command output and error
codes are never passed through translation. The UI shows them as data
from the host, and only looks up catalogue keys for its own words and for
the host's coded errors.

## Checking with the pseudo-locale

The pseudo-locale `en-XA` shows English with every letter accented,
about 40% longer and inside `⟦ ⟧`. Text that stays plain was written in
place; text that loses its closing `⟧` is clipped.

It is offered only in QA mode:

- Desktop: start the app with `INGENIOUS_QA=1`.
- Web: in the browser console, run
  `localStorage.setItem("ingenious-qa", "on")` and reload.

Then pick the pseudo-locale from the language list. The test
`key_screens_show_no_untranslated_text_in_the_pseudo_locale` renders the
main screens in it and fails on any plain English, so `scripts/check-ui.sh`
catches most cases before anyone looks.

## Text that comes from the host

The host sends English with a stable code, so the UI can say it in the
user's language (issue #649):

- A failure the user may see gets a code on its `ApiFailure`, such as
  `.code("skill_not_found").param("id", id)`. The body keeps its English
  `error`, which a UI shows for a code it does not know.
- Every code has a key in `HOST_ERRORS` in `apps/ui/app/src/messages.rs`
  and a `hostError.*` message in `locales/en.json`. A test fails when the
  host sends a code without one.
- Inbox events are labelled by their kind. Their titles name the user's
  own work, so they stay as written.
- Help and plan pages are Markdown in `locales/help/<language>/<topic>.md`.
  A language without a page shows the English one.
