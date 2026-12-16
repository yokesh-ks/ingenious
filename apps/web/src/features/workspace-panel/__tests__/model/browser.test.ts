import { describe, expect, it } from "vitest";
import type { SessionEnvelope } from "@/api/types";
import { browserActivity, isBrowserTool } from "../../model/browser";

const call = (seq: number, name: string): SessionEnvelope => ({
  seq,
  ts: 0,
  type: "tool_call",
  session_id: "s1",
  call_id: `c${seq}`,
  name,
  args: {},
  turn: 1,
  step: 1,
});

const result = (seq: number, callSeq: number): SessionEnvelope => ({
  seq,
  ts: 0,
  type: "tool_result",
  session_id: "s1",
  call_id: `c${callSeq}`,
  output: "",
  is_error: false,
  exit_code: null,
  meta: null,
  started_at: 0,
  ended_at: 0,
});

describe("browserActivity", () => {
  it("is using the browser while a browser tool call runs", () => {
    expect(browserActivity([]).using).toBe(false);
    expect(browserActivity([call(1, "bash")]).using).toBe(false);
    expect(browserActivity([call(1, "browser_open")]).using).toBe(true);
    expect(browserActivity([call(1, "browser_open"), result(2, 1)]).using).toBe(false);
  });

  it("knows the browser tools by name", () => {
    expect(isBrowserTool("browser_click")).toBe(true);
    expect(isBrowserTool("web_fetch")).toBe(false);
  });
});
