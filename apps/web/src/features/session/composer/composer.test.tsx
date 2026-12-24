import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { EventSocket, HostProvider, LiveProvider } from "@/host";
import { fakeHost } from "@/test/fake-host";
import { FakeSocket } from "@/test/fake-socket";
import { SessionView } from "../session-view";
import { ev } from "../test-events";
import { slashCommands, typedCommand } from "./slash";

const catalog = {
  default: null,
  providers: [
    {
      id: "anthropic",
      name: "Anthropic",
      models: [
        {
          id: "m-small",
          name: "Small",
          efforts: ["low"],
          details: { images: { value: false, source: "x" } },
        },
        { id: "m-big", name: "Big", efforts: ["low", "high"], details: { images: null } },
      ],
    },
  ],
};

function setup(kind: "chat" | "project", events: ReturnType<typeof ev>[] = [], extra = {}) {
  let model = { provider: "anthropic", model: "m-big", effort: "low" };
  const host = fakeHost({
    "GET /api/sessions/s1": () => ({ id: "s1", title: "Plans", kind, model }),
    "GET /api/sessions/s1/events": () => events,
    "GET /api/models": () => catalog,
    "GET /api/skills": () => [
      { id: "k", name: "release-notes", description: "Write release notes", enabled: true },
    ],
    "GET /api/toolsets": () => [
      { id: "core", name: "Core", description: "Read and edit", optional: false, tools: [] },
      { id: "web", name: "Web", description: "Search the web", optional: true, tools: [] },
    ],
    "GET /api/sessions/s1/toolsets": () => ({ toolsets: null }),
    "PUT /api/sessions/s1/toolsets": ({ body }) => body,
    "GET /api/sessions/s1/search-mode": () => ({ mode: "balanced", sources: [], domains: [] }),
    "PUT /api/sessions/s1/search-mode": ({ body }) => body,
    "GET /api/sessions/s1/documents": () => [],
    "PUT /api/sessions/s1/model": ({ body }) => {
      model = (body as { model: typeof model }).model;
      return { id: "s1", title: "Plans", kind, model };
    },
    "POST /api/sessions/s1/compact": () => ({}),
    ...extra,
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

const sent = (socket: FakeSocket) => socket.sent.map((s) => JSON.parse(s));

describe("composer", () => {
  beforeEach(() => {
    FakeSocket.all = [];
    localStorage.clear();
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(800);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(900);
  });
  afterEach(() => vi.restoreAllMocks());

  it("sends on Enter, keeps Shift+Enter as a new line and clears the draft", async () => {
    setup("project");
    const socket = await connected();
    const box = await screen.findByRole("textbox", { name: "Composer" });
    await userEvent.type(box, "Fix the tests{Shift>}{Enter}{/Shift}please");
    expect(localStorage.getItem("ingenious.draft.s1")).toBe("Fix the tests\nplease");
    await userEvent.keyboard("{Enter}");
    await waitFor(() =>
      expect(sent(socket)).toContainEqual({
        type: "send_message",
        session_id: "s1",
        text: "Fix the tests\nplease",
        tools: true,
      }),
    );
    expect(box).toHaveValue("");
    expect(localStorage.getItem("ingenious.draft.s1")).toBeNull();
  });

  it("brings back the draft of a session", async () => {
    localStorage.setItem("ingenious.draft.s1", "half a thought");
    setup("project");
    expect(await screen.findByRole("textbox", { name: "Composer" })).toHaveValue("half a thought");
  });

  it("steers a running turn and stops it", async () => {
    setup("project", [ev(1, { type: "turn_started", turn: 1 })]);
    const socket = await connected();
    expect(
      await screen.findByText("A message sent now steers the running turn."),
    ).toBeInTheDocument();
    await userEvent.type(
      screen.getByRole("textbox", { name: "Composer" }),
      "also check lint{Enter}",
    );
    await userEvent.click(screen.getByRole("button", { name: "Stop the agent" }));
    await waitFor(() => {
      expect(sent(socket)).toContainEqual(
        expect.objectContaining({ type: "send_message", text: "also check lint" }),
      );
      expect(sent(socket)).toContainEqual({ type: "interrupt", session_id: "s1" });
    });
  });

  it("sends a chat's quick answer without tools", async () => {
    setup("chat");
    const socket = await connected();
    await userEvent.click(await screen.findByRole("button", { name: "Quick answer" }));
    await userEvent.type(
      screen.getByRole("textbox", { name: "Composer" }),
      "Capital of Peru?{Enter}",
    );
    await waitFor(() =>
      expect(sent(socket)).toContainEqual(
        expect.objectContaining({ text: "Capital of Peru?", tools: false }),
      ),
    );
  });

  it("switches the model and its effort and keeps them on the session", async () => {
    const host = setup("project");
    await userEvent.click(await screen.findByRole("combobox", { name: "Reasoning effort" }));
    await userEvent.click(await screen.findByRole("option", { name: "High effort" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.method === "PUT" && c.path === "/api/sessions/s1/model")?.body,
      ).toEqual({
        model: { provider: "anthropic", model: "m-big", effort: "high" },
      }),
    );
    await userEvent.click(screen.getByRole("combobox", { name: "Model" }));
    await userEvent.click(await screen.findByRole("option", { name: "Small" }));
    await waitFor(() =>
      expect(host.calls.findLast((c) => c.path === "/api/sessions/s1/model")?.body).toEqual({
        model: { provider: "anthropic", model: "m-small", effort: "low" },
      }),
    );
    // Small has one effort, so the effort picker goes.
    await waitFor(() =>
      expect(screen.queryByRole("combobox", { name: "Reasoning effort" })).not.toBeInTheDocument(),
    );
  });

  it("keeps a chat's search mode", async () => {
    const host = setup("chat");
    await userEvent.click(await screen.findByRole("combobox", { name: "Search mode" }));
    await userEvent.click(await screen.findByRole("option", { name: "Quality" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.method === "PUT" && c.path === "/api/sessions/s1/search-mode")
          ?.body,
      ).toEqual({ mode: "quality", sources: [], domains: [] }),
    );
  });

  it("turns an optional toolset off", async () => {
    const host = setup("project");
    await userEvent.click(await screen.findByRole("button", { name: "Toolsets" }));
    expect(await screen.findByRole("switch", { name: /Core/ })).toBeDisabled();
    await userEvent.click(screen.getByRole("switch", { name: /Web/ }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.method === "PUT" && c.path === "/api/sessions/s1/toolsets")?.body,
      ).toEqual({
        toolsets: [],
      }),
    );
  });

  it("offers commands and skills after a slash and sends a skill with the next message", async () => {
    setup("project");
    const socket = await connected();
    const box = await screen.findByRole("textbox", { name: "Composer" });
    await userEvent.type(box, "/rel");
    const list = await screen.findByRole("listbox", { name: "Commands" });
    expect(
      within(list)
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["/release-notesWrite release notes"]);
    await userEvent.keyboard("{Enter}");
    expect(screen.getByText("Skill: release-notes")).toBeInTheDocument();
    await userEvent.type(box, "for 2.1{Enter}");
    await waitFor(() =>
      expect(sent(socket)).toContainEqual(
        expect.objectContaining({ text: "for 2.1", skill: "release-notes" }),
      ),
    );
  });

  it("compacts the session from the slash menu", async () => {
    const host = setup("project");
    await userEvent.type(
      await screen.findByRole("textbox", { name: "Composer" }),
      "/compact{Enter}",
    );
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/sessions/s1/compact")).toBe(true),
    );
  });

  it("attaches an image and sends it with the message", async () => {
    setup("project");
    const socket = await connected();
    const file = new File(["png-bytes"], "plot.png", { type: "image/png" });
    await userEvent.upload(screen.getByLabelText("Attach image", { selector: "input" }), file);
    expect(await screen.findByRole("img", { name: "plot.png" })).toBeInTheDocument();
    await userEvent.type(screen.getByRole("textbox", { name: "Composer" }), "What is this?{Enter}");
    await waitFor(() => {
      const message = sent(socket).find((m) => m.type === "send_message");
      expect(message?.images).toEqual([
        { name: "plot.png", media_type: "image/png", data: btoa("png-bytes") },
      ]);
    });
  });

  it("says why an image cannot be attached", async () => {
    setup("project");
    await screen.findByRole("textbox", { name: "Composer" });
    const file = new File(["x"], "notes.txt", { type: "text/plain" });
    await userEvent.upload(screen.getByLabelText("Attach image", { selector: "input" }), file, {
      applyAccept: false,
    });
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "notes.txt is not a PNG, JPEG, GIF or WebP image.",
    );
  });

  it("uploads a document to a chat", async () => {
    const host = setup("chat", [], {
      "PUT /api/sessions/s1/documents/guide.pdf": () => ({
        name: "guide.pdf",
        pages: 3,
        passages: 9,
        added_at: 1,
      }),
    });
    await screen.findByRole("textbox", { name: "Composer" });
    const file = new File(["%PDF"], "guide.pdf", { type: "application/pdf" });
    await userEvent.upload(screen.getByLabelText("Attach document", { selector: "input" }), file);
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/sessions/s1/documents/guide.pdf")).toBe(true),
    );
  });
});

describe("slash commands", () => {
  it("reads the command being typed", () => {
    expect(typedCommand("/rev")).toBe("rev");
    expect(typedCommand("/")).toBe("");
    expect(typedCommand("/review this")).toBeNull();
    expect(typedCommand("hi /x")).toBeNull();
  });

  it("says why a command waits while a turn runs, and hides skills named like a command", () => {
    const list = slashCommands("", true, [
      { name: "review", enabled: true, description: "" },
      { name: "notes", enabled: false, description: "" },
    ] as never);
    expect(list.map((c) => c.name)).toEqual(["init", "review", "compact", "model"]);
    expect(list[0]?.unavailable).toBe("Wait for the running turn to end, or stop it.");
  });
});
