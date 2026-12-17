import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { checkManifest, pageReferences, type Files } from "../tools/manifest-check.js";

// .build/test/ → the package root
const source = (path: string) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

const built: Record<string, string> = {
  "background.js": "",
  "sidepanel/index.html": source("src/sidepanel/index.html"),
  "sidepanel/panel.js": "",
  "sidepanel/panel.css": "",
  "_locales/en/messages.json": JSON.stringify({
    extension_manifest_name: { message: "Ingenious" },
    extension_manifest_description: { message: "Use Ingenious beside the page you are on." },
    extension_manifest_actionTitle: { message: "Open Ingenious" },
  }),
};
const files = (contents: Record<string, string> = built): Files => ({
  exists: (path) => path in contents,
  read: (path) => contents[path],
});
const manifest = () => JSON.parse(source("src/manifest.json")) as Record<string, unknown>;

test("the extension's own manifest passes", () => {
  assert.deepEqual(checkManifest(manifest(), files()), []);
});

test("the side panel page loads its script and style", () => {
  assert.deepEqual(pageReferences(built["sidepanel/index.html"]!), ["panel.css", "panel.js"]);
});

test("a permission off the allow-list fails the build", () => {
  const asks = { ...manifest(), permissions: ["sidePanel", "tabs"], host_permissions: ["<all_urls>"] };
  assert.deepEqual(checkManifest(asks, files()), [
    'permission "tabs" is not on the allow-list in tools/manifest-check.ts',
    'host permission "<all_urls>" is not on the allow-list in tools/manifest-check.ts',
  ]);
});

test("a missing service worker or panel page fails the build", () => {
  const { "background.js": _worker, "sidepanel/index.html": _page, ...rest } = built;
  assert.deepEqual(checkManifest(manifest(), files(rest)), [
    "background.service_worker background.js is not in the build",
    "side_panel.default_path sidepanel/index.html is not in the build",
  ]);
});

test("Manifest V2, a bad version or a loose policy fails the build", () => {
  const old = {
    ...manifest(),
    manifest_version: 2,
    version: "1.0-beta",
    content_security_policy: { extension_pages: "script-src 'self' 'unsafe-eval'" },
  };
  assert.deepEqual(checkManifest(old, files()), [
    "manifest_version must be 3",
    'version "1.0-beta" is not one to four dot-separated numbers',
    "content_security_policy must not allow eval, inline scripts or remote sources",
  ]);
});

test("a page that loads a remote script or a missing file fails the build", () => {
  const page = '<script type="module" src="https://cdn.example/x.js"></script><link rel="stylesheet" href="gone.css">';
  assert.deepEqual(checkManifest(manifest(), files({ ...built, "sidepanel/index.html": page })), [
    "sidepanel/index.html loads https://cdn.example/x.js from outside the extension",
    "sidepanel/index.html loads gone.css, which is not in the build",
  ]);
});

test("each __MSG_ name needs a message in the default locale", () => {
  const { ["_locales/en/messages.json"]: _messages, ...rest } = built;
  assert.deepEqual(checkManifest(manifest(), files(rest)), ["_locales/en/messages.json is not in the build"]);
  const partial = { ...built, "_locales/en/messages.json": JSON.stringify({ extension_manifest_name: { message: "Ingenious" } }) };
  assert.deepEqual(checkManifest(manifest(), files(partial)), [
    "__MSG_extension_manifest_description__ has no message in _locales/en/messages.json",
    "__MSG_extension_manifest_actionTitle__ has no message in _locales/en/messages.json",
  ]);
  const { default_locale: _locale, ...noLocale } = manifest();
  assert.deepEqual(checkManifest(noLocale, files()), ["default_locale is missing, which __MSG_ names need"]);
});
