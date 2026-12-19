# 0026. Localize every surface from one JSON catalogue with English fallback

- **Status:** Proposed
- **Date:** 2026-12-16
- **PRD:** §5.2 Human-language localization
- **Related:** 0025

## Context

The maintainer's Multi-Language addendum asks for the desktop app, the
web app, the Android app and the Chrome Extension to be usable in nine
languages at first and more later, with a missing translation falling
back to English, no hard-coded strings, and adding a language needing no
code change.

The React web app already has a catalogue: `apps/web/src/i18n/locales/`
holds `en.json` and a complete `es.json`, about 1,300 flat keys each.
A message is a string with `{name}` placeholders. A counted message has
one key per plural form, such as `trajectory.ledger.steps.one` and
`.other`, chosen with the CLDR plural rules. That app is being replaced by
the Dioxus UI (ADR 0025), and the Android app and the extension have no
strings yet.

Each surface has its own native mechanism: Android string resources with
`plurals`, and the extension's `_locales/<code>/messages.json`, which has
no plurals. Whatever the catalogue format is, it has to be read by Rust
in the browser and on the desktop, and turned into both of those.

## Decision

- **One catalogue for every surface.** The source of truth moves to
  `locales/` at the repository root, one file per locale named by its
  code (`locales/en.json`, `locales/es.json`). The Dioxus UI embeds the
  files at build time. The Android app's string resources and the
  extension's `messages.json` files are generated from them by a script,
  never edited by hand.
- **Keep the existing format.** A catalogue is a flat JSON object from a
  dotted key to a string. Placeholders are `{name}`. A counted message has
  one key per CLDR plural category it needs (`.zero`, `.one`, `.two`,
  `.few`, `.many`, `.other`), and `.other` is required. A category the
  language uses but the catalogue lacks falls back to `.other`. Android
  plurals map onto these one for one; for the extension, which has none,
  the generator writes the `.other` form and the UI avoids counted text
  there.
- **Codes are BCP 47.** `en`, `hi`, `ta`, `te`, `kn`, `es`, `zh-Hans`,
  `fr`, `de` and `ja` for the MVP; `ar`, `pt-BR`, `ko`, `ml`, `mr`, `bn`
  and `gu` for phase 2. Script subtags are kept where they matter
  (`zh-Hans` is never served as `zh-Hant`). The Android generator maps
  codes to resource qualifiers (`zh-Hans` to `values-b+zh+Hans`) and the
  extension generator to Chrome's locale names (`zh-Hans` to `zh_CN`,
  `pt-BR` to `pt_BR`).
- **Fallback is per key.** A lookup tries the chosen locale, then the
  same language without its region (`pt-BR` to `pt`, when such a
  catalogue exists), then English. The English catalogue holds every key,
  and CI fails if any code asks for a key English does not have. A
  language is offered once it covers at least 90% of the English keys;
  its missing keys show in English. A language below that is never picked
  from the system's language, but the selector still lists it, marked with
  how much is translated, so a reader can choose it (amended by #642).
- **Metadata lives beside the strings.** Each catalogue has a sidecar
  `locales/<code>.meta.json` that gives the language's own name for
  itself and records, per key, the version of the English text it
  translates and its review status (draft, reviewed). The UI compiles in
  every catalogue it finds in `locales/`, so adding a language is adding
  these two files.
  When the English text changes, the translation is marked stale until it
  is updated. A shared `locales/glossary.json` lists terms to keep in
  English and agreed translations of the others.
- **Formatting follows the locale.** Plural categories, dates, numbers
  and currency come from the Unicode CLDR data through the ICU4X crates,
  so the desktop and the browser format the same way.
- **Carry-over.** The React app's `en.json` and `es.json` move to
  `locales/` unchanged, so their keys and their Spanish translation keep
  working. Keys that only the React app used are removed with it (#636).
  Until then the React app reads the same files, so there is one copy.

## Alternatives considered

- **Project Fluent (`.ftl` files, `fluent-rs`).** Fluent handles plurals
  and gender in the message itself and is used by Firefox. It would mean
  rewriting 1,300 keys and the Spanish translation, and neither Android
  resources nor the extension's format can express Fluent selectors, so
  the generators would have to flatten them back to what JSON keys
  already are. Rejected for now; nothing here prevents moving later.
- **gettext `.po` files.** Mature tooling and translator familiarity, but
  messages are keyed by their English text, which breaks the stable
  string IDs the addendum asks for, and plural handling differs from
  Android's.
- **A catalogue per surface.** Each surface would use its native format
  directly, but terms would drift between them and every translation
  would be done three times.

## Consequences

- One catalogue serves four surfaces; adding a language is adding a file.
- The Android and extension builds depend on a generation step, which CI
  checks so the generated files never differ from the catalogue.
- ICU4X data adds to the WebAssembly size. Only the plural and
  formatting data for the offered locales is compiled in.
- Translators work in JSON with a sidecar for status, which is plainer
  than a translation platform. A platform can be added later on top of
  the same files.
