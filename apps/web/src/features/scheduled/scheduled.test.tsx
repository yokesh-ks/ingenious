import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";

const model = { provider: "p", model: "m", effort: "medium" };
const schedule = (fields: Record<string, unknown> = {}) => ({
  id: "s1",
  name: "Nightly report",
  prompt: "Summarise the day",
  rule: { kind: "daily", hour: 18, minute: 30 },
  model,
  folder_id: null,
  paused: false,
  state: "active",
  ended_at: null,
  created_at: 1,
  rule_set_at: 1,
  next_run_at: Date.now() + 3_600_000,
  target: { kind: "new" },
  reserved_session_id: null,
  template: null,
  ...fields,
});

const routes = {
  "GET /api/models": () => ({
    providers: [
      { id: "p", name: "Prov", models: [{ id: "m", name: "Model", efforts: [], details: {} }] },
    ],
    default: model,
  }),
  "GET /api/chat-folders": () => [],
  "GET /api/schedules/templates": () => [],
};

describe("scheduled", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("creates a schedule from the form", async () => {
    const { host } = renderApp("/scheduled", {
      ...routes,
      "GET /api/schedules": () => [],
      "POST /api/schedules": ({ body }) => schedule({ id: "s2", ...(body as object) }),
    });
    expect(await screen.findByText(/No schedules yet/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "New schedule" }));
    const form = screen.getByRole("form", { name: "New schedule" });
    await userEvent.type(within(form).getByRole("textbox", { name: "Name" }), "Standup");
    await userEvent.type(within(form).getByRole("textbox", { name: "Prompt" }), "What changed?");
    await userEvent.click(within(form).getByRole("button", { name: "Create schedule" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.method === "POST" && c.path === "/api/schedules")?.body,
      ).toEqual({
        name: "Standup",
        prompt: "What changed?",
        rule: { kind: "daily", hour: 9, minute: 0 },
        model,
        folder_id: null,
        target: { kind: "new" },
      }),
    );
  });

  it("runs, pauses and edits a schedule", async () => {
    let current = schedule();
    const { host } = renderApp("/scheduled", {
      ...routes,
      "GET /api/schedules": () => [current],
      "POST /api/schedules/s1/run": () => ({}),
      "POST /api/schedules/s1/pause": () => (current = schedule({ paused: true })),
      "PATCH /api/schedules/s1": ({ body }) =>
        (current = schedule(body as Record<string, unknown>)),
    });
    const list = await screen.findByRole("list", { name: "Schedules" });
    expect(within(list).getByText("Every day at 6:30 PM")).toBeInTheDocument();
    await userEvent.click(within(list).getByRole("button", { name: "Run Nightly report now" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/schedules/s1/run")).toBe(true),
    );
    await userEvent.click(within(list).getByRole("button", { name: "Pause Nightly report" }));
    expect(await within(list).findByText("Paused")).toBeInTheDocument();
    expect(within(list).getByText(/No next run while paused/)).toBeInTheDocument();
    await userEvent.click(within(list).getByRole("button", { name: "Edit Nightly report" }));
    const form = screen.getByRole("form", { name: "Edit Nightly report" });
    const prompt = within(form).getByRole("textbox", { name: "Prompt" });
    await userEvent.clear(prompt);
    await userEvent.type(prompt, "Summarise the week");
    await userEvent.click(within(form).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "PATCH")?.body).toMatchObject({
        prompt: "Summarise the week",
      }),
    );
  });

  it("shows run receipts in the history table", async () => {
    renderApp("/scheduled", {
      ...routes,
      "GET /api/schedules": () => [schedule()],
      "GET /api/schedules/s1/runs": () => [
        {
          id: "r1",
          schedule_id: "s1",
          session_id: "c9",
          due_at: 1_700_000_000_000,
          started_at: 1_700_000_060_000,
          finished_at: 1_700_000_065_000,
          status: "completed",
          late: true,
          error: null,
          files: [{ path: "/out/report.md", name: "report.md" }],
        },
      ],
    });
    await userEvent.click(await screen.findByRole("button", { name: "History" }));
    const history = await screen.findByRole("region", { name: "Run history of Nightly report" });
    const row = await within(history).findByRole("row", { name: /Completed/ });
    expect(within(row).getByText("report.md")).toBeInTheDocument();
    expect(within(row).getByText("5.0 s")).toBeInTheDocument();
    expect(within(row).getByRole("link", { name: "Open chat" })).toBeInTheDocument();
    expect(within(row).getByText(/late \(due/)).toBeInTheDocument();
  });

  it("reads the list again when a run starts a session", async () => {
    const { host } = renderApp("/scheduled", {
      ...routes,
      "GET /api/schedules": () => [schedule()],
    });
    await screen.findByRole("list", { name: "Schedules" });
    await waitFor(() => expect(FakeSocket.all.length).toBeGreaterThan(0));
    const socket = FakeSocket.latest();
    act(() => socket.accept());
    const before = host.calls.filter((c) => c.path === "/api/schedules").length;
    act(() =>
      socket.receive({
        seq: 1,
        ts: 0,
        session_id: "x",
        type: "session_started",
        cwd: "/",
        provider: "p",
        model: "m",
      }),
    );
    await waitFor(() =>
      expect(host.calls.filter((c) => c.path === "/api/schedules").length).toBeGreaterThan(before),
    );
  });
});
