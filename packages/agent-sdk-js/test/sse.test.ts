import assert from "node:assert/strict";
import { test } from "node:test";

import { SseParser } from "../src/index.js";

test("events split across chunks and line endings come out whole", () => {
  const text = 'id: 1\r\nevent: text_delta\r\ndata: {"a":\r\ndata: 1}\r\n\r\n: keep-alive\n\nid: 2\rdata: b\r\r\n';
  for (const size of [1, 2, 3, 7, text.length]) {
    const parser = new SseParser();
    const frames = [];
    for (let i = 0; i < text.length; i += size) frames.push(...parser.feed(text.slice(i, i + size)));
    assert.deepEqual(frames, [
      { id: "1", event: "text_delta", data: '{"a":\n1}' },
      { id: "2", event: "message", data: "b" },
    ]);
  }
});
