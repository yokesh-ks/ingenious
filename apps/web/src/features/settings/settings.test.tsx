import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ProviderKeyStatus, RulesSettings, Skill } from "@/protocol";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { isProviderId } from "./providers";
import { findPages, SETTINGS_PAGES, settingsPage } from "./pages";
import { whole } from "./projects";
import { inRange } from "./rules";
import { matchingEngines } from "./tools";

const provider = (fields: Partial<ProviderKeyStatus> = {}): ProviderKeyStatus => ({
  provider: "anthropic",
  name: "Anthropic",
  description: "Claude models.",
  hint: null,
  source: null,
  env_var: "ANTHROPIC_API_KEY",
  custom: false,
  base_url: null,
  default_base_url: "https://api.anthropic.com",
  models: null,
  default_models: [],
  key_valid: null,
  ...fields,
});

const skill = (fields: Partial<Skill> = {}): Skill =>
  ({
    id: "s1",
    name: "release-notes",
    description: "Writes release notes.",
    source: "user",
    path: "/home/me/.agents/skills/release-notes",
    enabled: true,
    project_id: null,
    project: null,
    ...fields,
  }) as Skill;

const rules: RulesSettings = {
  global: { text: "Be brief.", enabled: true, path: "~/.ingenious/AGENTS.md" },
  preferences: { text: "", enabled: true, path: "~/.ingenious/PREFERENCES.md" },
  projects: [],
  memory: { nudges: true, retention_days: 90 },
  impact: { threshold: 5 },
};

describe("settings", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("lists every page once and finds pages by words", () => {
    expect(new Set(SETTINGS_PAGES.map((p) => p.slug)).size).toBe(SETTINGS_PAGES.length);
    expect(settingsPage("appearance")?.coming).toBeUndefined();
    expect(settingsPage("models")?.coming).toBeDefined();
    expect(findPages("mcp").map((p) => p.slug)).toEqual(["mcp"]);
    expect(findPages("").length).toBe(SETTINGS_PAGES.length);
    expect(whole("")).toBe(0);
    expect(whole("12")).toBe(12);
    expect(whole("1.5")).toBe("bad");
    expect(inRange("0", 1, 10)).toBeNull();
    expect(inRange("10", 1, 10)).toBe(10);
    expect(isProviderId("acme-gateway")).toBe(true);
    expect(isProviderId("Acme")).toBe(false);
    expect(
      matchingEngines(
        [
          {
            name: "google",
            shortcut: "go",
            categories: ["general"],
            enabled: true,
            changed: false,
          },
        ],
        "gen",
      ),
    ).toHaveLength(1);
  });

  it("opens the first page and moves between pages from the list", async () => {
    const { router } = renderApp("/settings");
    expect(
      await screen.findByRole("heading", { level: 2, name: "Appearance" }),
    ).toBeInTheDocument();
    expect(router.state.location.pathname).toBe("/settings/appearance");
    const nav = screen.getByRole("navigation", { name: "Settings" });
    await userEvent.type(within(nav).getByRole("searchbox"), "short");
    await userEvent.click(within(nav).getByRole("link", { name: "Shortcuts" }));
    expect(await screen.findByRole("region", { name: "Keyboard shortcuts" })).toBeInTheDocument();
  });

  it("finds a settings page from the command palette", async () => {
    const { router } = renderApp("/settings/appearance");
    await screen.findByRole("heading", { level: 2, name: "Appearance" });
    await userEvent.keyboard("{Control>}k{/Control}");
    await userEvent.type(await screen.findByRole("combobox"), "widgets");
    await userEvent.click(await screen.findByRole("option", { name: "Settings: Widgets" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/widgets"));
  });

  it("saves a provider key in a secret field and tests it", async () => {
    let current = [provider()];
    const { host } = renderApp("/settings/providers", {
      "GET /api/settings/providers": () => current,
      "PUT /api/settings/providers/anthropic/key": () => {
        current = [provider({ source: "settings", hint: "sk-…abcd" })];
        return current[0];
      },
      "POST /api/settings/providers/anthropic/key/test": () => ({ ok: true, message: null }),
    });
    await userEvent.click(await screen.findByRole("button", { name: "Connect Anthropic" }));
    const field = screen.getByLabelText("Anthropic API key");
    expect(field).toHaveAttribute("type", "password");
    await userEvent.type(field, "sk-secret");
    await userEvent.click(screen.getByRole("button", { name: "Connect" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "PUT")?.body).toEqual({ key: "sk-secret" }),
    );
    await userEvent.click(await screen.findByRole("button", { name: "Test key" }));
    expect(await screen.findByText("Anthropic accepted this key.")).toBeInTheDocument();
    expect(screen.queryByText(/sk-secret/)).not.toBeInTheDocument();
  });

  it("turns a skill off", async () => {
    const { host } = renderApp("/settings/skills", {
      "GET /api/skills": () => [skill()],
      "PATCH /api/skills/s1": () => skill({ enabled: false }),
    });
    await userEvent.click(
      await screen.findByRole("switch", { name: "Use the release-notes skill" }),
    );
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "PATCH")?.body).toEqual({ enabled: false }),
    );
  });

  it("saves the global rules and refuses a bad retention", async () => {
    const { host } = renderApp("/settings/rules-memory", {
      "GET /api/settings/rules": () => rules,
      "GET /api/settings/memory/entries": () => [],
      "PUT /api/settings/rules/global": ({ body }) => ({
        ...rules,
        global: { ...rules.global, ...(body as object) },
      }),
    });
    const global = await screen.findByRole("region", { name: "Global rules" });
    await userEvent.type(within(global).getByRole("textbox"), " Use tabs.");
    await userEvent.click(within(global).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.path === "/api/settings/rules/global")?.body).toEqual({
        text: "Be brief. Use tabs.",
        enabled: true,
      }),
    );
    const memory = screen.getByRole("region", { name: "Memory" });
    const days = within(memory).getByRole("textbox", { name: "Keep memory for (days)" });
    await userEvent.clear(days);
    await userEvent.type(days, "0");
    await userEvent.click(within(memory).getByRole("button", { name: "Save" }));
    expect(
      await screen.findByText("Enter a whole number of days from 1 to 3650."),
    ).toBeInTheDocument();
  });

  it("connects GitHub with a token it never shows back", async () => {
    let connected = false;
    const { host } = renderApp("/settings/github", {
      "GET /api/settings/github": () => ({ connected, login: connected ? "yk" : null }),
      "PUT /api/settings/github": () => {
        connected = true;
        return { connected, login: "yk" };
      },
    });
    const token = await screen.findByLabelText("GitHub token");
    expect(token).toHaveAttribute("type", "password");
    await userEvent.type(token, "ghp_x");
    await userEvent.click(screen.getByRole("button", { name: "Connect GitHub" }));
    expect(await screen.findByText(/Connected as @yk/)).toBeInTheDocument();
    expect(host.calls.find((c) => c.method === "PUT")?.body).toEqual({ token: "ghp_x" });
  });

  it("restores an archived session", async () => {
    const session = {
      id: "c1",
      project_id: null,
      kind: "chat",
      folder: null,
      title: "Old chat",
      created_at: 1,
      updated_at: 2,
      running: false,
      model: null,
      approval_mode: "ask",
      work_mode: "build",
      pinned: false,
      archived: true,
    };
    const { host } = renderApp("/settings/archived", {
      "GET /api/repositories": () => [],
      "GET /api/chats": () => [session],
      "PATCH /api/sessions/c1": () => ({ ...session, archived: false }),
    });
    await userEvent.click(await screen.findByRole("button", { name: "Restore" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "PATCH")?.body).toEqual({ archived: false }),
    );
  });

  it("says what a page not built yet will hold", async () => {
    renderApp("/settings/models");
    expect(
      await screen.findByText(
        "This section is planned and not built yet. What it holds will appear here when it is.",
      ),
    ).toBeInTheDocument();
  });
});
