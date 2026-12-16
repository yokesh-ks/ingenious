import { describe, expect, it } from "vitest";
import type { SessionEnvelope } from "@/api/types";
import {
  browserActivity,
  framePoint,
  isBrowserTool,
  keyText,
  modifierBits,
} from "../../model/browser";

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

const control = (seq: number, taken: boolean): SessionEnvelope =>
  taken
    ? { seq, ts: 0, type: "browser_control_taken", session_id: "s1" }
    : { seq, ts: 0, type: "browser_control_returned", session_id: "s1" };

describe("taking control", () => {
  it("follows whether the user holds the browser", () => {
    expect(browserActivity([control(1, true)]).controlled).toBe(true);
    expect(browserActivity([control(1, true), control(2, false)]).controlled).toBe(false);
  });

  it("maps a pointer on the drawn frame to the frame's own pixels", () => {
    const rect = { left: 10, top: 20, width: 640, height: 360 };
    const size = { width: 1280, height: 720 };
    expect(framePoint(330, 200, rect, size)).toEqual({ x: 640, y: 360 });
    expect(framePoint(10, 20, rect, size)).toEqual({ x: 0, y: 0 });
    // Outside the frame stays on its edge.
    expect(framePoint(5000, -5, rect, size)).toEqual({ x: 1280, y: 0 });
  });

  it("counts modifiers and the text a key types", () => {
    expect(modifierBits({ altKey: true, ctrlKey: false, metaKey: false, shiftKey: true })).toBe(9);
    expect(keyText("a")).toBe("a");
    expect(keyText("Enter")).toBe("\r");
    expect(keyText("ArrowLeft")).toBeUndefined();
  });
});
