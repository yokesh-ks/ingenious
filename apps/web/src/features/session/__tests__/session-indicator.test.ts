import { describe, expect, it } from "vitest";
import { hasPendingCard, sessionIndicatorState } from "../session-indicator";
import type { SessionItem, ToolItem } from "../session-reducer";

function tool(overrides: Partial<ToolItem> = {}): ToolItem {
  return {
    id: "m1",
    role: "tool",
    callId: "t1",
    name: "bash",
    args: {},
    status: "running",
    output: null,
    lines: [],
    hiddenLines: 0,
    exitCode: null,
    approval: null,
    meta: null,
    question: null,
    todos: null,
    ...overrides,
  };
}

describe("sessionIndicatorState", () => {
  it("shows nothing for an idle session", () => {
    expect(sessionIndicatorState({ running: false })).toBeNull();
    expect(sessionIndicatorState({ running: false, awaitingApproval: true })).toBeNull();
  });

  it("thinks while the agent works", () => {
    expect(sessionIndicatorState({ running: true })).toBe("thinking");
  });

  it("waits while a card needs the user", () => {
    expect(sessionIndicatorState({ running: true, awaitingApproval: true })).toBe("waiting");
  });

  it("is offline without a connection, whatever else holds", () => {
    expect(sessionIndicatorState({ running: true, connected: false })).toBe("offline");
    expect(sessionIndicatorState({ running: false, connected: false })).toBe("offline");
  });
});

describe("hasPendingCard", () => {
  const approval = { kind: "command", command: "ls", path: null, diff: null } as const;

  it("finds an approval or question that waits for an answer", () => {
    expect(hasPendingCard([tool({ approval: { ...approval, status: "pending" } })])).toBe(true);
    expect(
      hasPendingCard([tool({ question: { questions: [], answers: null, status: "pending" } })]),
    ).toBe(true);
  });

  it("ignores answered cards and other items", () => {
    const items: SessionItem[] = [
      tool({ approval: { ...approval, status: "approve" } }),
      tool({ question: { questions: [], answers: [], status: "answered" } }),
      tool(),
    ];
    expect(hasPendingCard(items)).toBe(false);
  });
});
