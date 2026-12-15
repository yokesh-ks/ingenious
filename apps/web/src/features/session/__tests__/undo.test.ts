import { describe, expect, it } from "vitest";
import type { SessionItem, ToolItem } from "../session-reducer";
import { undoTarget } from "../undo";

function tool(id: string, name: string): ToolItem {
  return {
    id,
    role: "tool",
    callId: id,
    name,
    args: {},
    status: "done",
    output: "",
    lines: [],
    hiddenLines: 0,
    exitCode: null,
    approval: null,
    meta: null,
    question: null,
    todos: null,
  };
}

const exchange: SessionItem[] = [
  { id: "m0", role: "user", text: "hi" },
  { id: "m1", role: "assistant", text: "Hello" },
  { id: "m2", role: "user", text: "read it" },
  tool("m3", "read"),
  { id: "m4", role: "user", text: "and this", steering: true },
  { id: "m5", role: "assistant", text: "Done" },
];

describe("undoTarget", () => {
  it("targets the last typed message, not a steering one", () => {
    expect(undoTarget({ messages: exchange, running: false })).toEqual({
      messageId: "m2",
      reason: null,
    });
  });

  it("has nothing to undo in an empty session", () => {
    expect(undoTarget({ messages: [], running: false })).toEqual({
      messageId: null,
      reason: "There is no message to undo",
    });
  });

  it("holds back while a turn runs", () => {
    expect(undoTarget({ messages: exchange, running: true }).reason).toMatch(/turn is running/i);
  });

  it("says so when the agent acted on the message", () => {
    for (const name of ["write", "edit", "bash", "subagent", "browser_open"]) {
      const messages = [...exchange, tool("m6", name)];
      expect(undoTarget({ messages, running: false }).reason).toMatch(/already acted/i);
    }
  });

  it("says so when a compaction summarised the message", () => {
    const messages: SessionItem[] = [
      ...exchange,
      { id: "m6", role: "context", kind: "compaction", summary: "", text: "notes" },
    ];
    expect(undoTarget({ messages, running: false }).reason).toMatch(/compacted/i);
  });
});
