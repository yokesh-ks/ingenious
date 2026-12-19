import "./english.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { EMPTY, apply, sent, unsent } from "../src/lib/transcript.js";
import type { AgentEvent } from "../src/lib/chat.js";

const ev = (seq: number, type: string, more: Record<string, unknown> = {}): AgentEvent => ({ seq, type, ...more });

test("a sent message waits until its run starts, then the reply streams in", () => {
  let t = sent(EMPTY, "hi");
  assert.deepEqual(t.bubbles, [{ role: "user", text: "hi", pending: true }]);
  t = apply(t, ev(1, "run_started", { message: "hi" }));
  assert.deepEqual(t.bubbles, [{ role: "user", text: "hi" }]);
  assert.equal(t.running, true);
  t = apply(t, ev(2, "text_delta", { text: "Hel" }));
  t = apply(t, ev(3, "text_delta", { text: "lo" }));
  t = apply(t, ev(4, "message_completed", { text: "Hello" }));
  t = apply(t, ev(5, "run_finished", { reason: { kind: "completed" } }));
  assert.deepEqual(t.bubbles, [
    { role: "user", text: "hi" },
    { role: "assistant", text: "Hello" },
  ]);
  assert.equal(t.running, false);
  assert.equal(t.last, 5);
});

test("replayed history builds the chat from whole steps", () => {
  let t = EMPTY;
  for (const e of [
    ev(1, "run_started", { message: "earlier" }),
    ev(2, "message_completed", { text: "First step." }),
    ev(3, "message_completed", { text: "Second step." }),
    ev(4, "run_finished", { reason: { kind: "completed" } }),
  ]) {
    t = apply(t, e);
  }
  assert.deepEqual(t.bubbles, [
    { role: "user", text: "earlier" },
    { role: "assistant", text: "First step.\n\nSecond step." },
  ]);
});

test("an event already seen is ignored", () => {
  let t = apply(EMPTY, ev(3, "text_delta", { text: "a" }));
  t = apply(t, ev(3, "text_delta", { text: "a" }));
  t = apply(t, ev(2, "text_delta", { text: "b" }));
  assert.deepEqual(t.bubbles, [{ role: "assistant", text: "a" }]);
});

test("a failed or stopped run and a waiting approval leave a note", () => {
  let t = apply(EMPTY, ev(1, "run_started", { message: null }));
  t = apply(t, ev(2, "approval_requested"));
  t = apply(t, ev(3, "run_finished", { reason: { kind: "error", message: "no provider" } }));
  t = apply(t, ev(4, "run_finished", { reason: { kind: "interrupted" } }));
  assert.deepEqual(
    t.bubbles.map((b) => b.text),
    ["Ingenious is waiting for your approval.", "The run failed: no provider", "Stopped."],
  );
});

test("a refused message is taken back", () => {
  const t = sent(sent(EMPTY, "a"), "b");
  assert.deepEqual(unsent(t, "b").bubbles, [{ role: "user", text: "a", pending: true }]);
  assert.equal(unsent(t, "zzz"), t);
});

test("an approval the run waits on can be answered until it's resolved (#583)", () => {
  let t = apply(EMPTY, ev(1, "run_started", { message: "go" }));
  t = apply(t, ev(2, "approval_requested", { call_id: "c1", kind: "command", command: "rpc__browser__click {}" }));
  assert.deepEqual(t.asking, { callId: "c1", command: "rpc__browser__click {}" });
  t = apply(t, ev(3, "approval_resolved", { call_id: "other", decision: "approve" }));
  assert.equal(t.asking?.callId, "c1", "another call's answer leaves it");
  t = apply(t, ev(4, "approval_resolved", { call_id: "c1", decision: "deny" }));
  assert.equal(t.asking, undefined);
  t = apply(t, ev(5, "approval_requested", { call_id: "c2", command: "x" }));
  t = apply(t, ev(6, "run_finished", { reason: { kind: "interrupted" } }));
  assert.equal(t.asking, undefined, "a finished run waits on nothing");
});
