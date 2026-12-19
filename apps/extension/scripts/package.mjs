// Packages the extension for release (#584): builds dist/, sets the
// manifest version to the workspace version in server/Cargo.toml, checks
// the manifest again and writes release/ingenious-extension-<version>.zip,
// the file a person uploads to the Chrome Web Store or loads by hand.
//
// Usage: npm run package [-- --tag v2.0.0]
//   --tag  fail unless the workspace version matches this release tag

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateRawSync } from "node:zlib";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const repo = join(root, "..", "..");
const dist = join(root, "dist");

function fail(message) {
  console.error(`extension: ${message}`);
  process.exit(1);
}

const args = process.argv.slice(2);
const tagAt = args.indexOf("--tag");
const tag = tagAt >= 0 ? args[tagAt + 1] : undefined;
if (tagAt >= 0 && !tag) fail("--tag needs a value such as v2.0.0");

execFileSync(process.execPath, [join(root, "scripts", "build.mjs")], { stdio: "inherit", cwd: root });
const release = await import(join(root, ".build", "tools", "release.js"));
const { checkManifest } = await import(join(root, ".build", "tools", "manifest-check.js"));

const workspace = release.workspaceVersion(readFileSync(join(repo, "server", "Cargo.toml"), "utf8"));
if (!workspace) fail("server/Cargo.toml has no workspace version");
if (tag && tag !== release.tagFor(workspace)) {
  fail(`the tag ${tag} does not match the version ${workspace} in server/Cargo.toml`);
}
const version = release.manifestVersion(workspace);
if (!version) fail(`the version ${workspace} in server/Cargo.toml is not one Chrome can use`);

const manifestPath = join(dist, "manifest.json");
const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
manifest.version = version.version;
if (version.version_name) manifest.version_name = version.version_name;
else delete manifest.version_name;
writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);

const files = {
  exists: (path) => existsSync(join(dist, path)),
  read: (path) => (existsSync(join(dist, path)) ? readFileSync(join(dist, path), "utf8") : undefined),
};
const problems = checkManifest(manifest, files);
if (problems.length > 0) {
  for (const problem of problems) console.error(`extension: ${problem}`);
  process.exit(1);
}

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? walk(path) : [path];
  });
}
const entries = walk(dist).map((path) => ({
  name: relative(dist, path).split(sep).join("/"),
  data: readFileSync(path),
}));
const bytes = release.zip(entries, {
  deflate: (data) => deflateRawSync(data, { level: 9 }),
  crc32: (data) => crc32(data),
});

const out = join(root, "release");
mkdirSync(out, { recursive: true });
const file = join(out, `ingenious-extension-${workspace}.zip`);
writeFileSync(file, bytes);
console.log(`extension: packaged ${relative(process.cwd(), file)} (${entries.length} files, version ${workspace})`);
