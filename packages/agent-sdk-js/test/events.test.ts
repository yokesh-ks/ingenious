// Every event type in the JSON Schema parses, and nothing else does.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { EVENT_TYPES, isKnown, parseEvent, ProtocolError } from "../src/index.js";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "../..");
const schema = JSON.parse(
  readFileSync(join(root, "../../docs/protocol/agent-events.schema.json"), "utf8"),
);

type Node = Record<string, any>;

/** Every value `node` allows, one of each kind, read off the schema. */
function samples(node: Node): unknown[] {
  if (node.$ref) return samples(schema.$defs[node.$ref.replace("#/$defs/", "")]);
  if ("const" in node) return [node.const];
  if (node.enum) return node.enum;
  if (node.oneOf) return node.oneOf.flatMap(samples);
  if (node.properties) {
    const base: Node = {};
    for (const [name, sub] of Object.entries<Node>(node.properties)) {
      if ((node.required ?? []).includes(name)) base[name] = samples(sub)[0];
    }
    const out: unknown[] = [base];
    for (const [name, sub] of Object.entries<Node>(node.properties)) {
      for (const value of samples(sub)) out.push({ ...base, [name]: value });
    }
    return out;
  }
  const types: string[] = [].concat(node.type ?? []);
  if (types.length === 0) return [{ any: ["thing"] }, "text", 7];
  return types.map(
    (t) =>
      ({ string: "text", integer: node.minimum ?? 3, number: 1.5, boolean: true, null: null })[t],
  );
}

const envelope = (seq: number) => ({ v: "1.0", session_id: "s1", seq, ts: 1_765_990_000_000 });

test("every event type in the schema parses", () => {
  const titles = schema.oneOf.map((event: Node) => event.title);
  assert.deepEqual([...EVENT_TYPES], titles);
  let seq = 1;
  for (const event of schema.oneOf as Node[]) {
    const shape = { ...event, required: ["type", ...event.required] };
    for (const sample of samples(shape)) {
      const data = JSON.stringify({ ...envelope(seq++), ...(sample as Node) });
      const parsed = parseEvent(data);
      assert.ok(isKnown(parsed), data);
      assert.equal(parsed.type, event.title);
    }
  }
});

test("a known event that breaks its shape is refused", () => {
  const bad = [
    { type: "text_delta" },
    { type: "tool_result", call_id: "c1", output: "x", is_error: "no" },
    { type: "approval_requested", call_id: "c1", kind: "teleport" },
    { type: "run_finished", turn: 1, reason: { kind: "error", code: "x" } },
    { type: "run_started", turn: -1 },
  ];
  for (const event of bad) {
    assert.throws(() => parseEvent(JSON.stringify({ ...envelope(1), ...event })), ProtocolError);
  }
  assert.throws(() => parseEvent("not json"), ProtocolError);
  assert.throws(() => parseEvent(JSON.stringify({ type: "text_delta", text: "x" })), ProtocolError);
});

test("a later minor version's new types and fields are ignored", () => {
  const later = { ...envelope(9), v: "1.4" };
  const unknown = parseEvent(JSON.stringify({ ...later, type: "plan_updated", steps: [] }));
  assert.equal(isKnown(unknown), false);
  assert.equal(unknown.seq, 9);
  const known = parseEvent(JSON.stringify({ ...later, type: "text_delta", text: "hi", tone: "warm" }));
  assert.ok(isKnown(known) && known.type === "text_delta" && known.text === "hi");
});

test("another major version stops the reader", () => {
  const error = (() => {
    try {
      parseEvent(JSON.stringify({ ...envelope(1), v: "2.0", type: "text_delta", text: "x" }));
    } catch (e) {
      return e;
    }
  })();
  assert.ok(error instanceof ProtocolError && error.version);
});

test("the generated types match the schema", () => {
  const run = spawnSync(process.execPath, [join(root, "scripts/generate.mjs"), "--check"], {
    encoding: "utf8",
  });
  assert.equal(run.status, 0, run.stderr);
});
