// The repository docs the website publishes (#600), grouped as the docs
// index shows them. Paths are relative to docs/ at the repository root,
// without ".md"; each becomes a page at /docs/<path>/. A link in one of
// them to a doc not listed here points at the file on GitHub instead.
//
// Plain JavaScript so both astro.config.mjs and the content collection
// can read it.

export const docGroups = [
  {
    title: "Running Ingenious",
    docs: ["background-host", "pairing", "backup", "security"],
  },
  {
    title: "Working with agents",
    docs: ["rules-and-memory", "search-modes", "usage/providers"],
  },
  {
    title: "Reviewer",
    docs: ["reviewer/config", "reviewer/reviews", "reviewer/memory", "reviewer/metrics"],
  },
  {
    title: "Packages",
    docs: ["packages/manifest", "packages/lockfile", "packages/registry"],
  },
];

export const publishedDocs = docGroups.flatMap((group) => group.docs);

export const repository = "https://github.com/yokesh-ks/ingenious";

// The branch links to unpublished files point at.
export const sourceBranch = "main";
