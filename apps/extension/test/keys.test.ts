// The key check for the extension (#643, #654): every key its code and
// its page look up is in locales/en.json. Words written in place of a key
// are caught by `npm run lint`.

import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { ENGLISH } from "./english.js";

// .build/test/ → the package's src/
const src = new URL("../../src/", import.meta.url);

function sources(): [string, string][] {
  return readdirSync(src, { recursive: true })
    .filter((name) => /\.(ts|html|json)$/.test(name) && !name.endsWith(".d.ts"))
    .map((name) => [name, readFileSync(new URL(name, src), "utf8")]);
}

function keysIn(text: string): string[] {
  const found = [...text.matchAll(/["'`](extension\.[A-Za-z0-9_.]+)["'`]/g)].map((match) => match[1]!);
  // The manifest names its strings as __MSG_extension_manifest_name__.
  for (const match of text.matchAll(/__MSG_(extension_[A-Za-z0-9_]+)__/g)) found.push(match[1]!.replace(/_/g, "."));
  return found;
}

test("every key the extension looks up is in the catalogue", () => {
  const missing: string[] = [];
  let count = 0;
  for (const [name, text] of sources()) {
    for (const key of keysIn(text)) {
      count++;
      if (!(key in ENGLISH)) missing.push(`${name}: ${key}`);
    }
  }
  assert.ok(count > 50, `found only ${count} lookups`);
  assert.deepEqual(missing, []);
});

test("every extension key in the catalogue is looked up", () => {
  const used = new Set(sources().flatMap(([, text]) => keysIn(text)));
  assert.deepEqual(
    Object.keys(ENGLISH).filter((key) => !used.has(key)),
    [],
  );
});
