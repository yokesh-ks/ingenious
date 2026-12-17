// Basic accessibility checks on the built pages in dist/ (#598). It reads
// the HTML Astro wrote, so run it after `npm run build`:
//
// - the page declares its language and has one main landmark and one h1;
// - headings never skip a level;
// - every image has alt text (empty for decoration);
// - every link and button has a name a screen reader can say;
// - ids are unique;
// - every link inside the site leads to a built page, and every page is
//   linked from another one;
// - the text colours the site uses contrast with their grounds at 4.5:1
//   or more, in the light and the dark theme.

import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(root, "dist");

function pages(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return pages(path);
    return path.endsWith(".html") ? [path] : [];
  });
}

const textOf = (html) =>
  html
    .replace(/<[^>]*\balt="([^"]*)"[^>]*>/g, " $1 ")
    .replace(/<[^>]+>/g, " ")
    .replace(/&[a-z#0-9]+;/gi, "x")
    .trim();
const attr = (tag, name) => tag.match(new RegExp(`\\s${name}="([^"]*)"`))?.[1];

export function checkPage(html) {
  const problems = [];
  const body = html.replace(/<script[\s\S]*?<\/script>/g, "").replace(/<style[\s\S]*?<\/style>/g, "");
  if (!/<html[^>]*\slang="[^"]+"/.test(body)) problems.push("<html> has no lang");
  if ((body.match(/<main[\s>]/g) ?? []).length !== 1) problems.push("needs exactly one <main>");
  if ((body.match(/<h1[\s>]/g) ?? []).length !== 1) problems.push("needs exactly one <h1>");

  let last = 0;
  for (const [, level] of body.matchAll(/<h([1-6])[\s>]/g)) {
    const n = Number(level);
    if (n > last + 1) problems.push(`<h${n}> follows <h${last || "none"}>, skipping a level`);
    last = n;
  }

  for (const [tag] of body.matchAll(/<img\b[^>]*>/g)) {
    if (attr(tag, "alt") === undefined) problems.push(`image without alt: ${tag.slice(0, 80)}`);
  }
  for (const [whole, tag, open, inner] of body.matchAll(/<(a|button)\b([^>]*)>([\s\S]*?)<\/\1>/g)) {
    if (!attr(` ${open}`, "aria-label") && !textOf(inner)) {
      problems.push(`<${tag}> without a name: ${whole.slice(0, 80)}`);
    }
  }
  const ids = [...body.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]);
  for (const id of new Set(ids.filter((id, i) => ids.indexOf(id) !== i))) {
    problems.push(`id "${id}" is used more than once`);
  }
  return problems;
}

// Links inside the site: `pages` maps each page's URL path (under
// `base`) to its HTML. Returns the problems found.
export function checkLinks(pages, base = "/") {
  const problems = [];
  const linked = new Set();
  for (const [from, html] of Object.entries(pages)) {
    for (const [, href] of html.matchAll(/<a\b[^>]*\shref="([^"]*)"/g)) {
      if (/^[a-z]+:|^\/\//i.test(href) || href.startsWith("#")) continue;
      const path = new URL(href, `https://site${from}`).pathname;
      const target = path.endsWith("/") ? path : `${path}/`;
      if (!target.startsWith(base)) {
        problems.push(`${from}: link to ${href} is outside the base path ${base}`);
      } else if (!(target in pages)) {
        problems.push(`${from}: link to ${href} leads to no page`);
      } else if (target !== from) {
        linked.add(target);
      }
    }
  }
  for (const path of Object.keys(pages)) {
    if (path !== base && path !== `${base}404/` && !linked.has(path)) {
      problems.push(`${path}: no other page links here`);
    }
  }
  return problems;
}

// Contrast, WCAG 2 relative luminance.
function luminance(hex) {
  const [r, g, b] = hex
    .replace("#", "")
    .match(/../g)
    .map((h) => parseInt(h, 16) / 255)
    .map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a, b) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

// Text colour on ground, as the site's styles pair them.
export const PAIRS = [
  ["ink", "ground"],
  ["ink", "surface"],
  ["ink", "surface-raised"],
  ["ink-muted", "ground"],
  ["ink-muted", "surface"],
  ["ink-muted", "surface-raised"],
  ["proof", "ground"],
  ["proof", "surface"],
  ["on-iron", "iron"],
  ["on-iron-muted", "iron"],
];

export function themes(css) {
  const out = {};
  for (const [, selector, block] of css.matchAll(/([^{}]+)\{([^}]*)\}/g)) {
    const name = /data-theme="dark"/.test(selector) ? "dark" : /data-theme="light"/.test(selector) ? "light" : null;
    if (!name) continue;
    out[name] = Object.fromEntries(
      [...block.matchAll(/--([\w-]+):\s*(#[0-9a-fA-F]{6})\s*;/g)].map((m) => [m[1], m[2]]),
    );
  }
  return out;
}

export function checkContrast(css) {
  const problems = [];
  for (const [theme, tokens] of Object.entries(themes(css))) {
    for (const [fg, bg] of PAIRS) {
      if (!tokens[fg] || !tokens[bg]) {
        problems.push(`${theme}: token --${fg} or --${bg} is missing`);
        continue;
      }
      const ratio = contrast(tokens[fg], tokens[bg]);
      if (ratio < 4.5) problems.push(`${theme}: --${fg} on --${bg} is ${ratio.toFixed(2)}:1, below 4.5:1`);
    }
  }
  return problems;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const problems = [];
  const found = pages(dist);
  if (found.length === 0) problems.push("dist/ has no pages; run npm run build first");
  const base = (process.env.SITE_BASE ?? "/").replace(/\/?$/, "/");
  const byUrl = {};
  for (const path of found) {
    const html = readFileSync(path, "utf8");
    for (const p of checkPage(html)) problems.push(`${relative(root, path)}: ${p}`);
    const page = relative(dist, path).replace(/(^|\/)index\.html$/, "$1").replace(/\.html$/, "/");
    byUrl[`${base}${page}`] = html;
  }
  problems.push(...checkLinks(byUrl, base));
  const tokens = readFileSync(join(root, "..", "..", "docs", "design", "tokens.css"), "utf8");
  for (const p of checkContrast(tokens)) problems.push(`docs/design/tokens.css: ${p}`);
  if (problems.length) {
    console.error(problems.join("\n"));
    process.exit(1);
  }
  console.log(`pages: ${found.length} checked, ok`);
}
