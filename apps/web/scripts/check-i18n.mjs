#!/usr/bin/env node
// Checks the UI's string catalogue against the code (PRD §6.2 Languages).
//
// Fails when a component asks for a key the English catalogue does not hold,
// or when a translation drops or renames a placeholder or marked part.
// Reports, without failing, a catalogue key no component uses, and a key a
// translation has not caught up with (such a language is not offered).
//
// Usage: node scripts/check-i18n.mjs   (from apps/web)

import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

/** A call that looks a message up: t("key"), tCount("key", n), tRich("key", …). */
const CALL = /\bt(Count|Rich)?\(\s*(["'])([^"'\n]+)\2/g;
/** Any string literal shaped like a catalogue key, such as a key kept in a table. */
const LITERAL = /(["'`])([a-z][A-Za-z0-9]*(?:\.[A-Za-z0-9_]+)+)\1/g;
/** A plural form's suffix: a counted message is used through its base key. */
const PLURAL = /\.(zero|one|two|few|many|other)$/;

const SKIPPED_DIRS = new Set(["__tests__", "node_modules", "stories", "test"]);

/** The source files whose text the catalogue serves. */
export function sourceFiles(dir) {
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (!SKIPPED_DIRS.has(entry.name)) out.push(...sourceFiles(path));
    } else if (/\.tsx?$/.test(entry.name) && !/\.(test|stories|d)\.tsx?$/.test(entry.name)) {
      out.push(path);
    }
  }
  return out;
}

const marks = (text) => [...text.matchAll(/\{(\w+)\}|<\/?(\w+)>/g)].map((match) => match[0]).sort();

/**
 * Compares the catalogues with the sources.
 * @param {{ english: Record<string, string>, translations: Record<string, Record<string, string>>,
 *   sources: { file: string, text: string }[] }} input
 */
export function checkCatalogue({ english, translations, sources }) {
  const missing = [];
  const used = new Set();
  for (const { file, text } of sources) {
    for (const match of text.matchAll(CALL)) {
      const counted = match[1] === "Count";
      const key = match[3];
      const known = counted ? `${key}.other` in english : key in english;
      if (!known) {
        const line = text.slice(0, match.index).split("\n").length;
        missing.push({ file, line, key: counted ? `${key}.other` : key });
      }
    }
    for (const match of text.matchAll(LITERAL)) used.add(match[2]);
  }
  const unused = Object.keys(english).filter(
    (key) => !used.has(key) && !used.has(key.replace(PLURAL, "")),
  );

  const mismatched = [];
  const untranslated = {};
  const extra = {};
  for (const [locale, messages] of Object.entries(translations)) {
    untranslated[locale] = Object.keys(english).filter((key) => !(key in messages));
    extra[locale] = Object.keys(messages).filter(
      (key) =>
        !(key in english) && !(PLURAL.test(key) && `${key.replace(PLURAL, "")}.other` in english),
    );
    for (const [key, text] of Object.entries(messages)) {
      if (!(key in english)) continue;
      if (marks(text).join() !== marks(english[key]).join()) mismatched.push({ locale, key });
    }
  }
  return { missing, unused, mismatched, untranslated, extra };
}

function main() {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const localesDir = join(root, "../../locales");
  const read = (name) => JSON.parse(readFileSync(join(localesDir, name), "utf8"));
  const english = read("en.json");
  const translations = {};
  for (const name of readdirSync(localesDir)) {
    if (/^[A-Za-z-]+\.json$/.test(name) && name !== "en.json" && name !== "glossary.json")
      translations[name.slice(0, -5)] = read(name);
  }
  const sources = sourceFiles(join(root, "src")).map((path) => ({
    file: relative(root, path),
    text: readFileSync(path, "utf8"),
  }));
  const result = checkCatalogue({ english, translations, sources });

  for (const { file, line, key } of result.missing) {
    console.error(`${file}:${line}: "${key}" is not in the catalogue (locales/en.json)`);
  }
  for (const { locale, key } of result.mismatched) {
    console.error(
      `${locale}.json: "${key}" does not keep the English placeholders and marked parts`,
    );
  }
  for (const key of result.unused) console.warn(`unused key: "${key}"`);
  for (const [locale, keys] of Object.entries(result.untranslated)) {
    if (keys.length)
      console.warn(`${locale}.json: ${keys.length} keys not translated yet, so it is not offered`);
  }
  for (const [locale, keys] of Object.entries(result.extra)) {
    for (const key of keys) console.warn(`${locale}.json: "${key}" is not an English key`);
  }

  const failed = result.missing.length + result.mismatched.length;
  const total = Object.keys(english).length;
  if (failed) {
    console.error(`i18n: ${failed} problems`);
    process.exit(1);
  }
  console.log(`i18n: ok (${total} keys, ${result.unused.length} unused)`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) main();
