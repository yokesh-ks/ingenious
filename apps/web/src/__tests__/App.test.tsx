import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setLocale } from "@/i18n";
import { fakeFetch } from "@/test/fake-fetch";
import { FakeSocket } from "@/test/fake-socket";
import App from "../App";

beforeEach(() => {
  FakeSocket.reset();
  vi.stubGlobal("WebSocket", FakeSocket);
});
afterEach(() => {
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
  setLocale("en");
  localStorage.clear();
});

describe("App", () => {
  it("shows the empty placeholder at / with the sidebar's project list", async () => {
    fakeFetch({
      "GET /api/projects": [{ id: "p1", name: "ingenious", path: "/f" }],
      // Set up already, so no first-run guide.
      "GET /api/prerequisites": [{ kind: "git", ok: true, detail: "git version 2.43.0" }],
      "GET /api/settings/providers": [
        { provider: "anthropic", name: "Anthropic", source: "settings" },
      ],
    });
    render(<App />);
    expect(await screen.findByText(/select a project or open a folder/i)).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "ingenious" })).toBeInTheDocument();
  });

  it("shows a project's session breadcrumb at /projects/:id/sessions/:sid", async () => {
    window.history.replaceState(null, "", "/projects/p1/sessions/s1");
    fakeFetch({
      "GET /api/projects": [],
      "GET /api/projects/p1": {
        id: "p1",
        name: "ingenious",
        path: "/f",
        last_opened_at: 1,
        missing: false,
      },
      "GET /api/projects/p1/sessions": [
        {
          id: "s1",
          project_id: "p1",
          title: "Fix it",
          created_at: 1,
          updated_at: 1,
          running: false,
        },
      ],
    });
    render(<App />);
    const breadcrumb = await screen.findByRole("navigation", { name: /breadcrumb/i });
    expect(await within(breadcrumb).findByText("Fix it")).toBeInTheDocument();
    expect(within(breadcrumb).queryByText("ingenious")).not.toBeInTheDocument();
  });

  it("shows a chat with its title at /chats/:sid, in the Chat section", async () => {
    window.history.replaceState(null, "", "/chats/c1");
    fakeFetch({
      "GET /api/projects": [],
      "GET /api/chats": [
        {
          id: "c1",
          project_id: null,
          kind: "chat",
          title: "Plan the trip",
          created_at: 1,
          updated_at: 1,
          running: false,
          pinned: false,
          archived: false,
        },
      ],
    });
    render(<App />);
    const breadcrumb = await screen.findByRole("navigation", { name: /breadcrumb/i });
    expect(await within(breadcrumb).findByText("Plan the trip")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Chat" })).toBeInTheDocument();
    expect(await screen.findByPlaceholderText(/ask ingenious/i)).toBeInTheDocument();
  });

  it("shows not found for other paths", async () => {
    window.history.replaceState(null, "", "/nowhere");
    fakeFetch({ "GET /api/projects": [] });
    render(<App />);
    expect(await screen.findByText(/page not found/i)).toBeInTheDocument();
  });

  it.each([
    ["/bots", "Bots"],
    ["/artifacts", "Artifacts"],
    ["/reviewer", "Reviewer"],
    ["/security", "Security"],
    ["/usage", "Usage"],
  ])("shows a coming soon page without the project sidebar at %s", async (path, title) => {
    window.history.replaceState(null, "", path);
    fakeFetch({ "GET /api/projects": [] });
    render(<App />);
    expect(await screen.findByRole("heading", { name: title })).toBeInTheDocument();
    expect(screen.getByText(/coming soon/i)).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Work" })).not.toBeInTheDocument();
  });

  it("opens the schedules page, not a placeholder, at /scheduled", async () => {
    window.history.replaceState(null, "", "/scheduled");
    fakeFetch({
      "GET /api/projects": [],
      "GET /api/schedules": [],
      "GET /api/models": { providers: [], default: null },
    });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Scheduled" })).toBeInTheDocument();
    expect(await screen.findByText(/no schedules yet/i)).toBeInTheDocument();
    expect(screen.queryByText(/coming soon/i)).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Work" })).not.toBeInTheDocument();
  });

  it("shows the project sidebar in the Work section", async () => {
    fakeFetch({ "GET /api/projects": [] });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Work" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Work" })).toHaveAttribute("href", "/work");
  });

  it.each(["/", "/work"])("opens the Work home at %s", async (path) => {
    window.history.replaceState(null, "", path);
    fakeFetch({ "GET /api/projects": [] });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Work" })).toBeInTheDocument();
    const rail = screen.getByRole("navigation", { name: "Sections" });
    expect(within(rail).getByRole("link", { name: "Work" })).toHaveAttribute(
      "aria-current",
      "page",
    );
  });

  it("shows the Chat list at /chat", async () => {
    window.history.replaceState(null, "", "/chat");
    fakeFetch({ "GET /api/projects": [], "GET /api/chats": [] });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Chat" })).toBeInTheDocument();
    expect(await screen.findByText(/no chats yet/i)).toBeInTheDocument();
    expect(screen.getByText(/select a chat or start a new one/i)).toBeInTheDocument();
    const rail = screen.getByRole("navigation", { name: "Sections" });
    expect(within(rail).getByRole("link", { name: "Chat" })).toHaveAttribute(
      "aria-current",
      "page",
    );
  });

  it("toggles the sidebar with Cmd+B, except while typing in a text field", async () => {
    fakeFetch({ "GET /api/projects": [] });
    const { container } = render(
      <>
        <textarea aria-label="Composer" />
        <App />
      </>,
    );
    await screen.findByRole("heading", { name: "Work" });
    const collapsed = () =>
      container.querySelector('[data-slot="sidebar"][data-state="collapsed"]');

    fireEvent.keyDown(screen.getByRole("textbox", { name: "Composer" }), {
      key: "b",
      metaKey: true,
    });
    expect(collapsed()).toBeNull();

    fireEvent.keyDown(document.body, { key: "b", metaKey: true });
    await waitFor(() => expect(collapsed()).not.toBeNull());
  });

  it("links to Settings from the rail and shows it at /settings", async () => {
    fakeFetch({ "GET /api/projects": [], "GET /api/settings/providers": [] });
    render(<App />);
    const link = await screen.findByRole("link", { name: /settings/i });
    expect(link).toHaveAttribute("href", "/settings");
    window.history.replaceState(null, "", "/settings");
    window.dispatchEvent(new PopStateEvent("popstate"));
    expect(await screen.findByRole("heading", { name: /^settings$/i })).toBeInTheDocument();
    // It opens on the first page, in place of /settings in the history.
    expect(await screen.findByRole("heading", { name: "Appearance" })).toBeInTheDocument();
    expect(window.location.pathname).toBe("/settings/appearance");
  });

  it("switches the whole UI's language from Settings, and back", async () => {
    fakeFetch({ "GET /api/projects": [], "GET /api/settings/providers": [] });
    window.history.replaceState(null, "", "/settings/appearance");
    render(<App />);
    await userEvent.selectOptions(
      await screen.findByRole("combobox", { name: "Language" }),
      "Español",
    );

    expect(await screen.findByRole("heading", { name: "Apariencia" })).toBeInTheDocument();
    const nav = screen.getByRole("navigation", { name: "Configuración" });
    expect(within(nav).getByRole("link", { name: "Notificaciones" })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Oscuro" })).toBeInTheDocument();
    expect(localStorage.getItem("ingenious-language")).toBe("es");

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Idioma" }), "English");
    expect(await screen.findByRole("heading", { name: "Appearance" })).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Settings" })).toBeInTheDocument();
  });

  it("gives Settings its own sidebar, one URL per page", async () => {
    fakeFetch({ "GET /api/projects": [], "GET /api/settings/providers": [] });
    window.history.replaceState(null, "", "/settings/appearance");
    render(<App />);
    const nav = await screen.findByRole("navigation", { name: "Settings" });
    expect(
      within(nav)
        .getAllByRole("link")
        .map((link) => [link.textContent, link.getAttribute("href")]),
    ).toEqual([
      ["Appearance", "/settings/appearance"],
      ["Notifications", "/settings/notifications"],
      ["Providers", "/settings/providers"],
      ["Session defaults", "/settings/defaults"],
      ["Shortcuts", "/settings/shortcuts"],
      ["Projects", "/settings/projects"],
      ["Skills", "/settings/skills"],
      ["MCP servers", "/settings/mcp"],
      ["Plugins", "/settings/plugins"],
      ["GitHub", "/settings/github"],
      ["Archived Sessions", "/settings/archived"],
      ["Server", "/settings/server"],
    ]);
    expect(within(nav).getByRole("link", { name: "Appearance" })).toHaveAttribute(
      "aria-current",
      "page",
    );
    expect(
      screen.queryByRole("button", { name: "Select Project Directory" }),
    ).not.toBeInTheDocument();

    await userEvent.click(within(nav).getByRole("link", { name: "Providers" }));

    expect(window.location.pathname).toBe("/settings/providers");
    expect(screen.queryByRole("heading", { name: "Providers" })).not.toBeInTheDocument();
    expect(within(nav).getByRole("link", { name: "Providers" })).toHaveAttribute(
      "aria-current",
      "page",
    );
    // The rail still shows Settings as the current section.
    expect(document.querySelector('a[href="/settings"]')).toHaveAttribute("aria-current", "page");
  });

  it("opens the Server page with no session or provider set up", async () => {
    fakeFetch({
      "GET /api/projects": [],
      "GET /api/server": { version: "0.4.2", data_dir: "/data/ingenious" },
    });
    window.history.replaceState(null, "", "/settings/server");
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Server" })).toBeInTheDocument();
    expect(await screen.findByText("/data/ingenious")).toBeInTheDocument();
  });

  it("does not treat an unknown settings path as a page", async () => {
    fakeFetch({ "GET /api/projects": [] });
    window.history.replaceState(null, "", "/settings/nope");
    render(<App />);
    expect(await screen.findByText(/page not found/i)).toBeInTheDocument();
  });
});
