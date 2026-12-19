// The repository docs the website publishes (#600), grouped as the docs
// index shows them. Paths are relative to docs/ at the repository root,
// without ".md"; each becomes a page at /docs/<tab>/<path>/. A link in
// one of them to a doc not listed here points at the file on GitHub
// instead.
//
// Plain JavaScript so both astro.config.mjs and the content collection
// can read it.

// The two Fumadocs root-folder tabs (ADR 0034): how-to guides, and
// format/spec reference.
export const docTabs = [
  { slug: "guide", title: "Guide" },
  { slug: "reference", title: "Reference" },
];

export const docGroups = [
  {
    tab: "guide",
    title: "Running Ingenious",
    docs: ["background-host", "pairing", "backup", "security"],
  },
  {
    tab: "guide",
    title: "Working with agents",
    docs: ["rules-and-memory", "search-modes", "usage/providers"],
  },
  {
    tab: "guide",
    title: "Reviewer",
    docs: ["reviewer/config", "reviewer/reviews", "reviewer/memory", "reviewer/metrics"],
  },
  {
    tab: "reference",
    title: "Packages",
    docs: ["packages/manifest", "packages/lockfile", "packages/registry"],
  },
];

// Every published doc's id mapped to the tab it lives under, so a link
// to it can be rewritten to the right page.
export const publishedDocs = Object.fromEntries(docGroups.flatMap((group) => group.docs.map((id) => [id, group.tab])));

export const repository = "https://github.com/yokesh-ks/ingenious";

// The branch links to unpublished files point at.
export const sourceBranch = "main";
