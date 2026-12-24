// Checks apps/web's use of the shared catalogue (ADR 0026). Used by
// src/i18n/catalogue.test.ts and, with --coverage, prints each language's
// coverage: node scripts/i18n-check.mjs --coverage
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
export const appRoot = join(here, "..");
export const localesDir = join(appRoot, "../../locales");

/** Keys the web app owns; an unused one of these fails the check. */
export const WEB_PREFIX = "web.";

const CALL = /\b(t|tn|tRich)\(\s*(["'])([^"'\n]+)\2/g;
const LITERAL = /(["'`])([a-z][A-Za-z0-9]*(?:\.[A-Za-z0-9_]+)+)\1/g;
const PLURAL = /\.(zero|one|two|few|many|other)$/;
const IGNORE = "i18n: not translatable";
const SKIP_DIRS = new Set(["node_modules", "generated", "test"]);

export function sourceFiles(dir = join(appRoot, "src")) {
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (!SKIP_DIRS.has(entry.name)) out.push(...sourceFiles(path));
    } else if (
      /\.tsx?$/.test(entry.name) &&
      !/\.(test|d)\.tsx?$/.test(entry.name) &&
      entry.name !== "routeTree.gen.ts"
    ) {
      out.push(path);
    }
  }
  return out;
}

export function readCatalogues() {
  const files = readdirSync(localesDir).filter(
    (f) => f.endsWith(".json") && !f.endsWith(".meta.json") && f !== "glossary.json",
  );
  const all = Object.fromEntries(
    files.map((f) => [
      f.replace(/\.json$/, ""),
      JSON.parse(readFileSync(join(localesDir, f), "utf8")),
    ]),
  );
  const { en, ...translations } = all;
  return { english: en, translations };
}

const marks = (text) => [...text.matchAll(/\{(\w+)\}|<\/?(\w+)>/g)].map((m) => m[0]).toSorted();

/** Text written straight into a view: JSX text, or a labelling attribute. */
function writtenText(file, text) {
  // Vendored shadcn components are checked when adopted; the gallery is a developer page.
  if (!file.endsWith(".tsx") || file.includes("/components/ui/") || file.includes("/gallery/"))
    return [];
  const found = [];
  const lines = text.split("\n");
  lines.forEach((line, i) => {
    if (line.includes(IGNORE) || (lines[i - 1] ?? "").includes(IGNORE)) return;
    // An arrow (=>) is code, not the end of a tag.
    const jsxText = /(?<![=-])>\s*([A-Za-z][^<>{}]*[A-Za-z.!?])\s*</.exec(line);
    const attr = /\b(title|aria-label|placeholder|alt|label)="([^"]*[A-Za-z]{2}[^"]*)"/.exec(line);
    for (const hit of [jsxText?.[1], attr?.[2]]) {
      if (hit && /[A-Za-z]{2}/.test(hit)) found.push({ line: i + 1, text: hit.trim() });
    }
  });
  return found;
}

export function check() {
  const { english, translations } = readCatalogues();
  const missing = [];
  const written = [];
  const used = new Set();
  for (const file of sourceFiles()) {
    const text = readFileSync(file, "utf8");
    const rel = relative(appRoot, file);
    for (const m of text.matchAll(CALL)) {
      const key = m[1] === "tn" ? `${m[3]}.other` : m[3];
      if (!(key in english))
        missing.push(`${rel}:${text.slice(0, m.index).split("\n").length} ${key}`);
    }
    for (const m of text.matchAll(LITERAL)) used.add(m[2]);
    for (const w of writtenText(file, text)) written.push(`${rel}:${w.line} "${w.text}"`);
  }
  const unused = Object.keys(english).filter(
    (key) => key.startsWith(WEB_PREFIX) && !used.has(key) && !used.has(key.replace(PLURAL, "")),
  );
  const mismatched = [];
  for (const [locale, messages] of Object.entries(translations)) {
    for (const [key, value] of Object.entries(messages)) {
      if (key in english && marks(value).join() !== marks(english[key]).join())
        mismatched.push(`${locale} ${key}`);
    }
  }
  return { missing, unused, mismatched, written };
}

export function coverage() {
  const { english, translations } = readCatalogues();
  const total = Object.keys(english).length;
  return Object.entries(translations).map(([locale, messages]) => {
    const done = Object.keys(english).filter(
      (k) => typeof messages[k] === "string" && messages[k] !== "",
    ).length;
    return { locale, done, total, percent: Math.round((done / total) * 100) };
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.includes("--coverage")) {
    for (const row of coverage())
      console.warn(
        `${row.locale.padEnd(8)} ${String(row.percent).padStart(3)}%  ${row.done}/${row.total}`,
      );
  } else {
    const result = check();
    const problems = Object.entries(result).flatMap(([kind, list]) =>
      list.map((item) => `${kind}: ${item}`),
    );
    for (const p of problems) console.error(p);
    process.exit(problems.length ? 1 : 0);
  }
}
