// Turns the shared catalogue in locales/ into the Android app's string
// resources (ADR 0026, #653). The app's build runs this before it merges
// resources and writes into build/generated/catalogue/res:
//
// - values[-qualifier]/strings.xml with every `android.` key, as
//   <string> or, for counted keys (`.one`, `.other`, …), <plurals>;
// - xml/locales_config.xml listing the languages, for Android's per-app
//   language setting.
//
// A key's resource name is the key with dots turned into underscores
// (`android.pair.title` is R.string.android_pair_title), so key parts are
// letters and digits only and the name maps back to the key, which the
// catalogue check in apps/ui/app/tests/catalogue.rs relies on.
// Placeholders stay `{name}`; the app fills them itself. Nothing here is
// edited by hand.
//
// Usage: node tools/strings.mjs <out-dir> [locales-dir]

import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const PREFIX = "android.";
export const PLURALS = ["zero", "one", "two", "few", "many", "other"];

/** `android.pair.title` → `android_pair_title`. */
export function resourceName(key) {
  return key.replaceAll(".", "_");
}

/** Why a key can't be a resource name, or null when it can. */
export function badKey(key) {
  const parts = key.split(".");
  if (parts[0] !== "android" || parts.length < 3) return "needs android.<area>.<name>";
  if (!parts.every((p) => /^[a-zA-Z][a-zA-Z0-9]*$/.test(p))) return "parts must be letters and digits";
  return null;
}

/** The values folder for a BCP 47 code: `values-es`, `values-b+zh+Hans`. */
export function valuesFolder(code, base = "en") {
  if (code === base) return "values";
  const parts = code.split("-");
  if (parts.length === 1) return `values-${code}`;
  return `values-b+${parts.join("+")}`;
}

/** Escapes text for an Android string resource. */
export function escapeAndroid(text) {
  let out = text
    .replaceAll("\\", "\\\\")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll("'", "\\'")
    .replaceAll('"', '\\"')
    .replaceAll("\n", "\\n");
  if (out.startsWith("@") || out.startsWith("?")) out = `\\${out}`;
  return out;
}

/**
 * One language's resources from its catalogue: the strings and the
 * counted messages, by resource name, sorted.
 */
export function androidEntries(catalogue) {
  const strings = new Map();
  const plurals = new Map();
  const problems = [];
  for (const [key, text] of Object.entries(catalogue)) {
    if (!key.startsWith(PREFIX) || typeof text !== "string") continue;
    const last = key.slice(key.lastIndexOf(".") + 1);
    if (PLURALS.includes(last)) {
      const base = key.slice(0, key.lastIndexOf("."));
      const problem = badKey(base);
      if (problem) problems.push(`${key}: ${problem}`);
      const forms = plurals.get(resourceName(base)) ?? {};
      forms[last] = text;
      plurals.set(resourceName(base), forms);
    } else {
      const problem = badKey(key);
      if (problem) problems.push(`${key}: ${problem}`);
      strings.set(resourceName(key), text);
    }
  }
  for (const [name, forms] of plurals) {
    if (!("other" in forms)) problems.push(`${name}: a counted message needs .other`);
  }
  const sort = (m) => new Map([...m].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
  return { strings: sort(strings), plurals: sort(plurals), problems };
}

export function stringsXml({ strings, plurals }) {
  const lines = [
    '<?xml version="1.0" encoding="utf-8"?>',
    "<!-- Generated from locales/ by apps/android/tools/strings.mjs. Do not edit. -->",
    "<resources>",
  ];
  for (const [name, text] of strings) {
    lines.push(`    <string name="${name}">${escapeAndroid(text)}</string>`);
  }
  for (const [name, forms] of plurals) {
    lines.push(`    <plurals name="${name}">`);
    for (const form of PLURALS) {
      if (form in forms) lines.push(`        <item quantity="${form}">${escapeAndroid(forms[form])}</item>`);
    }
    lines.push("    </plurals>");
  }
  lines.push("</resources>", "");
  return lines.join("\n");
}

export function localesConfigXml(codes) {
  return [
    '<?xml version="1.0" encoding="utf-8"?>',
    "<!-- Generated from locales/ by apps/android/tools/strings.mjs. Do not edit. -->",
    '<locale-config xmlns:android="http://schemas.android.com/apk/res/android">',
    ...codes.map((code) => `    <locale android:name="${code}" />`),
    "</locale-config>",
    "",
  ].join("\n");
}

/** Reads every catalogue in `dir`: code → { key: text }. */
export function readCatalogues(dir) {
  const out = {};
  for (const name of readdirSync(dir)) {
    const match = /^([A-Za-z]{2,3}(?:-[A-Za-z0-9]+)*)\.json$/.exec(name);
    if (!match || match[1] === "glossary") continue;
    out[match[1]] = JSON.parse(readFileSync(join(dir, name), "utf8"));
  }
  return out;
}

/**
 * Every file to write, by path under the output folder. English is the
 * default resource; a language with none of the app's keys is left out.
 */
export function build(catalogues) {
  const english = androidEntries(catalogues.en ?? {});
  const problems = [...english.problems];
  const files = { [`${valuesFolder("en")}/strings.xml`]: stringsXml(english) };
  const codes = ["en"];
  for (const code of Object.keys(catalogues).sort()) {
    if (code === "en") continue;
    const entries = androidEntries(catalogues[code]);
    for (const name of [...entries.strings.keys(), ...entries.plurals.keys()]) {
      if (!english.strings.has(name) && !english.plurals.has(name)) {
        problems.push(`${code}: ${name} is not in English`);
      }
    }
    if (entries.strings.size + entries.plurals.size === 0) continue;
    files[`${valuesFolder(code)}/strings.xml`] = stringsXml(entries);
    codes.push(code);
  }
  files["xml/locales_config.xml"] = localesConfigXml(codes);
  return { files, codes, problems };
}

function main() {
  const here = dirname(fileURLToPath(import.meta.url));
  const out = resolve(process.argv[2] ?? join(here, "../app/build/generated/catalogue/res"));
  const locales = resolve(process.argv[3] ?? join(here, "../../../locales"));
  const { files, codes, problems } = build(readCatalogues(locales));
  if (problems.length > 0) {
    console.error(`locales/ has keys the Android app can't use:\n${problems.join("\n")}`);
    process.exit(1);
  }
  rmSync(out, { recursive: true, force: true });
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(out, path)), { recursive: true });
    writeFileSync(join(out, path), text);
  }
  console.log(`android strings: ${codes.join(", ")}`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
