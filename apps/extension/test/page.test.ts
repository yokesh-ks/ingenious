import { test } from "node:test";
import assert from "node:assert/strict";
import { MAX_PAGE_TEXT, readable, splitPage, withPage } from "../src/lib/page.js";

const page = { title: "Docs", url: "https://example.com/docs", text: "Line one\n\n\n\nLine two" };

test("a message carries the page below a rule, and the panel splits it back", () => {
  const message = withPage("Sum this up", page);
  assert.equal(message, "Sum this up\n\n---\nPage: Docs\nhttps://example.com/docs\n\nLine one\n\nLine two");
  assert.deepEqual(splitPage(message), { text: "Sum this up", page: "Docs" });
  assert.deepEqual(splitPage("plain"), { text: "plain" });
  assert.equal(withPage("plain", undefined), "plain");
});

test("a long page is cut", () => {
  const message = withPage("x", { ...page, text: "a".repeat(MAX_PAGE_TEXT + 500) });
  assert.ok(message.endsWith("[…the rest of the page was left out]"));
  assert.ok(message.length < MAX_PAGE_TEXT + 200);
});

test("only web and file pages can be read", () => {
  assert.equal(readable("https://example.com"), true);
  assert.equal(readable("http://example.com"), true);
  assert.equal(readable("file:///tmp/a.html"), true);
  assert.equal(readable(undefined), true);
  assert.equal(readable("chrome://settings"), false);
});
