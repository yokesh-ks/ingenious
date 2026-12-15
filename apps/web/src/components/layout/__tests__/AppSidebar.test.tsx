import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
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

function renderSidebar() {
  return render(
    <SidebarProvider>
      <AppSidebar />
    </SidebarProvider>,
  );
}

describe("AppSidebar", () => {
  it("shows the Work title, its collapse toggle and the projects", async () => {
    fakeFetch({ "GET /api/projects": [] });
    renderSidebar();
    expect(screen.getByRole("heading", { name: "Work" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /collapse sidebar/i })).toBeInTheDocument();
    expect(await screen.findByText(/no projects yet/i)).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Code" })).toHaveAttribute("aria-checked", "true");
  });

  it("switches between the projects and the Chat list", async () => {
    fakeFetch({ "GET /api/projects": [], "GET /api/chats": [] });
    renderSidebar();

    await userEvent.click(screen.getByRole("radio", { name: "Chat" }));
    expect(await screen.findByText(/no chats yet/i)).toBeInTheDocument();
    expect(screen.queryByText("Projects")).not.toBeInTheDocument();

    await userEvent.click(screen.getByRole("radio", { name: "Code" }));
    expect(await screen.findByText(/no projects yet/i)).toBeInTheDocument();
  });

  it("remembers the choice", async () => {
    fakeFetch({ "GET /api/projects": [], "GET /api/chats": [] });
    const first = renderSidebar();
    await userEvent.click(screen.getByRole("radio", { name: "Chat" }));
    first.unmount();

    renderSidebar();
    expect(screen.getByRole("radio", { name: "Chat" })).toHaveAttribute("aria-checked", "true");
    expect(await screen.findByText(/no chats yet/i)).toBeInTheDocument();
  });

  it("falls back to Code when storage cannot be read", async () => {
    fakeFetch({ "GET /api/projects": [] });
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("denied");
    });
    renderSidebar();
    expect(screen.getByRole("radio", { name: "Code" })).toHaveAttribute("aria-checked", "true");
    vi.restoreAllMocks();
  });
});
