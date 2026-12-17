import "./english.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { MENUS, asMessage, imageFromDataUrl, kindOfMenu, save, take, type CaptureDeps } from "../src/lib/capture.js";
import type { Pairing } from "../src/lib/pairing.js";
import { fakeFetch } from "./fake.js";

const pairing: Pairing = { host: "http://127.0.0.1:3000", deviceId: "d1", token: "t1", pairedAt: 1 };
const page = { title: "Docs", url: "https://example.com/docs" };

function deps(read?: { title: string; url: string; text: string }, shot?: string): CaptureDeps & { calls: string[] } {
  const calls: string[] = [];
  return {
    calls,
    readPage: async () => {
      calls.push("readPage");
      return read;
    },
    screenshot: async () => {
      calls.push("screenshot");
      return shot;
    },
  };
}

test("each menu item names the capture it takes", () => {
  assert.deepEqual(
    MENUS.map((m) => [m.id, kindOfMenu(m.id)]),
    [
      ["capture-selection", "selection"],
      ["capture-page", "page"],
      ["capture-screenshot", "screenshot"],
    ],
  );
  assert.equal(kindOfMenu("other"), undefined);
  assert.deepEqual(MENUS.find((m) => m.kind === "selection")!.contexts, ["selection"]);
});

test("a selection is taken from the click, without reading the page", async () => {
  const d = deps();
  assert.deepEqual(await take("selection", page, " picked words ", d), { kind: "selection", ...page, text: "picked words" });
  assert.deepEqual(d.calls, []);
  assert.deepEqual(await take("selection", page, "  ", d), { error: "Nothing was selected." });
});

test("a page capture reads the page and notes its address", async () => {
  const d = deps({ title: "Docs page", url: "https://example.com/docs#a", text: "Body\n\n\n\ntext" });
  assert.deepEqual(await take("page", page, undefined, d), {
    kind: "page",
    title: "Docs page",
    url: "https://example.com/docs#a",
    text: "Body\n\ntext",
  });
  assert.deepEqual(await take("page", page, undefined, deps(undefined)), { error: "Ingenious couldn't read this page." });
});

test("a screenshot capture keeps the image and the page's address", async () => {
  const d = deps(undefined, "data:image/jpeg;base64,/9j/4AAQ");
  assert.deepEqual(await take("screenshot", page, undefined, d), {
    kind: "screenshot",
    ...page,
    image: { name: "screenshot.jpg", media_type: "image/jpeg", data: "/9j/4AAQ" },
  });
  assert.deepEqual(await take("screenshot", page, undefined, deps(undefined, "nope")), {
    error: "Ingenious couldn't take a screenshot of this page.",
  });
  assert.equal(imageFromDataUrl("data:image/svg+xml;base64,PHN2Zz4="), undefined);
});

test("a capture sent to the chat says what it is and where it came from", () => {
  assert.deepEqual(asMessage({ kind: "selection", ...page, text: "one\ntwo" }), {
    text: "From Docs:\n\n> one\n> two\n\nSource: https://example.com/docs",
    images: [],
  });
  assert.equal(
    asMessage({ kind: "page", ...page, text: "Body" }).text,
    "Here's the page Docs.\nSource: https://example.com/docs\n\nBody",
  );
  const image = { name: "screenshot.png", media_type: "image/png", data: "iVBO" };
  assert.deepEqual(asMessage({ kind: "screenshot", ...page, image }), {
    text: "Here's a screenshot of Docs.\nSource: https://example.com/docs",
    images: [image],
  });
});

test("saving posts the capture and its target with the device token", async () => {
  const host = fakeFetch(() => ({ status: 200, body: { artifact_url: "/a/x1", artifact_id: "x1", session_id: "s1" } }));
  const result = await save(host.fetch, pairing, { kind: "selection", ...page, text: "words" }, "inbox");
  assert.deepEqual(result, { ok: true, saved: { artifactUrl: "http://127.0.0.1:3000/a/x1", inbox: true } });
  assert.equal(host.sent[0]!.url, "http://127.0.0.1:3000/api/captures");
  assert.equal(host.sent[0]!.headers.authorization, "Bearer t1");
  assert.deepEqual(host.sent[0]!.body, { kind: "selection", ...page, text: "words", target: "inbox" });
});

test("saving says why the host refused", async () => {
  const refused = fakeFetch(() => ({ status: 401 }));
  const r1 = await save(refused.fetch, pairing, { kind: "page", ...page, text: "x" }, "artifact");
  assert.equal(r1.ok, false);
  assert.match(r1.ok ? "" : r1.error, /Turn on Chat/);
  const broken = fakeFetch(() => ({ status: 409, body: { error: "no model provider is configured" } }));
  const r2 = await save(broken.fetch, pairing, { kind: "page", ...page, text: "x" }, "artifact");
  assert.deepEqual(r2, { ok: false, error: "Ingenious couldn't save the capture: no model provider is configured" });
  const down = fakeFetch(() => "down");
  const r3 = await save(down.fetch, pairing, { kind: "page", ...page, text: "x" }, "artifact");
  assert.deepEqual(r3, { ok: false, error: "Can't reach Ingenious at http://127.0.0.1:3000." });
});
