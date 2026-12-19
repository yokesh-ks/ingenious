// Links in the docs the website publishes (#600). Docs link to each other
// as files ("../backup.md#export"); on the website those become pages. A
// relative link to a published doc becomes its page under the site's base
// path (ADR 0034: under its Guide/Reference tab), and any other relative
// link points at the file in the repository on GitHub, so no link on the
// site leads nowhere.

import { dirname, relative, resolve, sep } from "node:path";

export function rewriteLink(url, { file, docsRoot, repoRoot, published, base, repository, branch }) {
  if (!url || /^[a-z][a-z0-9+.-]*:/i.test(url) || url.startsWith("#") || url.startsWith("/")) return url;
  const [path, hash = ""] = url.split("#");
  const target = resolve(dirname(file), decodeURI(path));
  const inDocs = relative(docsRoot, target).split(sep).join("/");
  const fragment = hash ? `#${hash}` : "";
  if (!inDocs.startsWith("..") && inDocs.endsWith(".md")) {
    const id = inDocs.slice(0, -3);
    const tab = published[id];
    if (tab) return `${base}docs/${tab}/${id}/${fragment}`;
  }
  const inRepo = relative(repoRoot, target).split(sep).join("/");
  return `${repository}/blob/${branch}/${inRepo}${fragment}`;
}

// Rewrites every href in a doc's rendered HTML. Astro escapes "&" in
// attributes, so the URL is unescaped before rewriting and escaped after.
export function rewriteHtmlLinks(html, options) {
  return html.replace(/(<a\b[^>]*?\shref=")([^"]*)(")/g, (_, open, href, close) => {
    const url = rewriteLink(href.replaceAll("&amp;", "&"), options);
    return `${open}${url.replaceAll("&", "&amp;")}${close}`;
  });
}

// Rewrites a published doc's rendered HTML. `filePath` is the doc's path
// as the content collection gives it, relative to apps/website, where
// Astro runs.
export function rewriteDocHtml(html, filePath, base, { published, repository, branch }) {
  const repoRoot = resolve("../..");
  return rewriteHtmlLinks(html, {
    file: resolve(filePath),
    docsRoot: resolve(repoRoot, "docs"),
    repoRoot,
    published,
    base,
    repository,
    branch,
  });
}
