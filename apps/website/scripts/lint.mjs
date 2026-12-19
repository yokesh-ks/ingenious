// Checks what astro check does not (#597): pages and styles take their
// colours from the shared tokens rather than literals, and every page
// uses the Base layout, which loads those tokens.

import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const src = join(root, "src");

function files(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

const colour = /#[0-9a-fA-F]{3,8}\b|\b(?:rgb|rgba|hsl|hsla|oklch|oklab)\s*\(/;
const problems = [];

for (const path of files(src)) {
  const name = relative(root, path);
  if (!/\.(astro|css|ts|mjs|md|mdx)$/.test(path)) continue;
  const text = readFileSync(path, "utf8");
  // Blank out block comments, keeping their newlines so line numbers hold.
  const uncommented = text.replace(/\/\*[\s\S]*?\*\//g, (c) => c.replace(/[^\n]/g, " "));
  uncommented.split("\n").forEach((line, i) => {
    // Strip line comments, URL fragments and HTML entities, which can look
    // like colours (an issue number such as #597 is valid hex).
    const code = line
      .replace(/(^|\s)\/\/.*$/, "")
      .replace(/href="[^"]*"/g, "")
      .replace(/&#\w+;/g, "");
    if (/\.(astro|css)$/.test(path) && colour.test(code)) {
      problems.push(`${name}:${i + 1}: use a token from docs/design/tokens.css, not a colour literal`);
    }
  });
  // The /docs route (ADR 0034) uses Fumadocs' own layout, not Base, by
  // design: it is the one place the site's framework-free rule (0032)
  // does not apply.
  const usesDocsLayout = /import DocsLayout from/.test(text);
  if (
    name.startsWith("src/pages/") &&
    path.endsWith(".astro") &&
    !/import Base from/.test(text) &&
    !usesDocsLayout
  ) {
    problems.push(`${name}: wrap the page in the Base layout so it loads the shared tokens`);
  }
}

const base = readFileSync(join(src, "layouts", "Base.astro"), "utf8");
if (!base.includes("docs/design/tokens.css")) {
  problems.push("src/layouts/Base.astro: import docs/design/tokens.css");
}

if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log("website lint: ok");
