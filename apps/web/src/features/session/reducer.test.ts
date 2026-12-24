import {
  emptySession,
  lastPrompt,
  MAX_SHELL_LINES,
  type SessionState,
  sessionReducer,
} from "./reducer";
import { EventStore, startAtTurn } from "./store";
import { ev } from "./test-events";

const apply = (events: ReturnType<typeof ev>[], from: SessionState = emptySession) =>
  sessionReducer(from, { kind: "events", events });

const turn = (seq: number) => ev(seq, { type: "turn_started", turn: 1 });
const user = (seq: number, text: string, source = "human") =>
  ev(seq, { type: "user_message", text, source });

describe("session timeline", () => {
  it("streams text chunks into one message, and starts a new one after a tool call", () => {
    const state = apply([
      user(1, "hi"),
      turn(2),
      ev(3, { type: "output", chunk: "Hel" }),
      ev(4, { type: "output", chunk: "lo" }),
      ev(5, { type: "tool_call", call_id: "c1", name: "read", args: { path: "src/a.ts" } }),
      ev(6, { type: "output", chunk: "Done" }),
    ]);
    expect(state.items.map((i) => (i.kind === "message" ? i.text : i.kind))).toEqual([
      "hi",
      "Hello",
      "tool",
      "Done",
    ]);
    expect(state.running).toBe(true);
    expect(state.lastSeq).toBe(6);
  });

  it("keeps reasoning apart from the answer", () => {
    const state = apply([
      turn(1),
      ev(2, { type: "reasoning_delta", chunk: "think" }),
      ev(3, { type: "reasoning_delta", chunk: "ing" }),
      ev(4, { type: "output", chunk: "answer" }),
    ]);
    expect(state.items.map((i) => i.kind)).toEqual(["reasoning", "message"]);
    expect(state.items[0]).toMatchObject({ text: "thinking" });
  });

  it("records an approval and its answer on the tool call", () => {
    let state = apply([
      turn(1),
      ev(2, { type: "tool_call", call_id: "c1", name: "bash", args: { command: "ls" } }),
      ev(3, {
        type: "approval_requested",
        call_id: "c1",
        kind: "command",
        command: "ls",
        path: null,
        diff: null,
      }),
    ]);
    expect(state.items[0]).toMatchObject({
      approval: { kind: "command", command: "ls", decision: null },
    });
    state = apply(
      [ev(4, { type: "approval_resolved", call_id: "c1", decision: "approve" })],
      state,
    );
    expect(state.items[0]).toMatchObject({ approval: { decision: "approve" } });
  });

  it("keeps only the newest shell lines and counts the rest", () => {
    const lines = Array.from({ length: MAX_SHELL_LINES + 5 }, (_, i) =>
      ev(i + 3, { type: "tool_output", call_id: "c1", stream: "stdout", text: `l${i}` }),
    );
    const state = apply([
      turn(1),
      ev(2, { type: "tool_call", call_id: "c1", name: "bash", args: {} }),
      ...lines,
    ]);
    const tool = state.items[0];
    expect(tool?.kind === "tool" && tool.lines.length).toBe(MAX_SHELL_LINES);
    expect(tool?.kind === "tool" && tool.hiddenLines).toBe(5);
  });

  it("stops running calls and adds a notice when the turn is interrupted", () => {
    const state = apply([
      turn(1),
      ev(2, { type: "tool_call", call_id: "c1", name: "bash", args: {} }),
      ev(3, { type: "turn_ended", turn: 1, reason: { kind: "interrupted" } }),
    ]);
    expect(state.items[0]).toMatchObject({ status: "stopped" });
    expect(state.items[1]).toMatchObject({ kind: "notice", notice: { type: "interrupted" } });
    expect(state.turns[0]?.status).toBe("stopped");
    expect(state.running).toBe(false);
  });

  it("cancels a question still waiting when the turn ends", () => {
    const state = apply([
      user(1, "go"),
      turn(2),
      ev(3, { type: "tool_call", call_id: "q", name: "ask_user_question", args: {} }),
      ev(4, { type: "question_asked", call_id: "q", questions: [] }),
      ev(5, { type: "turn_ended", turn: 1, reason: { kind: "completed" } }),
    ]);
    expect(state.items[1]).toMatchObject({ question: { status: "cancelled" } });
  });

  it("records a failed turn's reason", () => {
    const state = apply([
      turn(1),
      ev(2, { type: "turn_ended", turn: 1, reason: { kind: "error", code: "x", message: "boom" } }),
    ]);
    expect(state.error).toBe("boom");
    expect(state.turns[0]?.failure).toEqual({ code: "x", message: "boom" });
  });

  it("removes the last typed message and what followed when it is undone", () => {
    const state = apply([
      user(1, "first"),
      turn(2),
      ev(3, { type: "output", chunk: "a" }),
      ev(4, { type: "turn_ended", turn: 1, reason: { kind: "completed" } }),
      user(5, "second"),
      ev(6, { type: "message_undone" }),
    ]);
    expect(state.items.map((i) => (i.kind === "message" ? i.text : i.kind))).toEqual([
      "first",
      "a",
    ]);
    expect(lastPrompt(state)).toBe("first");
  });

  it("shows follow-up questions for the current turn only", () => {
    const state = apply([turn(1), ev(2, { type: "follow_ups", turn: 1, questions: ["Why?"] })]);
    expect(state.followUps).toEqual(["Why?"]);
    expect(
      apply([ev(3, { type: "follow_ups", turn: 9, questions: ["No"] })], state).followUps,
    ).toEqual(["Why?"]);
  });

  it("tracks the files changed and drops one whose edit was undone", () => {
    let state = apply([
      ev(1, { type: "file_changed", path: "a.ts", diff: "+x", additions: 1, deletions: 0 }),
    ]);
    expect(state.changedFiles).toHaveLength(1);
    state = apply(
      [ev(2, { type: "file_changed", path: "a.ts", diff: "", additions: 0, deletions: 0 })],
      state,
    );
    expect(state.changedFiles).toHaveLength(0);
  });

  it("returns the same state when nothing changes", () => {
    const state = apply([turn(1)]);
    expect(sessionReducer(state, { kind: "events", events: [] })).toBe(state);
  });
});

describe("event store", () => {
  it("appends new events, skips repeats and notes events that land in the middle", () => {
    const store = new EventStore();
    expect(store.merge([ev(1, {}), ev(2, {})])).toEqual({ type: "appended", from: 0 });
    expect(store.merge([ev(2, {})])).toEqual({ type: "nothing" });
    expect(store.merge([ev(3, {})])).toEqual({ type: "appended", from: 2 });
    expect(store.merge([ev(0, {})])).toEqual({ type: "inserted" });
    expect(store.events.map((e) => e.seq)).toEqual([0, 1, 2, 3]);
  });

  it("starts a full page at the first typed message", () => {
    const page = [ev(1, { type: "output" }), user(2, "x", "steering"), user(3, "y"), ev(4, {})];
    expect(startAtTurn(page).map((e) => e.seq)).toEqual([3, 4]);
  });
});
