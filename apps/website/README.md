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

## Docs and downloads

The docs pages are rendered from the Markdown in `docs/` at the
repository root; `src/data/docs.mjs` lists which files are published and
how the docs index groups them. A link in a published doc to another
published doc becomes its page, and any other relative link points at the
file on GitHub.

The download page reads the latest release from GitHub when the site is
built and lists only the installers that release has. With no release, or
when GitHub can't be reached, it says there is no release yet. Set
`GITHUB_TOKEN` when building to raise GitHub's rate limit.

## Deploy

`.github/workflows/website.yml` builds the site and deploys it to GitHub
Pages on pushes to `main` that touch the site or the docs, and when run by
hand; run it after a release so the download page lists the new
installers. It takes the address and base path from Pages and passes them
to the build as `SITE_URL` and `SITE_BASE`, so a project site works under
`/ingenious/`. To build the same way locally:

```sh
SITE_URL=https://yokesh-ks.github.io SITE_BASE=/ingenious npm run build
SITE_BASE=/ingenious npm run check-pages
```

Pages has to be set to deploy from GitHub Actions in the repository's
settings before the first run.

## Layout

- `src/layouts/` — the page layout.
- `src/components/` — the header, footer and copyable command.
- `src/data/` — the areas, surfaces, docs list, downloads and links the
  pages share.
- `src/markdown/` — how links in the published docs are rewritten.
- `src/content.config.ts` — the docs collection.
- `src/pages/` — one file per page; `features/[slug].astro` builds one
  page per SideRail area from `src/data/areas.ts`.
- `src/styles/` — the site's base styles, built on the tokens.
- `scripts/lint.mjs` — the token and layout checks.
- `scripts/check-pages.mjs` — the accessibility checks, tested in `test/`.
