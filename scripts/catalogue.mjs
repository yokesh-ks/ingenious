#!/usr/bin/env node
// The shared interface text in locales/ (ADR 0026): which keys every surface
// uses, and each translation's review record (#644) and glossary (#645).
// It took over these checks from the Dioxus UI's i18n crate when that was
// removed (#773); the fingerprints and records are unchanged.
//
// Usage:
//   node scripts/catalogue.mjs check [--terms]   unused keys, review records, glossary
//   node scripts/catalogue.mjs stamp <code> [--reviewed] [keys..]
//   node scripts/catalogue.mjs prune             drop keys no surface uses
//   node scripts/catalogue.mjs coverage
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const locales = join(root, "locales");
const SOURCE = "en";
const PLURALS = ["zero", "one", "two", "few", "many", "other"];

// ---- the catalogues ---------------------------------------------------

const readJson = (path, fallback) => (existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : fallback);
const writeJson = (path, value) => writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);

/** The language codes with a catalogue, English first. */
export function languages() {
  const ids = readdirSync(locales)
    .filter((f) => f.endsWith(".json") && !f.endsWith(".meta.json") && f !== "glossary.json")
    .map((f) => f.replace(/\.json$/, ""));
  return [SOURCE, ...ids.filter((id) => id !== SOURCE).toSorted()];
}
const texts = (id) => readJson(join(locales, `${id}.json`), {});
const meta = (id) => readJson(join(locales, `${id}.meta.json`), {});

// ---- review records (#644) --------------------------------------------

/** A stable fingerprint of an English text: FNV-1a, 64 bits, in hex. */
export function fingerprint(text) {
  let hash = 0xcbf29ce484222325n;
  for (const byte of Buffer.from(text, "utf8")) {
    hash ^= BigInt(byte);
    hash = (hash * 0x100000001b3n) & 0xffffffffffffffffn;
  }
  return hash.toString(16).padStart(16, "0");
}

/** Each English key's state in one translation. */
export function report(english, translation, record) {
  const out = { reviewed: [], draft: [], stale: [], unrecorded: [], missing: [] };
  for (const [key, text] of Object.entries(english).toSorted(([a], [b]) => (a < b ? -1 : 1))) {
    if (!translation[key]) {
      out.missing.push(key);
      continue;
    }
    const entry = record.strings?.[key];
    if (!entry || !["draft", "reviewed"].includes(entry.status) || typeof entry.source !== "string")
      out.unrecorded.push(key);
    else if (entry.source !== fingerprint(text)) out.stale.push(key);
    else out[entry.status].push(key);
  }
  return out;
}

/** The record with `keys` stamped at `status`, dropping keys English no longer has. */
export function stamp(english, record, keys, status) {
  const strings = Object.fromEntries(
    Object.entries(record.strings ?? {}).filter(([key]) => key in english),
  );
  for (const key of keys)
    if (key in english) strings[key] = { source: fingerprint(english[key]), status };
  const sorted = Object.fromEntries(Object.entries(strings).toSorted(([a], [b]) => (a < b ? -1 : 1)));
  return { ...record, strings: sorted };
}

// ---- the glossary (#645) ----------------------------------------------

const joins = (c) => c !== undefined && /[\p{L}\p{N}_]/u.test(c);

/** Whether `word` stands alone in `text`, not inside a longer word. */
export function containsWord(text, word, exact) {
  const hay = exact ? text : text.toLowerCase();
  const needle = exact ? word : word.toLowerCase();
  if (!needle) return false;
  for (let at = hay.indexOf(needle); at !== -1; at = hay.indexOf(needle, at + 1)) {
    const before = [...hay.slice(0, at)].at(-1);
    const after = [...hay.slice(at + needle.length)][0];
    if (!joins(before) && !joins(after)) return true;
  }
  return false;
}

/** Code in backticks and command-line flags, which no language translates. */
export function code(text) {
  const out = [];
  for (const m of text.matchAll(/`[^`]*`/g)) out.push(m[0]);
  for (const m of text.matchAll(/(^|[\s(])(--[A-Za-z][A-Za-z0-9_-]*)/g)) out.push(m[2]);
  return out;
}

export function glossary(source = readJson(join(locales, "glossary.json"), {})) {
  const keep = source.keep ?? [];
  const terms = source.terms ?? {};
  return {
    broken(english, translation) {
      const out = [];
      for (const term of keep)
        if (containsWord(english, term, true) && !containsWord(translation, term, true))
          out.push(`keeps "${term}" as written`);
      for (const span of code(english))
        if (!translation.includes(span)) out.push(`keeps ${span} as written`);
      return out;
    },
    offGlossary(language, english, translation) {
      const base = language.split("-")[0];
      return Object.entries(terms)
        .filter(([term]) => containsWord(english, term, false) || containsWord(english, `${term}s`, false))
        .filter(([, words]) => {
          const preferred = words[language] ?? words[base];
          return preferred && !preferred.some((word) => containsWord(translation, word, false));
        })
        .map(([term]) => term);
    },
  };
}

// ---- which keys the surfaces use --------------------------------------

const isKey = (text) => /^[a-z][A-Za-z0-9]*(\.[A-Za-z0-9_]+)+$/.test(text);

/** Every quoted literal shaped like a catalogue key. */
export function keyLiterals(text) {
  const out = [];
  for (const m of text.matchAll(/(["'`])([^"'`\n]*)\1/g)) if (isKey(m[2])) out.push(m[2]);
  return out;
}

/** The fixed start of each key built at run time, as in `trajectory.kind.${kind}`. */
export function keyPrefixes(text) {
  return [...text.matchAll(/`([a-z][A-Za-z0-9]*(?:\.[A-Za-z0-9_]+)*\.)\$\{/g)].map((m) => m[1]);
}

/** Android's R.string.android_pair_title names android.pair.title; R.plurals counts. */
export function androidLookups(text) {
  const out = [];
  for (const m of text.matchAll(/R\.(string|plurals)\.(android_[A-Za-z0-9_]+)/g)) {
    const key = m[2].replaceAll("_", ".");
    out.push(key);
    if (m[1] === "plurals") out.push(`${key}.other`);
  }
  return out;
}

function files(dir, extensions, out = []) {
  if (!existsSync(dir)) return out;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (!["node_modules", "dist", "generated", "build"].includes(entry.name)) files(path, extensions, out);
    } else if (extensions.some((ext) => entry.name.endsWith(ext))) out.push(path);
  }
  return out;
}

/** Keys the React UI, the Chrome extension and the Android app look up. */
export function usedKeys() {
  const used = new Set();
  used.prefixes = [];
  const sources = [
    ...files(join(root, "apps/web/src"), [".ts", ".tsx"]),
    ...files(join(root, "apps/extension/src"), [".ts", ".html"]),
    join(root, "apps/extension/tools/locales.ts"),
  ].filter(existsSync);
  for (const file of sources) {
    const text = readFileSync(file, "utf8");
    for (const key of keyLiterals(text)) used.add(key);
    used.prefixes.push(...keyPrefixes(text));
  }
  for (const file of files(join(root, "apps/android/app/src/main"), [".kt"]))
    for (const key of androidLookups(readFileSync(file, "utf8"))) used.add(key);
  return used;
}

export function unusedKeys(english = texts(SOURCE), used = usedKeys()) {
  return Object.keys(english).filter((key) => {
    const form = PLURALS.find((p) => key.endsWith(`.${p}`));
    const base = form ? key.slice(0, -(form.length + 1)) : key;
    return !used.has(key) && !used.has(base) && !(used.prefixes ?? []).some((p) => key.startsWith(p));
  });
}

// ---- commands -----------------------------------------------------------

function check(verbose) {
  const english = texts(SOURCE);
  const words = glossary();
  let failed = false;
  const lines = [];
  for (const key of unusedKeys(english)) {
    console.error(`unused: ${key} is in locales/en.json but no surface uses it`);
    failed = true;
  }
  for (const id of languages().slice(1)) {
    const theirs = texts(id);
    const out = report(english, theirs, meta(id));
    lines.push(`${id} ${out.reviewed.length} reviewed, ${out.draft.length} draft, ${out.stale.length} stale, ${out.missing.length} missing`);
    for (const key of out.stale) console.error(`stale: ${id} ${key}`);
    for (const key of out.unrecorded) {
      console.error(`no review record: ${id} ${key}`);
      failed = true;
    }
    let off = 0;
    for (const [key, text] of Object.entries(english)) {
      const theirText = theirs[key];
      if (!theirText) continue;
      for (const reason of words.broken(text, theirText)) {
        console.error(`glossary: ${id} ${key} ${reason}`);
        failed = true;
      }
      for (const term of words.offGlossary(id, text, theirText)) {
        off += 1;
        if (verbose) console.error(`term: ${id} ${key} does not use the word for "${term}"`);
      }
    }
    const help = join(locales, "help");
    for (const file of existsSync(join(help, id)) ? readdirSync(join(help, id)) : []) {
      const englishPage = join(help, SOURCE, file);
      if (!existsSync(englishPage)) continue;
      for (const reason of words.broken(readFileSync(englishPage, "utf8"), readFileSync(join(help, id, file), "utf8"))) {
        console.error(`glossary: help/${id}/${file} ${reason}`);
        failed = true;
      }
    }
    if (off > 0) lines.push(`${id} ${off} strings off the glossary (--terms lists them)`);
  }
  console.log(`catalogue: ${lines.join("; ")}`);
  if (failed) {
    console.error("record translations with: node scripts/catalogue.mjs stamp <code>");
    console.error("drop unused keys with: node scripts/catalogue.mjs prune");
  }
  return failed ? 1 : 0;
}

function stampCommand(id, args) {
  if (!id || id === SOURCE) {
    console.error("usage: node scripts/catalogue.mjs stamp <code> [--reviewed] [keys..]");
    return 1;
  }
  const english = texts(SOURCE);
  const reviewed = args.includes("--reviewed");
  const named = args.filter((a) => !a.startsWith("--"));
  const current = meta(id);
  let keys = named;
  if (keys.length === 0) {
    const out = report(english, texts(id), current);
    keys = reviewed ? [...out.draft, ...out.stale, ...out.unrecorded] : [...out.stale, ...out.unrecorded];
  }
  const status = reviewed ? "reviewed" : "draft";
  writeJson(join(locales, `${id}.meta.json`), stamp(english, current, keys, status));
  console.log(`recorded ${keys.length} strings of ${id} as ${status}`);
  return 0;
}

function prune() {
  const unused = new Set(unusedKeys());
  for (const id of languages()) {
    const path = join(locales, `${id}.json`);
    const kept = Object.fromEntries(Object.entries(texts(id)).filter(([key]) => !unused.has(key)));
    writeJson(path, kept);
    if (id !== SOURCE && existsSync(join(locales, `${id}.meta.json`)))
      writeJson(join(locales, `${id}.meta.json`), stamp(texts(SOURCE), meta(id), [], "draft"));
  }
  console.log(`dropped ${unused.size} unused keys from every catalogue`);
  return 0;
}

function coverage() {
  const english = Object.keys(texts(SOURCE));
  for (const id of languages().slice(1)) {
    const theirs = texts(id);
    const done = english.filter((key) => theirs[key]).length;
    console.log(`${id.padEnd(8)} ${String(Math.round((done / english.length) * 100)).padStart(3)}%  ${done}/${english.length}`);
  }
  return 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [command, ...args] = process.argv.slice(2);
  const run = {
    check: () => check(args.includes("--terms")),
    stamp: () => stampCommand(args[0], args.slice(1)),
    prune,
    coverage,
  }[command];
  if (!run) {
    console.error("usage: node scripts/catalogue.mjs check [--terms] | stamp <code> [--reviewed] [keys..] | prune | coverage");
    process.exit(1);
  }
  process.exit(run());
}
