// Mirrors the published docs (#600, ADR 0034) from the repository's
// docs/*.md into content/docs/<tab>/*.mdx, one Fumadocs root folder per
// tab (Guide, Reference), so Fumadocs' Astro loader (which only reads
// .mdx) can render /docs without docs/ itself changing format.
// Generated, Git-ignored; run before `astro dev` or `astro build` (see
// package.json's "predev"/"prebuild").
import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { docGroups, docTabs, publishedDocs, repository, sourceBranch } from "../src/data/docs.mjs";
import { rewriteLink } from "../src/markdown/links.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, "../../..");
const docsRoot = resolve(repoRoot, "docs");
const outDir = resolve(here, "../content/docs");
const base = (process.env.SITE_BASE || "/").replace(/\/?$/, "/");

function rewriteMarkdownLinks(markdown, file) {
  return markdown.replace(/(\]\()([^)]+)(\))/g, (_, open, url, close) => {
    if (/^[a-z][a-z0-9+.-]*:/i.test(url) || url.startsWith("#")) return `${open}${url}${close}`;
    const target = rewriteLink(url, {
      file,
      docsRoot,
      repoRoot,
      published: publishedDocs,
      base,
      repository,
      branch: sourceBranch,
    });
    return `${open}${target}${close}`;
  });
}

await rm(outDir, { recursive: true, force: true });
await mkdir(outDir, { recursive: true });

for (const group of docGroups) {
  for (const id of group.docs) {
    const file = resolve(docsRoot, `${id}.md`);
    const raw = await readFile(file, "utf8");
    const titleMatch = raw.match(/^#\s+(.+)$/m);
    const title = titleMatch ? titleMatch[1].trim() : id;
    const body = titleMatch ? raw.slice(titleMatch.index + titleMatch[0].length).trimStart() : raw;
    const outFile = resolve(outDir, group.tab, `${id}.mdx`);
    await mkdir(dirname(outFile), { recursive: true });
    await writeFile(outFile, `---\ntitle: ${JSON.stringify(title)}\n---\n\n${rewriteMarkdownLinks(body, file)}`);
  }
}

for (const { slug, title } of docTabs) {
  const tabDir = resolve(outDir, slug);
  await mkdir(tabDir, { recursive: true });

  const pages = ["index"];
  for (const group of docGroups.filter((g) => g.tab === slug)) {
    pages.push(`---${group.title}---`);
    pages.push(...group.docs);
  }
  await writeFile(resolve(tabDir, "meta.json"), `${JSON.stringify({ title, root: true, pages }, null, 2)}\n`);
}

await writeFile(
  resolve(outDir, "guide/index.mdx"),
  `---
title: Guide
---

## Quickstart

1. Install Node.js 22 and Git.
2. Run \`npx ingenious\`. It starts the host on your machine and opens
   Ingenious in your browser.
3. Add a model provider in Settings, open a repository in Work, and
   start a session.

To keep agents and schedules running with no window open, see
[Running the host in the background](/docs/guide/background-host/).
`,
);

await writeFile(
  resolve(outDir, "reference/index.mdx"),
  `---
title: Reference
---

Format and spec references for Ingenious: package manifests, the
dependency lockfile and the package registry.
`,
);

console.log(`Synced ${Object.keys(publishedDocs).length} docs into ${outDir}`);
