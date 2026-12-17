# 0032. Build the website with Astro static pages and the shared tokens

- **Status:** Proposed
- **Date:** 2026-12-17
- **PRD:** §5.1 Stacks, §18 Marketing website
- **Related:** 0025, 0026, 0031

## Context

The PRD names Astro for the marketing website and asks for a clean,
minimal theme with shadcn-style components, light and dark modes,
semantic HTML, static generation and optimized assets. Epic #417 splits
it into a scaffold (#597), the landing page (#598), one page per SideRail
area (#599), docs and downloads (#600) and a GitHub Pages deploy (#601).
The design system in `docs/design/` already holds the palette, spacing,
radii and self-hosted fonts as `tokens.css`, which the app uses too.

## Decision

- **Astro with static output only.** Every page is built to HTML at
  build time, so GitHub Pages or any other static host can serve it.
  There is no server adapter and no UI framework integration: pages and
  components are `.astro` files, and the little script a page needs
  (the theme, the copy button) is plain inline JavaScript.
- **The shared tokens, imported, not copied.** The layout imports
  `docs/design/tokens.css` directly, so the site follows any change to
  the palette or fonts and the fonts are bundled from the same files.
  Components are written in the shadcn style (small, composable pieces
  styled by the site's own CSS on those tokens), without Tailwind, since
  a handful of pages don't need a utility framework.
- **Checks.** `npm run lint` runs `astro check` (type and template
  errors) and a short script that rejects colour literals in pages and
  styles and pages that skip the layout. `scripts/check-website.sh` runs
  lint and build and is the `website` job in the build workflow.
- **Dependencies.** `astro` at an exact version, and `@astrojs/check`
  with `typescript` for linting, all pinned in `apps/website`'s own lock
  file.

## Alternatives considered

- **Astro with Tailwind and a shadcn port.** Closer to the PRD's wording,
  but it adds a CSS framework and a component library for a few static
  pages; the tokens already give the look.
- **The Dioxus UI rendered to static HTML.** One stack with the app, but
  the PRD names Astro for the website, and Dioxus's static rendering is
  built for the app's shell rather than content pages.

## Consequences

- `apps/website/` has its own `package.json` and lock file, and CI
  installs them there.
- The site is in English. The shared catalogue (ADR 0026) covers the app
  and its companions; translating the website would need its own story.
- The docs pages are the repository's own Markdown, read from `docs/` at
  build time (#600), so a doc is written once. Links between published
  docs become site pages and other relative links point at GitHub; the
  rewrite works on the rendered HTML, since Astro's default Markdown
  processor no longer takes remark plugins without another package.
- The download page asks GitHub for the latest release at build time, so
  it changes only when the site is rebuilt after a release.
- `.github/workflows/website.yml` deploys the site to GitHub Pages from
  `main` (#601), with the address and base path Pages reports, and the
  page checks run under that base path before it deploys.
- `npm audit` reports a moderate advisory in `css-what` through `svgo`,
  which Astro uses at build time only to optimise SVGs; nothing from it
  ships in the pages.
