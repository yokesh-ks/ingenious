# apps/website — marketing website

The public Ingenious website (PRD 2.0 §18), built with Astro as static
pages (ADR 0032). Work is tracked by Epic #417.

## Run it

Needs Node 22.

```sh
cd apps/website
npm ci
npm run dev      # a local server that reloads on change
npm run build    # static pages in dist/
npm run lint     # astro check and the token lint
npm test         # tests for the page checks
npm run check-pages  # accessibility checks on the built pages in dist/
```

`scripts/check-website.sh` runs all of these, as the `website` job in the
build workflow does. The page checks look for a page language, one main
landmark and one h1, headings that don't skip a level, alt text, named
links and buttons, unique ids, links inside the site that lead to a built
page, pages that some other page links to, and text colours that contrast with their
grounds at 4.5:1 in both themes.

## Design

Every page uses `src/layouts/Base.astro`, which imports the shared design
tokens and fonts from `docs/design/tokens.css`, so the site and the app
share one palette. Styles take colours only from those tokens: the lint
step rejects colour literals in pages and styles. The theme follows the
reader's light or dark setting.

## Layout

- `src/layouts/` — the page layout.
- `src/components/` — the header, footer and copyable command.
- `src/data/` — the areas, surfaces and links the pages share.
- `src/pages/` — one file per page; `features/[slug].astro` builds one
  page per SideRail area from `src/data/areas.ts`.
- `src/styles/` — the site's base styles, built on the tokens.
- `scripts/lint.mjs` — the token and layout checks.
- `scripts/check-pages.mjs` — the accessibility checks, tested in `test/`.
