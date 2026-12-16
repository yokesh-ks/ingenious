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
