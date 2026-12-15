import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { StrictMode } from "react";
import { toast } from "sonner";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ApprovalMode, SessionModel } from "@/api/types";
import { catalog } from "@/test/catalog";
import { fakeFetch } from "@/test/fake-fetch";
import { FakeSocket, openSocket } from "@/test/fake-socket";
import ProjectPage from "../ProjectPage";

beforeEach(() => {
  FakeSocket.reset();
  vi.stubGlobal("WebSocket", FakeSocket);
  // A wide screen.
  vi.spyOn(window, "matchMedia").mockReturnValue({ matches: true } as MediaQueryList);
  window.history.replaceState(null, "", "/projects/p1");
});
afterEach(() => {
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

const project = {
  id: "p1",
  name: "ingenious",
  path: "/code/ingenious",
  last_opened_at: 1,
  missing: false,
};
const session = (id: string, title: string, model: SessionModel | null = null) => ({
  id,
  project_id: "p1",
  title,
  created_at: 1,
  updated_at: Date.now(),
  running: false,
  model,
  approval_mode: "ask" as ApprovalMode,
});

describe("ProjectPage", () => {
  it("opens the most recent session when none is chosen", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [session("s2", "Newest"), session("s1", "Older")],
    });
    render(<ProjectPage projectId="p1" sessionId={null} />);
    await waitFor(() => expect(window.location.pathname).toBe("/projects/p1/sessions/s2"));
  });

  it("reports the project's broken agent files when it opens", async () => {
    const warning = vi.spyOn(toast, "warning");
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [session("s2", "Newest")],
      "GET /api/projects/p1/agents": {
        agents: [],
        problems: [
          { path: ".agents/agents/broken.md", error: "the frontmatter has no description" },
        ],
      },
    });
    render(<ProjectPage projectId="p1" sessionId={null} />);
    await waitFor(() =>
      expect(warning).toHaveBeenCalledWith(
        "An agent file in this project could not be read",
        expect.objectContaining({
          description: ".agents/agents/broken.md: the frontmatter has no description",
        }),
      ),
    );
    warning.mockRestore();
  });

  it("creates a first session for a project without any", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [],
      "POST /api/projects/p1/sessions": session("s9", "New session"),
    });
    render(<ProjectPage projectId="p1" sessionId={null} />);
    await waitFor(() => expect(window.location.pathname).toBe("/projects/p1/sessions/s9"));
  });

  it("creates only one first session even when effects run twice", async () => {
    const fetch = fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [],
      "POST /api/projects/p1/sessions": session("s9", "New session"),
    });
    render(
      <StrictMode>
        <ProjectPage projectId="p1" sessionId={null} />
      </StrictMode>,
    );
    await waitFor(() => expect(window.location.pathname).toBe("/projects/p1/sessions/s9"));
    const posts = fetch.mock.calls.filter(([, init]) => init?.method === "POST");
    expect(posts).toHaveLength(1);
  });

  it("shows the chosen session's workspace", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [session("s2", "Newest"), session("s1", "Older")],
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    expect(await screen.findByPlaceholderText(/ask ingenious/i)).toBeInTheDocument();
  });

  it("switching sessions connects the workspace to the other session", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [session("s2", "Newest"), session("s1", "Older")],
    });
    const { rerender } = render(<ProjectPage projectId="p1" sessionId="s1" />);
    await screen.findByPlaceholderText(/ask ingenious/i);
    rerender(<ProjectPage projectId="p1" sessionId="s2" />);
    const socket = FakeSocket.instances[FakeSocket.instances.length - 1];
    await openSocket(socket);
    await userEvent.type(screen.getByPlaceholderText(/ask ingenious/i), "hi{Enter}");
    expect(JSON.parse(socket.sent[0]).session_id).toBe("s2");
  });

  it("asks for a provider instead of starting a first session when none is configured", async () => {
    const fetch = fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/models": { ...catalog, providers: [], default: null },
      "GET /api/projects/p1/sessions": [],
    });
    render(<ProjectPage projectId="p1" sessionId={null} />);

    const link = await screen.findByRole("link", { name: /open settings/i });
    expect(link).toHaveAttribute("href", "/settings/providers");
    expect(screen.getByText(/no model provider/i)).toBeInTheDocument();
    expect(fetch.mock.calls.some(([, init]) => init?.method === "POST")).toBe(false);
  });

  it("shows why a first session could not be created", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [],
      "GET /api/models": catalog,
      "POST /api/projects/p1/sessions": () => ({ status: 500, body: { error: "disk full" } }),
    });
    render(<ProjectPage projectId="p1" sessionId={null} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("disk full");
  });

  it("opening an old session shows its messages, tool calls and diffs in order", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [session("s1", "Older")],
      "GET /api/sessions/s1/events": [
        {
          seq: 1,
          ts: 0,
          type: "user_message",
          session_id: "s1",
          text: "fix the typo",
          source: "human",
        },
        { seq: 2, ts: 0, type: "turn_started", session_id: "s1", turn: 1 },
        { seq: 3, ts: 0, type: "output", session_id: "s1", chunk: "Reading it." },
        {
          seq: 4,
          type: "tool_call",
          session_id: "s1",
          call_id: "t1",
          name: "edit_file",
          args: { path: "a.md" },
          turn: 1,
          step: 1,
        },
        {
          seq: 5,
          type: "tool_result",
          session_id: "s1",
          call_id: "t1",
          output: "Edited a.md",
          is_error: false,
          meta: null,
          started_at: 0,
          ended_at: 0,
        },
        {
          seq: 6,
          type: "file_changed",
          session_id: "s1",
          path: "a.md",
          diff: "@@ -1 +1 @@\n-teh\n+the\n",
          additions: 1,
          deletions: 1,
        },
        { seq: 7, ts: 0, type: "output", session_id: "s1", chunk: "Fixed." },
        { seq: 8, ts: 0, type: "done", session_id: "s1" },
      ],
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    // The session shows once the list says where it works.
    await screen.findByPlaceholderText(/ask ingenious/i);
    // The page opens one socket for the session list and one for the session.
    for (const socket of [...FakeSocket.instances]) await openSocket(socket);

    const texts = screen.getAllByTestId("message-text").map((el) => el.textContent);
    expect(texts).toEqual(["fix the typo", "Reading it.", "Fixed."]);
    // The finished turn is folded under the work it did; unfold it, then the row.
    await userEvent.click(screen.getByRole("button", { name: "Edited files · Completed" }));
    await userEvent.click(screen.getByRole("button", { name: "Edit · a.md" }));
    expect(screen.getByTestId("tool-output")).toHaveTextContent("Edited a.md");
    fireEvent.keyDown(window, { code: "KeyB", metaKey: true, shiftKey: true });
    await userEvent.click(screen.getByRole("button", { name: /^Code review and changes/ }));
    expect(
      screen.getAllByRole("button", { name: /a\.md/ }).some((b) => b.textContent?.includes("+1−1")),
    ).toBe(true);
  });

  it("shows an error for an unknown project", async () => {
    fakeFetch({
      "GET /api/projects/zz": () => ({ status: 404, body: { error: "project not found" } }),
      "GET /api/projects/zz/sessions": () => ({
        status: 404,
        body: { error: "project not found" },
      }),
    });
    render(<ProjectPage projectId="zz" sessionId={null} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("project not found");
  });

  it("the composer shows each session's own model", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/models": catalog,
      "GET /api/projects/p1/sessions": [
        session("s2", "Second", {
          provider: "anthropic",
          model: "claude-sonnet-5-5",
          effort: "low",
        }),
        session("s1", "First", { provider: "anthropic", model: "claude-opus-5-5", effort: "max" }),
      ],
    });
    const { rerender } = render(<ProjectPage projectId="p1" sessionId="s1" />);
    const composer = await screen.findByRole("form", { name: /composer/i });
    const opus = await within(composer).findByRole("button", { name: "Model: Claude Opus 5.5" });
    expect(opus).toHaveTextContent("Max");

    rerender(<ProjectPage projectId="p1" sessionId="s2" />);
    const sonnet = await screen.findByRole("button", { name: "Model: Claude Sonnet 5.5" });
    expect(sonnet).toHaveTextContent("Low");
  });

  it("changes the session's model from the composer", async () => {
    const sonnet = { provider: "anthropic", model: "claude-sonnet-5-5", effort: "max" };
    let model: SessionModel = { ...sonnet, model: "claude-opus-5-5" } as SessionModel;
    const fetch = fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/models": catalog,
      "GET /api/projects/p1/sessions": () => ({ body: [session("s1", "Older", model)] }),
      "PUT /api/sessions/s1/model": (init: RequestInit | undefined) => {
        model = JSON.parse(String(init?.body)).model;
        return { body: session("s1", "Older", model) };
      },
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    await userEvent.click(await screen.findByRole("button", { name: "Model: Claude Opus 5.5" }));
    await userEvent.click(screen.getByRole("menuitemradio", { name: "Claude Sonnet 5.5" }));

    expect(
      await screen.findByRole("button", { name: "Model: Claude Sonnet 5.5" }),
    ).toBeInTheDocument();
    const put = fetch.mock.calls.find(([, init]) => init?.method === "PUT");
    expect(JSON.parse(String(put?.[1]?.body))).toEqual({ model: sonnet });
  });

  it("/model opens the model list and applies the choice without messaging the agent", async () => {
    const opus = { provider: "anthropic", model: "claude-opus-5-5", effort: "max" } as SessionModel;
    let model = opus;
    const fetch = fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/models": catalog,
      "GET /api/projects/p1/sessions": () => ({ body: [session("s1", "Older", model)] }),
      "PUT /api/sessions/s1/model": (init: RequestInit | undefined) => {
        model = JSON.parse(String(init?.body)).model;
        return { body: session("s1", "Older", model) };
      },
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    await screen.findByRole("button", { name: /^model:/i });
    const input = screen.getByPlaceholderText(/ask ingenious/i);
    await userEvent.type(input, "/model{Enter}");
    await userEvent.click(await screen.findByRole("menuitemradio", { name: "Claude Sonnet 5.5" }));

    expect(
      await screen.findByRole("button", { name: "Model: Claude Sonnet 5.5" }),
    ).toBeInTheDocument();
    expect(input).toHaveValue("");
    const sent = FakeSocket.instances.flatMap((socket) => socket.sent);
    expect(sent.join("")).not.toContain("/model");
    expect(fetch.mock.calls.some(([, init]) => String(init?.body).includes("/model"))).toBe(false);
  });

  it.each(["{Escape}", "{Enter}"])(
    "returns to the message box when the /model list closes with %s",
    async (key) => {
      fakeFetch({
        "GET /api/projects/p1": project,
        "GET /api/models": catalog,
        "GET /api/projects/p1/sessions": [session("s1", "Older")],
      });
      render(<ProjectPage projectId="p1" sessionId="s1" />);
      await screen.findByRole("button", { name: /^model:/i });
      const input = screen.getByPlaceholderText(/ask ingenious/i);
      await userEvent.type(input, "/model{Enter}");
      await screen.findByRole("menu");
      await userEvent.keyboard(key);
      await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
      await waitFor(() => expect(input).toHaveFocus());
    },
  );

  it("/model is dimmed, keeps the text and says why while a turn runs", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/models": catalog,
      "GET /api/projects/p1/sessions": [session("s1", "Older")],
      "GET /api/sessions/s1/events": [],
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    await screen.findByRole("button", { name: /^model:/i });
    // The page opens one socket for the session list and one for the session.
    const sockets = [...FakeSocket.instances];
    for (const socket of sockets) await openSocket(socket);
    act(() => {
      for (const socket of sockets) {
        socket.emit({ type: "turn_started", session_id: "s1", turn: 1 }, 1);
      }
    });
    const input = screen.getByPlaceholderText(/ask ingenious/i);
    await userEvent.type(input, "/model{Enter}");

    const option = screen.getByRole("option", { name: /\/model/i });
    expect(option).toHaveAttribute("aria-disabled", "true");
    expect(option).toHaveTextContent(/not while a turn is running/i);
    expect(input).toHaveValue("/model");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(sockets.flatMap((socket) => socket.sent).join("")).not.toContain("/model");
  });

  it("shows why the model could not be changed", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/models": catalog,
      "GET /api/projects/p1/sessions": [session("s1", "Older")],
      "PUT /api/sessions/s1/model": () => ({ status: 409, body: { error: "no API key" } }),
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    await userEvent.click(await screen.findByRole("button", { name: /^model:/i }));
    await userEvent.click(screen.getByRole("menuitemradio", { name: "Echo" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("no API key");
  });

  it("picks the session's agent from the composer's list of project agents", async () => {
    let agent: string | null = null;
    const fetch = fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/models": catalog,
      "GET /api/projects/p1/sessions": () => ({ body: [{ ...session("s1", "Older"), agent }] }),
      "GET /api/projects/p1/agents": {
        agents: [
          {
            name: "reviewer",
            description: "Reviews changes",
            tools: ["read", "grep"],
            path: ".agents/agents/reviewer.md",
          },
        ],
        problems: [],
      },
      "PUT /api/sessions/s1/agent": (init: RequestInit | undefined) => {
        agent = JSON.parse(String(init?.body)).agent;
        return { body: { ...session("s1", "Older"), agent } };
      },
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    await userEvent.click(await screen.findByRole("button", { name: "Agent: Default agent" }));
    await userEvent.click(screen.getByRole("menuitemradio", { name: /reviewer/ }));

    expect(await screen.findByRole("button", { name: "Agent: reviewer" })).toBeInTheDocument();
    const put = fetch.mock.calls.find(([, init]) => init?.method === "PUT");
    expect(JSON.parse(String(put?.[1]?.body))).toEqual({ agent: "reviewer" });
  });

  it("shows why an agent was refused", async () => {
    const refusal =
      "The dba agent cannot run in this session: it names the tool mcp__db__query, which this session does not have.";
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [session("s1", "Older")],
      "GET /api/projects/p1/agents": {
        agents: [
          {
            name: "dba",
            description: "Queries the database",
            tools: ["mcp__db__query"],
            path: ".agents/agents/dba.md",
          },
        ],
        problems: [],
      },
      "PUT /api/sessions/s1/agent": () => ({ status: 400, body: { error: refusal } }),
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    await userEvent.click(await screen.findByRole("button", { name: "Agent: Default agent" }));
    await userEvent.click(screen.getByRole("menuitemradio", { name: /dba/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent(refusal);
    expect(screen.getByRole("button", { name: "Agent: Default agent" })).toBeInTheDocument();
  });

  it("changes the approval mode from the composer", async () => {
    let mode: ApprovalMode = "ask";
    const fetch = fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/models": catalog,
      "GET /api/projects/p1/sessions": () => ({
        body: [{ ...session("s1", "Older"), approval_mode: mode }],
      }),
      "PUT /api/sessions/s1/approval-mode": (init: RequestInit | undefined) => {
        mode = JSON.parse(String(init?.body)).mode;
        return { body: { ...session("s1", "Older"), approval_mode: mode } };
      },
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    await userEvent.click(await screen.findByRole("button", { name: /approval mode: ask/i }));
    await userEvent.click(screen.getByRole("menuitemradio", { name: /auto-edit/i }));

    expect(
      await screen.findByRole("button", { name: /approval mode: auto-edit/i }),
    ).toBeInTheDocument();
    expect(fetch.mock.calls.some(([, init]) => init?.method === "PUT")).toBe(true);
  });

  it("shows why the approval mode could not be changed", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [session("s1", "Older")],
      "PUT /api/sessions/s1/approval-mode": () => ({ status: 500, body: { error: "db locked" } }),
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    await userEvent.click(await screen.findByRole("button", { name: /approval mode: ask/i }));
    await userEvent.click(screen.getByRole("menuitemradio", { name: /full-auto/i }));
    expect(await screen.findByRole("alert")).toHaveTextContent("db locked");
  });

  it("above the composer, shows the project on the left and its branch and changes on the right", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [session("s1", "Older")],
      "GET /api/projects/p1/git/status": { branch: "main", detached: false, staged: 1, changed: 0 },
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    const badge = await screen.findByRole("group", { name: /git status/i });
    // The right-hand group ends with the branch, after any pull request.
    const right = badge.parentElement as HTMLElement;
    const bar = right.parentElement as HTMLElement;
    expect(bar.firstElementChild).toHaveAccessibleName("Project: ingenious");
    expect(bar.lastElementChild).toBe(right);
    expect(right.lastElementChild).toBe(badge);
    expect(badge).toHaveTextContent("main");
    expect(badge).toHaveTextContent("1 staged");
  });

  it("above the composer, shows the session's pull request and where it stands", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [session("s1", "Older")],
      "GET /api/projects/p1/git/status": {
        branch: "feat/x",
        detached: false,
        staged: 0,
        changed: 0,
      },
      "GET /api/sessions/s1/pull-request": {
        number: 9,
        url: "https://github.com/acme/widgets/pull/9",
        title: "Add widgets",
        state: "merged",
      },
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    expect(await screen.findByRole("link", { name: "Pull request #9: Merged" })).toHaveTextContent(
      "#9 Merged",
    );
  });

  it("a session in its own worktree shows the worktree's branch and files", async () => {
    const fetch = fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [
        {
          ...session("s1", "Isolated"),
          worktree: { path: "/data/worktrees/s1", branch: "ingenious/s1", removed: false },
        },
      ],
      "GET /api/sessions/s1/git/status": {
        branch: "ingenious/s1",
        detached: false,
        staged: 0,
        changed: 2,
      },
      "GET /api/projects/p1/git/status": { branch: "main", detached: false, staged: 0, changed: 0 },
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    const badge = await screen.findByRole("group", { name: /git status/i });
    await waitFor(() => expect(badge).toHaveTextContent("ingenious/s1"));
    expect(badge).toHaveTextContent("2 changed");
    expect(screen.getByRole("group", { name: "Worktree" })).toHaveTextContent("/data/worktrees/s1");
    const urls = fetch.mock.calls.map(([url]) => String(url));
    expect(urls).not.toContain("/api/projects/p1/git/status");
  });

  it("warns above the chat when the sandbox is unavailable", async () => {
    fakeFetch({
      "GET /api/projects/p1": project,
      "GET /api/projects/p1/sessions": [session("s1", "Older")],
      "GET /api/sessions/s1/sandbox": {
        name: "none",
        active: false,
        writable: [],
        network: false,
        problem: "bwrap is not installed",
      },
    });
    render(<ProjectPage projectId="p1" sessionId="s1" />);
    expect(await screen.findByRole("group", { name: /sandbox/i })).toHaveTextContent(
      "bwrap is not installed",
    );
  });
});
