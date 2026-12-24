import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { EventSocket, HostProvider, LiveProvider } from "@/host";
import { fakeHost } from "@/test/fake-host";
import { FakeSocket } from "@/test/fake-socket";
import { SessionView } from "../session/session-view";
import { ev } from "../session/test-events";
import {
  buildStats,
  buildTrajectory,
  cacheHit,
  formatMs,
  formatTokens,
  stepTiming,
  turnTotals,
} from "./model";

const n = (v: number, d?: number) => (d === undefined ? String(v) : v.toFixed(d));

const usage = { input: 200, output: 50, cache_read: 800, cache_write: 0 };

const log = [
  ev(1, { type: "session_started", provider: "anthropic", model: "m1", ts: 1000 }),
  ev(2, { type: "user_message", text: "Fix the **build**", source: "human", ts: 1000 }),
  ev(3, { type: "turn_started", turn: 1, ts: 1000 }),
  ev(4, { type: "system_prompt", text: "You are Ingenious." }),
  ev(5, { type: "step_started", turn: 1, step: 1, ts: 1000 }),
  ev(6, {
    type: "assistant_message",
    turn: 1,
    step: 1,
    provider: "anthropic",
    model: "m1",
    usage,
    content: [
      { type: "thinking", thinking: "Check the logs first." },
      { type: "text", text: "Reading the config." },
      { type: "tool_use", name: "read", input: { file_path: "/repo/src/build/config.ts" } },
    ],
  }),
  ev(7, {
    type: "tool_call",
    call_id: "c1",
    name: "read",
    args: { file_path: "/repo/src/build/config.ts" },
    turn: 1,
    step: 1,
  }),
  ev(8, {
    type: "tool_result",
    call_id: "c1",
    output: "export {}",
    is_error: false,
    started_at: 2000,
    ended_at: 2300,
  }),
  ev(9, {
    type: "step_ended",
    turn: 1,
    step: 1,
    usage,
    first_token_ms: 400,
    generation_ms: 1000,
    ts: 2500,
  }),
  ev(10, { type: "turn_ended", turn: 1, reason: { kind: "completed" }, ts: 3000 }),
];

describe("insights model", () => {
  it("folds the log into trajectory records", () => {
    const records = buildTrajectory(log);
    expect(records.map((r) => r.kind)).toEqual(["user", "system", "assistant", "tool"]);
    expect(records[0]?.preview).toBe("Fix the build");
    const reply = records[2];
    expect(reply?.thinking).toBe("Check the logs first.");
    expect(reply?.durationMs).toBe(1400);
    expect(reply?.usage).toEqual(usage);
    expect(records[3]?.preview).toBe("build/config.ts");
    expect(records[3]?.tool?.state).toBe("completed");
    expect(records[3]?.durationMs).toBe(300);
  });

  it("folds the log into turns, steps and timings", () => {
    const [turn] = buildStats(log);
    expect(turn?.state).toBe("completed");
    expect(turn?.trigger).toBe("Fix the **build**");
    const step = turn?.steps[0];
    expect(step?.tools[0]?.ms).toBe(300);
    expect(step && stepTiming(step)).toEqual({
      firstTokenMs: 400,
      modelMs: 1400,
      toolMs: 300,
      totalMs: 1500,
      tps: 50,
    });
    expect(turn && turnTotals(turn).totalMs).toBe(2000);
    expect(cacheHit(usage)).toBe(0.8);
  });

  it("formats times and token counts", () => {
    expect(formatMs(850, n)).toBe("850 ms");
    expect(formatMs(4200, n)).toBe("4.2 s");
    expect(formatMs(185_000, n)).toBe("3 m 05 s");
    expect(formatTokens(12_400, n)).toBe("12.4k");
  });
});

function setup(events = log) {
  const host = fakeHost({
    "GET /api/sessions/s1": () => ({ id: "s1", title: "Fix the build", running: false }),
    "GET /api/sessions/s1/events": () => events,
    "GET /api/sessions/s1/stats": () => ({
      turns: 1,
      steps: 1,
      usage_steps: 1,
      usage,
      model_ms: 1400,
      tool_ms: 300,
      ttft_ms: 400,
      ttft_steps: 1,
      decode_ms: 1000,
      decode_tokens: 50,
      last_context_tokens: 1000,
      context_window: null,
      estimated_cost: 12_340,
    }),
  });
  const socket = new EventSocket({
    url: "ws://h/ws",
    open: FakeSocket.open,
    backoff: () => 0,
    batchMs: 0,
  });
  render(
    <HostProvider client={host.client()}>
      <LiveProvider socket={socket}>
        <SessionView sessionId="s1" />
      </LiveProvider>
    </HostProvider>,
  );
  return host;
}

describe("trajectory and statistics tabs", () => {
  beforeEach(() => {
    FakeSocket.all = [];
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(800);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(900);
  });
  afterEach(() => vi.restoreAllMocks());

  it("lists the trajectory, expands a step and filters it", async () => {
    const host = setup();
    await userEvent.click(await screen.findByRole("radio", { name: "Trajectory" }));
    const list = await screen.findByRole("list", { name: "Trajectory" });
    const reply = within(list).getByRole("button", { name: /Reading the config/ });
    expect(reply).toHaveAttribute("aria-expanded", "false");
    await userEvent.click(reply);
    expect(reply).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("Check the logs first.")).toBeInTheDocument();
    await userEvent.type(
      screen.getByRole("searchbox", { name: "Search the trajectory" }),
      "config.ts",
    );
    await waitFor(() =>
      expect(within(list).queryByRole("button", { name: /Fix the build/ })).not.toBeInTheDocument(),
    );
    await userEvent.clear(screen.getByRole("searchbox"));
    const tool = screen.getByRole("button", { name: "Tool" });
    expect(tool).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(tool);
    await waitFor(() =>
      expect(within(list).queryByRole("button", { name: /read · build/ })).not.toBeInTheDocument(),
    );
    expect(host.calls.some((c) => c.path === "/api/sessions/s1/events")).toBe(true);
  });

  it("shows totals and every turn in the statistics table", async () => {
    setup();
    await userEvent.click(await screen.findByRole("radio", { name: "Statistics" }));
    const totals = await screen.findByRole("region", { name: "Whole-session total" });
    expect(within(totals).getByText("$0.01")).toBeInTheDocument();
    const table = await screen.findByRole("table");
    const row = within(table).getByRole("row", { name: /Turn 1/ });
    expect(within(row).getByText("completed")).toBeInTheDocument();
    await userEvent.click(row);
    expect(await screen.findByRole("region", { name: "Turn 1" })).toBeInTheDocument();
    expect(screen.getByText("Step 1")).toBeInTheDocument();
    expect(screen.getByText("80%")).toBeInTheDocument();
  });

  it("says when there is nothing yet", async () => {
    setup([]);
    await userEvent.click(await screen.findByRole("radio", { name: "Statistics" }));
    expect(
      await screen.findByText("No turns yet. Statistics appear once the agent has run a turn."),
    ).toBeInTheDocument();
    await userEvent.click(screen.getByRole("radio", { name: "Trajectory" }));
    expect(await screen.findByText(/No records yet/)).toBeInTheDocument();
  });

  it("adds live events to the full log", async () => {
    setup(log.slice(0, 3));
    await userEvent.click(await screen.findByRole("radio", { name: "Trajectory" }));
    await screen.findByRole("button", { name: /Fix the build/ });
    await waitFor(() => expect(FakeSocket.all.length).toBeGreaterThan(0));
    act(() => FakeSocket.latest().accept());
    act(() =>
      FakeSocket.latest().receive(
        ev(11, { type: "user_message", text: "Also run the tests", source: "human" }),
      ),
    );
    expect(await screen.findByRole("button", { name: /Also run the tests/ })).toBeInTheDocument();
  });
});
