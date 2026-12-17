import "./english.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { CAPTURE_KEY, type Image } from "../src/lib/capture.js";
import { CaptureState, type CaptureView } from "../src/lib/capture-state.js";
import type { Pairing } from "../src/lib/pairing.js";
import { fakeFetch, fakeStorage, type Answer, type Sent } from "./fake.js";

const pairing: Pairing = { host: "http://127.0.0.1:3000", deviceId: "d1", token: "t1", pairedAt: 1 };
const capture = { kind: "selection", title: "Docs", url: "https://example.com", text: "words", at: 5 };

function setup(answer: (sent: Sent) => Answer = () => ({ status: 200, body: { artifact_url: "/a/x1" } }), chatOk = true) {
  const storage = fakeStorage();
  const host = fakeFetch(answer);
  const chat: { text: string; images: Image[] }[] = [];
  const views: CaptureView[] = [];
  const state = new CaptureState(
    {
      storage,
      fetch: host.fetch,
      sendToChat: async (text, images) => {
        chat.push({ text, images });
        return chatOk;
      },
    },
    (view) => views.push(view),
  );
  return { state, storage, host, chat, views };
}

test("a capture left by the menu shows in the panel", async () => {
  const { state, storage } = setup();
  storage.items[CAPTURE_KEY] = capture;
  await state.load();
  assert.equal(state.view.capture?.text, "words");
  state.show({ error: "Nothing was selected." });
  assert.equal(state.view.capture, undefined);
  assert.equal(state.view.error, "Nothing was selected.");
  state.show(undefined);
  assert.equal(state.view.error, undefined);
});

test("sending to the chat posts it as a message and clears it", async () => {
  const { state, storage, chat, host } = setup();
  storage.items[CAPTURE_KEY] = capture;
  await state.load();
  assert.equal(await state.send("chat", pairing), true);
  assert.equal(chat.length, 1);
  assert.match(chat[0]!.text, /^From Docs:/);
  assert.equal(host.sent.length, 0);
  assert.equal(CAPTURE_KEY in storage.items, false);
  assert.equal(state.view.capture, undefined);
});

test("a chat that refuses the message keeps the capture", async () => {
  const { state, storage } = setup(undefined, false);
  storage.items[CAPTURE_KEY] = capture;
  await state.load();
  assert.equal(await state.send("chat", pairing), false);
  assert.ok(state.view.capture);
  assert.ok(CAPTURE_KEY in storage.items);
});

test("saving as an artifact or to the inbox says where it went", async () => {
  for (const target of ["artifact", "inbox"] as const) {
    const { state, storage, host } = setup();
    storage.items[CAPTURE_KEY] = capture;
    await state.load();
    assert.equal(await state.send(target, pairing), true);
    assert.equal((host.sent[0]!.body as { target: string }).target, target);
    assert.deepEqual(state.view.saved, { url: "http://127.0.0.1:3000/a/x1", inbox: target === "inbox" });
    assert.equal(CAPTURE_KEY in storage.items, false);
  }
});

test("a save the host refuses keeps the capture and says why", async () => {
  const { state, storage } = setup(() => ({ status: 400, body: { error: "this capture has no text" } }));
  storage.items[CAPTURE_KEY] = capture;
  await state.load();
  assert.equal(await state.send("artifact", pairing), false);
  assert.equal(state.view.error, "Ingenious couldn't save the capture: this capture has no text");
  assert.ok(state.view.capture);
});

test("nothing is sent before the browser is paired", async () => {
  const { state, storage, chat, host } = setup();
  storage.items[CAPTURE_KEY] = capture;
  await state.load();
  assert.equal(await state.send("artifact", undefined), false);
  assert.equal(chat.length + host.sent.length, 0);
});

test("discarding clears the capture", async () => {
  const { state, storage } = setup();
  storage.items[CAPTURE_KEY] = capture;
  await state.load();
  await state.discard();
  assert.equal(CAPTURE_KEY in storage.items, false);
  assert.equal(state.view.capture, undefined);
});
