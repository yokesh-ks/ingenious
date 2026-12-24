import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { EventSocket, HostProvider, LiveProvider } from "@/host";
import { fakeHost } from "@/test/fake-host";
import { FakeSocket } from "@/test/fake-socket";
import { SessionView } from "./session-view";
import { ev } from "./test-events";

const session = { id: "s1", title: "Fix the build", running: true };

function setup(events: ReturnType<typeof ev>[]) {
  const host = fakeHost({
    "GET /api/sessions/s1": () => session,
    "GET /api/sessions/s1/events": () => events,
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

async function connected() {
  await waitFor(() => expect(FakeSocket.all.length).toBeGreaterThan(0));
  act(() => FakeSocket.latest().accept());
  return FakeSocket.latest();
}

describe("session view", () => {
  beforeEach(() => {
    FakeSocket.all = [];
    // jsdom has no layout: give the transcript's scroller a size.
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(800);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(900);
  });
  afterEach(() => vi.restoreAllMocks());

  it("shows the transcript and streams new text into it", async () => {
    setup([
      ev(1, { type: "user_message", text: "Why does the build fail?", source: "human" }),
      ev(2, { type: "turn_started", turn: 1 }),
      ev(3, { type: "output", chunk: "Looking" }),
    ]);
    expect(await screen.findByRole("heading", { name: "Fix the build" })).toBeInTheDocument();
    expect(await screen.findByText("Why does the build fail?")).toBeInTheDocument();
    expect(screen.getByText("Looking")).toBeInTheDocument();
    const socket = await connected();
    act(() => socket.receive(ev(4, { type: "output", chunk: " at the logs" })));
    expect(await screen.findByText("Looking at the logs")).toBeInTheDocument();
    expect(screen.getByText("Ingenious is thinking…")).toBeInTheDocument();
  });

  it("answers an approval over the socket", async () => {
    setup([
      ev(1, { type: "turn_started", turn: 1 }),
      ev(2, { type: "tool_call", call_id: "c1", name: "bash", args: { command: "npm test" } }),
      ev(3, {
        type: "approval_requested",
        call_id: "c1",
        kind: "command",
        command: "npm test",
        path: null,
        diff: null,
      }),
    ]);
    const panel = await screen.findByRole("region", { name: "Approval needed" });
    expect(within(panel).getByText("Run this command?")).toBeInTheDocument();
    const socket = await connected();
    await userEvent.click(within(panel).getByRole("button", { name: "Approve" }));
    await waitFor(() =>
      expect(socket.sent.map((s) => JSON.parse(s))).toContainEqual({
        type: "answer_approval",
        session_id: "s1",
        call_id: "c1",
        decision: "approve",
      }),
    );
    act(() =>
      socket.receive(ev(4, { type: "approval_resolved", call_id: "c1", decision: "approve" })),
    );
    // Once answered, the step folds back to its one line.
    await waitFor(() => expect(panel).not.toBeInTheDocument());
    expect(screen.getByRole("button", { name: "Run · npm test" })).toHaveAttribute(
      "aria-expanded",
      "false",
    );
  });

  it("answers a question", async () => {
    setup([
      ev(1, { type: "turn_started", turn: 1 }),
      ev(2, { type: "tool_call", call_id: "q1", name: "ask_user_question", args: {} }),
      ev(3, {
        type: "question_asked",
        call_id: "q1",
        questions: [
          {
            id: "a",
            question: "Which branch?",
            header: null,
            multi_select: false,
            options: [
              { label: "main", description: null },
              { label: "dev", description: "The next release" },
            ],
          },
        ],
      }),
    ]);
    const socket = await connected();
    await userEvent.click(await screen.findByRole("radio", { name: /dev/ }));
    await userEvent.click(screen.getByRole("button", { name: "Submit answers" }));
    await waitFor(() =>
      expect(socket.sent.map((s) => JSON.parse(s))).toContainEqual({
        type: "answer_question",
        session_id: "s1",
        call_id: "q1",
        answers: [{ id: "a", selected: ["dev"] }],
      }),
    );
  });

  it("stops the running turn", async () => {
    setup([ev(1, { type: "turn_started", turn: 1 })]);
    const socket = await connected();
    await userEvent.click(await screen.findByRole("button", { name: "Stop the agent" }));
    await waitFor(() =>
      expect(socket.sent.map((s) => JSON.parse(s))).toContainEqual({
        type: "interrupt",
        session_id: "s1",
      }),
    );
  });

  it("renders a long transcript through the virtual list", async () => {
    const events = Array.from({ length: 400 }, (_, i) =>
      ev(i + 1, { type: "user_message", text: `message ${i}`, source: "human" }),
    );
    setup(events);
    expect(await screen.findByRole("list", { name: "Session" })).toBeInTheDocument();
    expect(screen.getAllByRole("listitem").length).toBeLessThan(100);
  });
});
