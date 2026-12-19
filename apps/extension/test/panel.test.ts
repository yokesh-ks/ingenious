import "./english.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { openPanelFromToolbar, PANEL_BEHAVIOR } from "../src/lib/panel-behavior.js";
import { statusText } from "../src/lib/status.js";

test("the toolbar button is set to open the side panel", async () => {
  const asked: unknown[] = [];
  const opened = await openPanelFromToolbar({
    setPanelBehavior: async (behavior) => {
      asked.push(behavior);
    },
  });
  assert.equal(opened, true);
  assert.deepEqual(asked, [{ openPanelOnActionClick: true }]);
  assert.equal(PANEL_BEHAVIOR.openPanelOnActionClick, true);
});

test("a refused panel setting is reported, not thrown", async () => {
  const original = console.error;
  console.error = () => {};
  try {
    const opened = await openPanelFromToolbar({
      setPanelBehavior: async () => {
        throw new Error("no side panel");
      },
    });
    assert.equal(opened, false);
  } finally {
    console.error = original;
  }
});

test("an unpaired panel says how to pair", () => {
  const text = statusText({ kind: "unpaired" });
  assert.equal(text.title, "Not paired yet");
  assert.ok(text.detail.includes("Settings → Pairing"));
  const pairing = { host: "http://127.0.0.1:3000", deviceId: "d1", token: "t1", pairedAt: 0 };
  assert.ok(statusText({ kind: "paired", pairing, granted: [] }).detail.includes("turn on Chat"));
  assert.ok(!statusText({ kind: "paired", pairing, granted: ["chat"] }).detail.includes("Remote Control"));
  assert.equal(statusText({ kind: "revoked", host: pairing.host }).title, "Unpaired on the host");
});
