import assert from "node:assert/strict";
import { test } from "node:test";
import { rewriteHtmlLinks, rewriteLink } from "../src/markdown/links.mjs";

const options = {
  file: "/repo/docs/reviewer/config.md",
  docsRoot: "/repo/docs",
  repoRoot: "/repo",
  published: { "reviewer/config": "guide", "reviewer/memory": "guide", backup: "guide" },
  base: "/ingenious/",
  repository: "https://github.com/o/r",
  branch: "main",
};

test("a link to a published doc becomes its page under its tab", () => {
  assert.equal(rewriteLink("memory.md", options), "/ingenious/docs/guide/reviewer/memory/");
  assert.equal(rewriteLink("../backup.md#export", options), "/ingenious/docs/guide/backup/#export");
});

test("any other relative link points at the file on GitHub", () => {
  assert.equal(rewriteLink("../PRD.md", options), "https://github.com/o/r/blob/main/docs/PRD.md");
  assert.equal(rewriteLink("../../server/src/main.rs#L3", options), "https://github.com/o/r/blob/main/server/src/main.rs#L3");
});

test("absolute links and fragments are kept", () => {
  for (const url of ["https://example.org", "mailto:a@example.org", "#top", "/x"]) {
    assert.equal(rewriteLink(url, options), url);
  }
});

test("hrefs in rendered HTML are rewritten", () => {
  assert.equal(
    rewriteHtmlLinks('<p><a href="memory.md">Memory</a> <a href="https://e.org/?a=1&amp;b=2">x</a></p>', options),
    '<p><a href="/ingenious/docs/guide/reviewer/memory/">Memory</a> <a href="https://e.org/?a=1&amp;b=2">x</a></p>',
  );
});
