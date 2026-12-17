// Rejects code Manifest V3 or the security rules forbid (ADR 0031):
// eval, new Function, innerHTML-style HTML injection, string timers and
// scripts or styles loaded from outside the extension. Type checking is
// the other half of `npm run lint`.

import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

const rules = [
  [/\beval\s*\(/, "eval runs text as code, which Manifest V3 forbids"],
  [/\bnew\s+Function\s*\(/, "new Function runs text as code, which Manifest V3 forbids"],
  [/\.(?:inner|outer)HTML\s*=|\binsertAdjacentHTML\s*\(|\bdocument\.write\s*\(/, "set text with textContent or build nodes; HTML strings can carry page content into the extension"],
  [/\bset(?:Timeout|Interval)\s*\(\s*["'`]/, "pass a function to the timer, not a string"],
  [/\bimport\s*\(\s*["'`]https?:/, "load code from the extension, not the network"],
];
// Words a person reads come from the catalogue through t() (#643, #654).
// A literal that must stay as written, such as the product name, is
// marked "// i18n: not translatable" on the line above, or in a page with
// translate="no" on its element.
const NOT_TRANSLATABLE = "i18n: not translatable";
const sentence = /(["'`])[A-Z][A-Za-z']*[ ][a-z][^"'`]*\1/;
const readAttribute = /(?<![\w-])(placeholder|aria-label|alt|title)\s*=\s*"([^"]*)"/gi;
const letters = /\p{L}/u;

function hardCodedInPage(html) {
  const found = [];
  const tags = [...html.matchAll(/<(\/?)([a-zA-Z][a-zA-Z0-9-]*)([^>]*)>/g)];
  tags.forEach((tag, index) => {
    const [whole, closing, name, attributes] = tag;
    const marked = /\btranslate\s*=\s*"no"/.test(attributes);
    if (!closing && !marked) {
      for (const [, attribute, value] of attributes.matchAll(readAttribute)) {
        if (letters.test(value)) found.push(`<${name}> ${attribute}="${value}"; use data-i18n-${attribute.toLowerCase()}`);
      }
    }
    const next = tags[index + 1];
    const end = next ? next.index : html.length;
    const text = html.slice(tag.index + whole.length, end).trim();
    if (text && letters.test(text) && !(name === "script" || name === "style")) {
      // Text belongs to the element opened just before it.
      const owner = closing ? undefined : attributes;
      if (owner === undefined || !(/\btranslate\s*=\s*"no"/.test(owner) || /\bdata-i18n\s*=/.test(owner))) {
        found.push(`"${text}"; put it in locales/en.json and use data-i18n`);
      }
    }
  });
  return found;
}

const pageRule = /<(?:script|link)\b[^>]*?\b(?:src|href)\s*=\s*["'](?:[a-z][a-z0-9+.-]*:|\/\/)/i;
const inlineScript = /<script\b(?![^>]*\bsrc=)[^>]*>\s*\S/i;

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? walk(path) : [path];
  });
}

const problems = [];
for (const file of walk(join(root, "src"))) {
  const text = readFileSync(file, "utf8");
  const name = relative(root, file);
  if (file.endsWith(".ts") && !file.endsWith(".d.ts")) {
    const lines = text.split("\n");
    lines.forEach((line, index) => {
      for (const [pattern, why] of rules) {
        if (pattern.test(line)) problems.push(`${name}:${index + 1}: ${why}`);
      }
      const code = line.trim();
      const comment = code.startsWith("//") || code.startsWith("*") || code.startsWith("/*");
      if (!comment && sentence.test(line) && !(lines[index - 1] ?? "").includes(NOT_TRANSLATABLE)) {
        problems.push(`${name}:${index + 1}: words written in place; put them in locales/en.json and use t()`);
      }
    });
  } else if (file.endsWith(".html")) {
    if (pageRule.test(text)) problems.push(`${name}: loads a script or style from outside the extension`);
    if (inlineScript.test(text)) problems.push(`${name}: has an inline script, which Manifest V3 blocks; use a file`);
    for (const problem of hardCodedInPage(text)) problems.push(`${name}: words written in place: ${problem}`);
  }
}

if (problems.length > 0) {
  for (const problem of problems) console.error(`extension lint: ${problem}`);
  process.exit(1);
}
console.log("extension lint: ok");
