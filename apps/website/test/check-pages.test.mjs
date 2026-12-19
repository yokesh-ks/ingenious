import assert from "node:assert/strict";
import { test } from "node:test";
import { checkContrast, checkLinks, checkPage, contrast } from "../scripts/check-pages.mjs";

const page = (body) => `<!doctype html><html lang="en"><body><main>${body}</main></body></html>`;

test("a well-formed page passes", () => {
  assert.deepEqual(checkPage(page(`<h1>A</h1><h2>B</h2><h3>C</h3><h2>D</h2><img src="x" alt=""><a href="/">Home</a>`)), []);
});

test("a missing language, main or h1 is reported", () => {
  const problems = checkPage("<html><body><h2>x</h2></body></html>");
  assert.ok(problems.some((p) => p.includes("lang")));
  assert.ok(problems.some((p) => p.includes("<main>")));
  assert.ok(problems.some((p) => p.includes("<h1>")));
});

test("a skipped heading level is reported", () => {
  assert.ok(checkPage(page("<h1>A</h1><h3>C</h3>")).some((p) => p.includes("skipping")));
});

test("images need alt and controls need a name", () => {
  const problems = checkPage(page(`<h1>A</h1><img src="x"><button></button><a href="/"><img src="y" alt=""></a>`));
  assert.ok(problems.some((p) => p.startsWith("image without alt")));
  assert.ok(problems.some((p) => p.startsWith("<button> without a name")));
  assert.ok(problems.some((p) => p.startsWith("<a> without a name")));
  assert.deepEqual(checkPage(page(`<h1>A</h1><button aria-label="Copy"></button><a href="/"><img src="y" alt="Home"></a>`)), []);
});

test("duplicate ids are reported", () => {
  assert.ok(checkPage(page(`<h1 id="a">A</h1><p id="a"></p>`)).some((p) => p.includes('"a"')));
});

test("contrast follows WCAG", () => {
  assert.equal(contrast("#000000", "#ffffff").toFixed(0), "21");
  const css = `[data-theme="light"] { --ink: #777777; --ground: #ffffff; }`;
  assert.ok(checkContrast(css).some((p) => p.includes("--ink on --ground")));
});

test("links inside the site lead to pages, and every page is linked", () => {
  const pages = {
    "/": `<a href="/a/">A</a><a href="https://example.org">out</a><a href="#top">top</a>`,
    "/a/": `<a href="/">home</a><a href="../missing/">gone</a>`,
    "/orphan/": "",
  };
  const problems = checkLinks(pages);
  assert.deepEqual(problems, ["/a/: link to ../missing/ leads to no page", "/orphan/: no other page links here"]);
});

test("links respect the base path", () => {
  const pages = { "/docs/": `<a href="/docs/a/">A</a><a href="/a/">wrong</a>`, "/docs/a/": "" };
  assert.deepEqual(checkLinks(pages, "/docs/"), ["/docs/: link to /a/ is outside the base path /docs/"]);
});
