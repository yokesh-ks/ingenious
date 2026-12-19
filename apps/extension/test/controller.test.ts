import "./english.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { PanelState, type Deps, type View } from "../src/lib/controller.js";
import { fakeFetch, fakeStorage, type Answer, type Sent } from "./fake.js";

function setup(answer: (sent: Sent) => Answer, allowOrigin = true) {
  const storage = fakeStorage();
  const host = fakeFetch(answer);
  const asked: string[] = [];
  const deps: Deps = {
    storage,
    fetch: host.fetch,
    requestOrigin: async (pattern) => {
      asked.push(pattern);
      return allowOrigin;
    },
    now: () => 42,
    platform: "Linux",
  };
  const views: View[] = [];
  const state = new PanelState(deps, (view) => views.push(view));
  return { state, storage, host, asked, views };
}

// A host on this computer that knows one device until it is revoked.
function liveHost() {
  let revoked = false;
  return (sent: Sent): Answer => {
    if (sent.url.endsWith("/api/pairing/claim")) return { status: 200, body: { device_id: "d1", token: "t1" } };
    if (sent.url.endsWith("/revoke")) {
      revoked = true;
      return { status: 200 };
    }
    return { status: 200, body: { device_id: revoked ? null : "d1", granted: ["chat"] } };
  };
}

test("pairing stores the device token and shows the panel as paired", async () => {
  const { state, storage, asked } = setup(liveHost());
  await state.pair("http://127.0.0.1:3000/pair?code=AB12");
  assert.deepEqual(storage.items.pairing, { host: "http://127.0.0.1:3000", deviceId: "d1", token: "t1", pairedAt: 42 });
  assert.equal(state.view.link.kind, "paired");
  assert.deepEqual(asked, [], "this computer needs no extra permission");
});

test("a host on another computer asks Chrome first, and stops if refused", async () => {
  const { state, storage, asked, host } = setup(liveHost(), false);
  await state.pair("http://192.168.1.20:3000/pair?code=AB12");
  assert.deepEqual(asked, ["http://192.168.1.20/*"]);
  assert.equal(host.sent.length, 0);
  assert.equal(storage.items.pairing, undefined);
  assert.equal(state.view.error, "Chrome needs your permission to reach http://192.168.1.20:3000.");
});

test("a device revoked on the host disconnects the extension", async () => {
  const answer = liveHost();
  const { state, storage } = setup(answer);
  await state.pair("AB12");
  answer({ url: "http://127.0.0.1:3000/api/devices/d1/revoke", method: "POST", headers: {}, body: undefined });
  await state.refresh();
  assert.deepEqual(state.view.link, { kind: "revoked", host: "http://127.0.0.1:3000" });
  assert.equal(storage.items.pairing, undefined, "the token is forgotten");
  await state.refresh();
  assert.equal(state.view.link.kind, "revoked", "the panel keeps saying why");
});

test("unpairing revokes on the host and forgets it", async () => {
  const { state, storage, host } = setup(liveHost());
  await state.pair("AB12");
  await state.unpair();
  assert.ok(host.sent.some((s) => s.url.endsWith("/api/devices/d1/revoke")));
  assert.equal(storage.items.pairing, undefined);
  assert.equal(state.view.link.kind, "unpaired");
});

test("a host that's down keeps the pairing and offers to try again", async () => {
  let down = false;
  const live = liveHost();
  const { state, storage } = setup((sent) => (down ? "down" : live(sent)));
  await state.pair("AB12");
  down = true;
  await state.refresh();
  assert.equal(state.view.link.kind, "unreachable");
  assert.ok(storage.items.pairing);
  down = false;
  await state.refresh();
  assert.equal(state.view.link.kind, "paired");
});

test("a bad paste is explained without calling the host", async () => {
  const { state, host, views } = setup(liveHost());
  await state.pair("");
  assert.equal(host.sent.length, 0);
  assert.equal(views.at(-1)?.error, "Paste the pairing link or code from Settings → Pairing.");
});
