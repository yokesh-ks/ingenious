import { render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SidebarProvider } from "@/components/ui/sidebar";
import { fakeFetch } from "@/test/fake-fetch";
import { FakeSocket } from "@/test/fake-socket";
import AppSidebar from "../AppSidebar";

beforeEach(() => {
  window.history.replaceState(null, "", "/");
  localStorage.clear();
  FakeSocket.reset();
  vi.stubGlobal("WebSocket", FakeSocket);
});
afterEach(() => {
  vi.unstubAllGlobals();
  localStorage.clear();
});

function renderSidebar(feature: "work" | "chat") {
  return render(
    <SidebarProvider>
      <AppSidebar feature={feature} />
    </SidebarProvider>,
  );
}

describe("AppSidebar", () => {
  it("shows the Work title, its collapse toggle and the projects", async () => {
    fakeFetch({ "GET /api/projects": [] });
    renderSidebar("work");
    expect(screen.getByRole("heading", { name: "Work" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /collapse sidebar/i })).toBeInTheDocument();
    expect(await screen.findByText(/no projects yet/i)).toBeInTheDocument();
    expect(screen.queryByRole("radio")).not.toBeInTheDocument();
  });

  it("shows the Chat title and the Chat list for the Chat feature", async () => {
    fakeFetch({ "GET /api/projects": [], "GET /api/chats": [] });
    renderSidebar("chat");
    expect(screen.getByRole("heading", { name: "Chat" })).toBeInTheDocument();
    expect(await screen.findByText(/no chats yet/i)).toBeInTheDocument();
    expect(screen.queryByText("Projects")).not.toBeInTheDocument();
  });
});
