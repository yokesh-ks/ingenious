import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Session } from "@/api/types";
import { SidebarProvider } from "@/components/ui/sidebar";
import { fakeFetch } from "@/test/fake-fetch";
import { FakeSocket } from "@/test/fake-socket";
import ChatsNav from "../../components/ChatsNav";

beforeEach(() => {
  FakeSocket.reset();
  vi.stubGlobal("WebSocket", FakeSocket);
  window.history.replaceState(null, "", "/");
});
afterEach(() => {
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

function chat(id: string, title: string, extra: Partial<Session> = {}): Session {
  return {
    id,
    project_id: null,
    kind: "chat",
    folder: null,
    title,
    created_at: 1,
    updated_at: 1,
    running: false,
    model: null,
    approval_mode: "ask",
    pinned: false,
    archived: false,
    ...extra,
  };
}

function renderNav() {
  return render(
    <SidebarProvider>
      <ChatsNav />
    </SidebarProvider>,
  );
}

describe("ChatsNav", () => {
  it("lists the chats, linking each to its page", async () => {
    fakeFetch({
      "GET /api/chats": [chat("c1", "Plan the trip", { pinned: true }), chat("c2", "Notes")],
    });
    renderNav();
    const link = await screen.findByRole("link", { name: /plan the trip/i });
    expect(link).toHaveAttribute("href", "/chats/c1");
    expect(screen.getByLabelText("Pinned")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Notes" })).toHaveAttribute("href", "/chats/c2");
  });

  it("marks the open chat", async () => {
    window.history.replaceState(null, "", "/chats/c2");
    fakeFetch({ "GET /api/chats": [chat("c1", "One"), chat("c2", "Two")] });
    renderNav();
    expect(await screen.findByRole("link", { name: "Two" })).toHaveAttribute(
      "aria-current",
      "page",
    );
  });

  it("starts a new chat from the header icon and opens it", async () => {
    const fetch = fakeFetch({
      "GET /api/chats": [],
      "POST /api/chats": chat("c9", "New session"),
    });
    renderNav();
    expect(await screen.findByText(/no chats yet/i)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "New chat" }));

    expect(window.location.pathname).toBe("/chats/c9");
    expect(fetch).toHaveBeenCalledWith("/api/chats", expect.objectContaining({ method: "POST" }));
  });

  it("shows why a chat could not start", async () => {
    fakeFetch({
      "GET /api/chats": [],
      "POST /api/chats": () => ({ status: 409, body: { error: "No model provider is set up" } }),
    });
    renderNav();
    await userEvent.click(await screen.findByRole("button", { name: "New chat" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No model provider is set up");
    expect(window.location.pathname).toBe("/");
  });
});
