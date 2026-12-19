# 0034. Render the /docs route with Fumadocs

- **Status:** Proposed
- **Date:** 2026-12-19
- **PRD:** §18 Marketing website
- **Related:** 0032

## Context

0032 decided the website has no UI framework integration and no Tailwind:
pages are plain `.astro` files styled on the shared tokens, and the docs
pages (`#600`) are a hand-written `content.config.ts` glob, a `docGroups`
list in `data/docs.mjs`, and a link-rewriter in `markdown/links.mjs`.

That hand-written setup only shows a flat list of groups on the docs
index; it has no per-feature-area grouping, no collapsible nested
navigation, and no search. A survey of Resend's docs
(`resend.com/docs`) showed a clearer pattern: a two-level sidebar
(group → page, each group collapsible) with its own search, which
Fumadocs (fumadocs.dev) provides as a content-source-agnostic Astro
integration.

## Decision

- **Fumadocs is scoped to the `/docs/*` route only.** Every other page
  stays exactly as 0032 decided: plain `.astro`, no framework, no
  Tailwind. The Fumadocs integration, its React islands and its Tailwind
  CSS are only registered on, and only loaded by, the docs layout.
- **Dependencies**, added to `apps/website`'s own `package.json`, used
  only by docs pages: `fumadocs-core`, `fumadocs-ui`, `@fumadocs/astro`,
  `@astrojs/react`, `react`, `react-dom`, `tailwindcss`,
  `@tailwindcss/vite`.
- **The repository's docs stay the single source.** `docs/*.md` at the
  repository root stays the canonical, `.md` copy every other tool
  (`check-links.mjs`, GitHub's own renderer, editors) reads. Fumadocs'
  Astro loader (`pageLoader`) only reads `.mdx` files from one directory,
  so a build step (`scripts/sync-docs.mjs`) copies each doc named in
  `docGroups` into `apps/website/content/docs/<id>.mdx` unchanged, save
  for the extension. Nothing but that generated mirror uses `.mdx`; it is
  Git-ignored and rebuilt by `npm run build`/`npm run dev`, never edited
  by hand.
- **`docGroups` becomes nested, under two tabs.** `data/docs.mjs` keeps
  every doc's id and its feature-area group, and now also says which of
  two Fumadocs root-folder tabs the group belongs to: **Guide** (Running
  Ingenious, Working with agents, Reviewer — how to use Ingenious) and
  **Reference** (Packages — manifest/lockfile/registry formats). The sync
  script writes each tab to its own `content/docs/<tab>/meta.json`
  (`root: true`), so `/docs/guide/*` and `/docs/reference/*` are separate
  page trees with a visible top tab bar (`tabMode: "top"` in
  `lib/layout.shared.tsx`) switching between them, the way
  `resend.com/docs` and `deepseek-harness.github.io` both do.
- **Fumadocs' own search route** (`/docs/api/search`) replaces having no
  search; it indexes only the synced `.mdx` files, so it never serves
  anything beyond what `docGroups` already publishes.

## Alternatives considered

- **Reproduce the same grouping in plain Astro, no new dependency.**
  Consistent with 0032 and the simplest option under Principle VIII, but
  it means hand-writing the collapsible nested sidebar and a search index
  ourselves, which is exactly what Fumadocs already does well; scoping
  Fumadocs to one route keeps the rest of 0032 intact while buying that.
- **Apply Fumadocs to the whole site.** Rejected: every other page is a
  handful of static sections with no navigation tree to manage, so the
  framework and Tailwind would be dead weight there.
- **Author docs directly as `.mdx` in `docs/`.** Rejected: it would
  change the canonical file format for every doc, not just the published
  ones, and ripple into `check-links.mjs`, `check-notice.sh` and other
  tooling that assumes `.md`.

## Consequences

- `apps/website` gains a build-time step and a generated,
  Git-ignored `content/docs/` mirror; `npm run build` and `npm run dev`
  must run the sync before Astro reads the collection.
- A doc whose Markdown isn't valid MDX (an unescaped `<` or `{`) fails
  the sync or the Fumadocs build; such a doc needs a small rewrite in
  `docs/` itself (still a `.md` file) before it can be published.
- The "view this page's source on GitHub" link keeps pointing at the
  `.md` file in `docs/`, not the generated `.mdx` mirror.
- Every other page on the site stays untouched by this change, so 0032
  still describes them.
