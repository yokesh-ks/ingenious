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
    text.split("\n").forEach((line, index) => {
      for (const [pattern, why] of rules) {
        if (pattern.test(line)) problems.push(`${name}:${index + 1}: ${why}`);
      }
    });
  } else if (file.endsWith(".html")) {
    if (pageRule.test(text)) problems.push(`${name}: loads a script or style from outside the extension`);
    if (inlineScript.test(text)) problems.push(`${name}: has an inline script, which Manifest V3 blocks; use a file`);
  }
}

if (problems.length > 0) {
  for (const problem of problems) console.error(`extension lint: ${problem}`);
  process.exit(1);
}
console.log("extension lint: ok");
