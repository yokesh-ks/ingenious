import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ev } from "@/features/session/test-events";
import { FakeSocket } from "@/test/fake-socket";
import { EventSocket, HostProvider } from "@/host";
import { fakePlatform, PlatformProvider } from "@/platform";
import { fakeHost } from "@/test/fake-host";
import { renderApp } from "@/test/render-app";
import { SharedSessionPage } from "./shared-session-page";

describe("shared pages", () => {
  beforeEach(() => {
    FakeSocket.all = [];
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(800);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(900);
  });
  afterEach(() => vi.restoreAllMocks());

  it("shows a shared session read-only and live, with no pairing", async () => {
    const host = fakeHost({
      "POST /api/protocol/handshake": () =>
        new Response(JSON.stringify({ error: "unpaired" }), { status: 401 }),
      "GET /api/shared/tok": () => ({ title: "Deploy", project_name: "site", running: true }),
      "GET /api/shared/tok/events": () => [
        ev(1, { type: "turn_started", turn: 1 }),
        ev(2, { type: "tool_call", call_id: "c1", name: "bash", args: { command: "deploy" } }),
        ev(3, {
          type: "approval_requested",
          call_id: "c1",
          kind: "command",
          command: "deploy",
          path: null,
          diff: null,
        }),
      ],
    });
    const socket = new EventSocket({
      url: "ws://h/api/shared/tok/ws",
      open: FakeSocket.open,
      backoff: () => 0,
      batchMs: 0,
    });
    render(
      <PlatformProvider platform={fakePlatform().platform}>
        <HostProvider client={host.client()}>
          <SharedSessionPage token="tok" socket={socket} />
        </HostProvider>
      </PlatformProvider>,
    );
    expect(await screen.findByRole("heading", { name: "Deploy" })).toBeInTheDocument();
    expect(screen.getByText("Read-only")).toBeInTheDocument();
    expect(await screen.findByText("Run this command?")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Approve" })).not.toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: "Composer" })).not.toBeInTheDocument();
    await waitFor(() => expect(FakeSocket.all).toHaveLength(1));
    act(() => FakeSocket.latest().accept());
    act(() =>
      FakeSocket.latest().receive(
        ev(4, { type: "output", chunk: "Deployed", session_id: "real-id" }),
      ),
    );
    expect(await screen.findByText("Deployed")).toBeInTheDocument();
  });

  it("says when a shared link is gone", async () => {
    renderApp("/shared/old", {});
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "This link does not exist or was revoked.",
    );
  });

  it("shows a shared artifact in a sandbox and takes comments", async () => {
    const { host } = renderApp("/shared/a/art", {
      "GET /api/shared/artifacts/art": () => ({
        title: "Roadmap",
        kind: "doc",
        version: 1,
        updated_at: 1,
        role: "commenter",
      }),
      "GET /api/shared/artifacts/art/comments": () => [],
      "POST /api/shared/artifacts/art/comments": ({ body }) => ({
        id: 1,
        created_at: Date.now(),
        ...(body as object),
      }),
    });
    const frame = await screen.findByTitle("Roadmap");
    expect(frame).toHaveAttribute("sandbox", "allow-scripts");
    expect(frame).toHaveAttribute("src", "http://host.test/api/shared/artifacts/art/page");
    await userEvent.type(screen.getByRole("textbox", { name: "Your name" }), "Ana");
    await userEvent.type(screen.getByRole("textbox", { name: "Comment" }), "Looks good");
    await userEvent.click(screen.getByRole("button", { name: "Add comment" }));
    expect(await screen.findByText("Looks good")).toBeInTheDocument();
    expect(
      host.calls.find((c) => c.method === "POST" && c.path.endsWith("/comments"))?.body,
    ).toEqual({
      author: "Ana",
      body: "Looks good",
    });
  });
});
