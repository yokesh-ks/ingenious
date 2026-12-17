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
```

`scripts/check-website.sh` runs lint and build, as the `website` job in
the build workflow does.

## Design

Every page uses `src/layouts/Base.astro`, which imports the shared design
tokens and fonts from `docs/design/tokens.css`, so the site and the app
share one palette. Styles take colours only from those tokens: the lint
step rejects colour literals in pages and styles. The theme follows the
reader's light or dark setting.

## Layout

- `src/layouts/` — the page layout.
- `src/pages/` — one file per page.
- `src/styles/` — the site's base styles, built on the tokens.
- `scripts/lint.mjs` — the token and layout checks.
