// Tests the built-in slide-deck skill's script (PRD §6.1 Skills): it writes
// a .pptx, a ZIP of Office Open XML parts, from an outline.
// Run: node --test packages/launcher/test/slide-deck.test.mjs

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { inflateRawSync } from "node:zlib";
import {
  buildDeck,
  crc32,
  escapeXml,
  OutlineError,
  readOutline,
} from "../skills/builtin/slide-deck/scripts/build-deck.mjs";

const SCRIPTS = fileURLToPath(new URL("../skills/builtin/slide-deck/scripts/", import.meta.url));

const OUTLINE = {
  title: "Q3 plan & priorities",
  subtitle: "Team <offsite>",
  notes: "Welcome everyone.\nThank the hosts.",
  slides: [
    {
      title: "Goals",
      bullets: ["Ship v1", { text: "Grow", sub: ["EU", "US"] }],
      notes: "Keep it short.",
    },
    { title: "Risks", bullets: ["Hiring", 'Budget "tight"'] },
  ],
};

/** The files in a ZIP archive, by name, read through its central directory. */
function unzip(bytes) {
  const end = bytes.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  assert.ok(end >= 0, "the archive has an end record");
  const count = bytes.readUInt16LE(end + 10);
  let at = bytes.readUInt32LE(end + 16);
  const files = new Map();
  for (let i = 0; i < count; i++) {
    assert.equal(bytes.readUInt32LE(at), 0x02014b50);
    const method = bytes.readUInt16LE(at + 10);
    const crc = bytes.readUInt32LE(at + 16);
    const packed = bytes.readUInt32LE(at + 20);
    const size = bytes.readUInt32LE(at + 24);
    const nameLength = bytes.readUInt16LE(at + 28);
    const extra = bytes.readUInt16LE(at + 30);
    const comment = bytes.readUInt16LE(at + 32);
    const local = bytes.readUInt32LE(at + 42);
    const name = bytes.toString("utf8", at + 46, at + 46 + nameLength);
    assert.equal(bytes.readUInt32LE(local), 0x04034b50, `${name} has a local header`);
    const start = local + 30 + bytes.readUInt16LE(local + 26) + bytes.readUInt16LE(local + 28);
    const raw = bytes.subarray(start, start + packed);
    const data = method === 8 ? inflateRawSync(raw) : raw;
    assert.equal(data.length, size, `${name} has its size`);
    assert.equal(crc32(data), crc, `${name} has its checksum`);
    files.set(name, data.toString("utf8"));
    at += 46 + nameLength + extra + comment;
  }
  return files;
}

const count = (text, pattern) => (text.match(pattern) ?? []).length;

test("builds a three-slide deck with speaker notes", () => {
  const files = unzip(buildDeck(OUTLINE, new Date("2026-12-15T10:00:00Z")));
  assert.equal([...files.keys()][0], "[Content_Types].xml");

  const presentation = files.get("ppt/presentation.xml");
  assert.equal(count(presentation, /<p:sldId /g), 3);
  const types = files.get("[Content_Types].xml");
  for (let i = 1; i <= 3; i++) {
    assert.ok(files.has(`ppt/slides/slide${i}.xml`));
    assert.ok(files.has(`ppt/notesSlides/notesSlide${i}.xml`));
    assert.ok(types.includes(`PartName="/ppt/slides/slide${i}.xml"`));
  }
  // Every relationship points at a part in the package.
  for (const [name, xml] of files) {
    if (!name.endsWith(".rels")) continue;
    const folder = name.replace(/_rels\/[^/]*\.rels$/, "");
    for (const [, target] of xml.matchAll(/Target="([^"]+)"/g)) {
      const parts = `${folder}${target}`.split("/");
      const resolved = [];
      for (const part of parts) {
        if (part === "..") resolved.pop();
        else if (part) resolved.push(part);
      }
      assert.ok(files.has(resolved.join("/")), `${name} points at ${target}`);
    }
  }

  const title = files.get("ppt/slides/slide1.xml");
  assert.ok(title.includes('<p:ph type="ctrTitle"/>'));
  assert.ok(title.includes("<a:t>Q3 plan &amp; priorities</a:t>"));
  assert.ok(title.includes("<a:t>Team &lt;offsite&gt;</a:t>"));
  const goals = files.get("ppt/slides/slide2.xml");
  assert.ok(goals.includes("<a:t>Goals</a:t>"));
  assert.equal(count(goals, /<a:pPr lvl="1"\/>/g), 2, "two sub-bullets");
  assert.ok(files.get("ppt/slides/slide3.xml").includes("<a:t>Budget &quot;tight&quot;</a:t>"));
  assert.ok(files.get("ppt/notesSlides/notesSlide1.xml").includes("<a:t>Thank the hosts.</a:t>"));
  assert.ok(files.get("ppt/notesSlides/notesSlide2.xml").includes("<a:t>Keep it short.</a:t>"));
  assert.ok(files.get("docProps/core.xml").includes("2026-12-15T10:00:00Z"));
});

test("refuses an outline it cannot make a deck of", () => {
  for (const outline of [
    null,
    { title: "x" },
    { title: "x", slides: [] },
    { title: "", slides: [{ title: "a" }] },
    { title: "x", slides: [{ title: "a", bullets: "one" }] },
    { title: "x", slides: [{ title: "a", bullets: [{ text: "b", sub: "c" }] }] },
  ]) {
    assert.throws(() => readOutline(outline), OutlineError, JSON.stringify(outline));
  }
  assert.equal(escapeXml("a\u0001<b>"), "a&lt;b&gt;");
});

test("writes the deck from the command line", () => {
  const dir = mkdtempSync(join(tmpdir(), "ig-deck-"));
  try {
    writeFileSync(join(dir, "outline.json"), JSON.stringify(OUTLINE));
    const run = spawnSync(
      "sh",
      [join(SCRIPTS, "build-deck.sh"), join(dir, "outline.json"), join(dir, "out", "deck.pptx")],
      { encoding: "utf8", env: { ...process.env, INGENIOUS_NODE: process.execPath } },
    );
    assert.equal(run.status, 0, run.stderr);
    assert.match(run.stdout, /3 slides/);
    const files = unzip(readFileSync(join(dir, "out", "deck.pptx")));
    assert.ok(files.has("ppt/slides/slide3.xml"));

    const wrong = spawnSync(process.execPath, [join(SCRIPTS, "build-deck.mjs"), "x.json", "x.txt"], {
      encoding: "utf8",
    });
    assert.equal(wrong.status, 2);
    assert.match(wrong.stderr, /must end in \.pptx/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("says how to install Node.js when it is missing", () => {
  const run = spawnSync("/bin/sh", [join(SCRIPTS, "build-deck.sh"), "a.json", "b.pptx"], {
    encoding: "utf8",
    env: { PATH: join(tmpdir(), "ig-no-node-here") },
  });
  assert.equal(run.status, 127);
  assert.match(run.stderr, /Node\.js was not found/);
  assert.match(run.stderr, /https:\/\/nodejs\.org/);
});
