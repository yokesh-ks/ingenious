import assert from "node:assert/strict";
import { test } from "node:test";
import { formatSize, pickDownloads } from "../src/data/downloads.ts";

const asset = (name) => ({ name, browser_download_url: `https://example.org/${name}`, size: 2048 });
const release = (names, extra = {}) => ({
  tag_name: "v0.2.0",
  name: "Ingenious v0.2.0",
  html_url: "https://example.org/v0.2.0",
  published_at: "2026-12-17T00:00:00Z",
  draft: false,
  prerelease: false,
  assets: names.map(asset),
  ...extra,
});

test("every artefact the release has is listed, in platform order", () => {
  const found = pickDownloads(
    release([
      "ingenious-extension-0.2.0.zip",
      "Ingenious_0.2.0_x64-setup.exe",
      "Ingenious_0.2.0_amd64.AppImage",
      "Ingenious_0.2.0_aarch64.dmg",
      "Ingenious.app.zip",
      "SHA256SUMS",
    ]),
  );
  assert.deepEqual(
    found.map((d) => [d.platform, d.name]),
    [
      ["macOS", "Ingenious_0.2.0_aarch64.dmg"],
      ["Windows", "Ingenious_0.2.0_x64-setup.exe"],
      ["Linux", "Ingenious_0.2.0_amd64.AppImage"],
      ["Chrome extension", "ingenious-extension-0.2.0.zip"],
    ],
  );
});

test("a missing artefact is left out, not shown empty", () => {
  const found = pickDownloads(release(["Ingenious_0.2.0_aarch64.dmg"]));
  assert.deepEqual(found.map((d) => d.platform), ["macOS"]);
  assert.ok(!found.some((d) => d.platform === "Android"));
});

test("no release, or a draft, offers nothing", () => {
  assert.deepEqual(pickDownloads(null), []);
  assert.deepEqual(pickDownloads(release(["a.dmg"], { draft: true })), []);
});

test("sizes read in KB or MB", () => {
  assert.equal(formatSize(2048), "2 KB");
  assert.equal(formatSize(5 * 1024 * 1024), "5.0 MB");
});
