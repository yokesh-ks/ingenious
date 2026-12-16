import { render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Session } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import { FakeSocket } from "@/test/fake-socket";
import ChatPage from "../ChatPage";

beforeEach(() => {
  FakeSocket.reset();
  vi.stubGlobal("WebSocket", FakeSocket);
  vi.spyOn(window, "matchMedia").mockReturnValue({ matches: true } as MediaQueryList);
  window.history.replaceState(null, "", "/chats/c1");
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.history.replaceState(null, "", "/");
});

const chat: Session = {
  id: "c1",
  project_id: null,
  kind: "chat",
  folder: null,
  title: "Plan the trip",
  created_at: 1,
  updated_at: 1,
  running: false,
  model: null,
  approval_mode: "ask",
  pinned: false,
  archived: false,
};

describe("ChatPage", () => {
  it("shows the chat with its scratch folder as the only writable folder", async () => {
    const fetch = fakeFetch({
      "GET /api/chats": [chat],
      "GET /api/sessions/c1/sandbox": {
        name: "bubblewrap",
        active: true,
        writable: ["/data/ingenious/chats/c1"],
        network: false,
        problem: null,
        use_my_browser: false,
      },
    });
    render(<ChatPage sessionId="c1" />);

    expect(await screen.findByPlaceholderText(/ask ingenious/i)).toBeInTheDocument();
    expect(await screen.findByRole("group", { name: /sandbox/i })).toHaveTextContent(
      "writable: /data/ingenious/chats/c1",
    );
    // A chat has no project: no git status or project picker is asked for.
    const paths = fetch.mock.calls.map(([url]) => String(url));
    expect(paths.some((url) => url.includes("/api/projects"))).toBe(false);
  });
});
