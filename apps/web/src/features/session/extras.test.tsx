import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { ev } from "./test-events";

const base = (kind: "chat" | "project", events: ReturnType<typeof ev>[], extra = {}) => ({
  "GET /api/sessions/s1": () => ({
    id: "s1",
    title: "Release",
    kind,
    project_id: kind === "project" ? "r1" : null,
  }),
  "GET /api/sessions/s1/events": () => events,
  "GET /api/chats": () => [],
  "GET /api/chat-folders": () => [],
  ...extra,
});

const typed = [
  ev(1, { type: "user_message", text: "Ship it", source: "human" }),
  ev(2, { type: "turn_started", turn: 1 }),
  ev(3, { type: "output", chunk: "Done" }),
  ev(4, { type: "turn_ended", turn: 1, reason: { kind: "completed" } }),
];

describe("session extras", () => {
  beforeEach(() => {
    FakeSocket.all = [];
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(800);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(900);
  });
  afterEach(() => vi.restoreAllMocks());

  it("compares, keeps and restores a checkpoint", async () => {
    const { host } = renderApp(
      "/chats/s1",
      base(
        "chat",
        [ev(1, { type: "checkpoint_created", checkpoint: { number: 2, label: "before tests" } })],
        {
          "GET /api/sessions/s1/checkpoints": () => [
            { number: 2, pinned: false, label: "before tests" },
          ],
          "GET /api/sessions/s1/checkpoints/2/changes": () => [
            {
              path: "src/a.ts",
              change: "modified",
              diff: "@@ -1 +1 @@\n-a\n+b",
              additions: 1,
              deletions: 1,
            },
          ],
          "PUT /api/sessions/s1/checkpoints/2/pin": () => ({ number: 2, pinned: true }),
          "POST /api/sessions/s1/checkpoints/2/restore": () => ({ number: 2 }),
        },
      ),
    );
    expect(
      await screen.findByText(
        "Checkpoint 2 saved: before tests. Your files and branch are unchanged.",
      ),
    ).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Compare" }));
    expect(await screen.findByText("src/a.ts")).toBeInTheDocument();
    await userEvent.click(await screen.findByRole("button", { name: "Keep" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.path.endsWith("/pin"))?.body).toEqual({ pinned: true }),
    );
    await userEvent.click(screen.getByRole("button", { name: "Restore" }));
    const dialog = await screen.findByRole("alertdialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Restore files" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.path.endsWith("/restore"))?.body).toEqual({ confirm: true }),
    );
  });

  it("edits a message into a new branch and opens it", async () => {
    const { host, router } = renderApp(
      "/chats/s1",
      base("chat", typed, {
        "POST /api/sessions/s1/branch": () => ({ id: "s2", project_id: null }),
        "GET /api/sessions/s2": () => ({ id: "s2", title: "Release", kind: "chat" }),
        "GET /api/sessions/s2/events": () => [],
      }),
    );
    await screen.findByText("Ship it");
    await userEvent.click(screen.getByRole("button", { name: "Edit" }));
    const box = screen.getByRole("textbox", { name: "Edit your message" });
    await userEvent.clear(box);
    await userEvent.type(box, "Ship it on Friday");
    await userEvent.click(screen.getByRole("button", { name: "Save and branch" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/chats/s2"));
    expect(host.calls.find((c) => c.path === "/api/sessions/s1/branch")?.body).toEqual({
      seq: 1,
      text: "Ship it on Friday",
    });
  });

  it("branches a project session from a message", async () => {
    const { router } = renderApp(
      "/repositories/r1/sessions/s1",
      base("project", typed, {
        "POST /api/sessions/s1/fork": () => ({ id: "s3", project_id: "r1" }),
        "GET /api/sessions/s3": () => ({ id: "s3", title: "Fork", kind: "project" }),
        "GET /api/sessions/s3/events": () => [],
      }),
    );
    await screen.findByText("Ship it");
    await userEvent.click(screen.getByRole("button", { name: "Branch" }));
    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/repositories/r1/sessions/s3"),
    );
  });

  it("shows where the session sits among its branches", async () => {
    renderApp(
      "/chats/s1",
      base("chat", typed, {
        "GET /api/sessions/s1/branches": () => [
          { session_id: "s0", title: "a", created_at: 1 },
          { session_id: "s1", title: "b", created_at: 2 },
        ],
      }),
    );
    const nav = await screen.findByRole("navigation", { name: "Branches of this conversation" });
    expect(nav).toHaveTextContent("Branch 2 of 2");
    expect(within(nav).getByRole("link", { name: "Previous branch" })).toHaveAttribute(
      "href",
      "/chats/s0",
    );
  });

  it("retries the last message", async () => {
    const { host } = renderApp(
      "/chats/s1",
      base("chat", typed, { "POST /api/sessions/s1/undo": () => undefined }),
    );
    await screen.findByText("Ship it");
    await waitFor(() => expect(FakeSocket.all.length).toBeGreaterThan(0));
    act(() => FakeSocket.latest().accept());
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/sessions/s1/undo")).toBe(true),
    );
    await waitFor(() =>
      expect(FakeSocket.latest().sent.map((s) => JSON.parse(s))).toContainEqual(
        expect.objectContaining({ type: "send_message", text: "Ship it" }),
      ),
    );
  });

  it("shows the tools used in insights", async () => {
    renderApp(
      "/chats/s1",
      base("chat", [...typed, ev(5, { type: "tool_call", call_id: "c", name: "read", args: {} })], {
        "GET /api/sessions/s1/stats": () => ({
          usage: { input: 10, output: 5, cache_read: 0, cache_write: 0 },
          model_ms: 3000,
          tool_ms: 1000,
        }),
      }),
    );
    await userEvent.click(await screen.findByRole("button", { name: "Insights" }));
    const panel = await screen.findByRole("dialog");
    expect(await within(panel).findByText("15 tokens")).toBeInTheDocument();
    expect(within(panel).getByText("Read")).toBeInTheDocument();
  });

  it("makes and revokes a share link", async () => {
    const { platform } = renderApp(
      "/chats/s1",
      base("chat", typed, {
        "GET /api/sessions/s1/share": () => null,
        "POST /api/sessions/s1/share": () => ({ token: "tok", created_at: 1 }),
        "DELETE /api/sessions/s1/share": () => undefined,
      }),
    );
    await userEvent.click(await screen.findByRole("button", { name: "Share" }));
    await userEvent.click(await screen.findByRole("button", { name: "Create link" }));
    const link = await screen.findByRole("textbox", { name: "Share link" });
    expect(link).toHaveValue("http://host.test/shared/tok");
    await userEvent.click(screen.getByRole("button", { name: "Copy link" }));
    expect(platform.calls).toContainEqual(["copyText", "http://host.test/shared/tok"]);
    await userEvent.click(screen.getByRole("button", { name: "Revoke link" }));
    expect(await screen.findByText("The link no longer works")).toBeInTheDocument();
  });
});

describe("chat media", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("searches pictures for a chat and links each to its page", async () => {
    const { host } = renderApp(
      "/chats/s1",
      base("chat", [], {
        "GET /api/sessions/s1/media": () => ({
          hits: [
            {
              title: "Red fox",
              url: "https://example.com/fox",
              thumbnail: "https://example.com/fox.jpg",
              engine: "x",
            },
          ],
        }),
      }),
    );
    await userEvent.click(await screen.findByRole("button", { name: "Pictures and videos" }));
    await userEvent.type(
      await screen.findByRole("textbox", { name: "Search for pictures or videos" }),
      "red fox",
    );
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    expect(await screen.findByRole("link", { name: /Red fox/ })).toHaveAttribute(
      "href",
      "https://example.com/fox",
    );
    expect(host.calls.find((c) => c.path.endsWith("/media"))).toBeTruthy();
  });
});
