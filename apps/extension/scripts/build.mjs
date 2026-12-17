// Builds the extension into dist/, a folder Chrome loads unpacked
// (ADR 0031): compiles the TypeScript with tsc, copies the compiled
// scripts and the other files from src/, then checks the manifest.

import { execFileSync } from "node:child_process";
import { cpSync, existsSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const src = join(root, "src");
const compiled = join(root, ".build");
const dist = join(root, "dist");

const tsc = join(root, "node_modules", ".bin", process.platform === "win32" ? "tsc.cmd" : "tsc");
rmSync(compiled, { recursive: true, force: true });
execFileSync(tsc, ["-p", join(root, "tsconfig.json")], { stdio: "inherit", cwd: root });

rmSync(dist, { recursive: true, force: true });
cpSync(join(compiled, "src"), dist, { recursive: true });

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? walk(path) : [path];
  });
}
for (const file of walk(src)) {
  if (file.endsWith(".ts")) continue;
  cpSync(file, join(dist, relative(src, file)));
}

const { checkManifest } = await import(join(compiled, "tools", "manifest-check.js"));
const files = {
  exists: (path) => existsSync(join(dist, path)),
  read: (path) => (existsSync(join(dist, path)) ? readFileSync(join(dist, path), "utf8") : undefined),
};
const manifest = JSON.parse(readFileSync(join(dist, "manifest.json"), "utf8"));
const problems = checkManifest(manifest, files);
if (problems.length > 0) {
  for (const problem of problems) console.error(`extension: ${problem}`);
  process.exit(1);
}
console.log(`extension: built ${relative(process.cwd(), dist) || "."} (load it unpacked in chrome://extensions)`);
