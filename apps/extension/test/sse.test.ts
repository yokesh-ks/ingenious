import { test } from "node:test";
import assert from "node:assert/strict";
import { SseParser } from "../src/lib/sse.js";

test("events split across pieces come out whole and in order", () => {
  const parser = new SseParser();
  assert.deepEqual(parser.push("id: 1\nevent: text_delta\nda"), []);
  assert.deepEqual(parser.push('ta: {"a":1}\n\nid: 2\ndata: x\r\n\r\n'), [
    { id: "1", event: "text_delta", data: '{"a":1}' },
    { id: "2", data: "x" },
  ]);
});

test("keep-alive comments and blocks with no data are dropped", () => {
  const parser = new SseParser();
  assert.deepEqual(parser.push(": keep-alive\n\nevent: x\n\n"), []);
});

test("several data lines join with newlines", () => {
  const parser = new SseParser();
  assert.deepEqual(parser.push("data: one\ndata: two\n\n"), [{ data: "one\ntwo" }]);
});
