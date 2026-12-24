import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { DeviceInfo, McpServer } from "@/protocol";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { appPath } from "./apps";
import { logPath, sizeText } from "./data";
import { mcpRequest, permissionText } from "./extensions";
import { platformLabel } from "./remote";

const server = (fields: Partial<McpServer> = {}): McpServer => ({
  id: "m1",
  name: "Docs",
  transport: { type: "http", url: "https://mcp.example.com/mcp" },
  secrets: [{ name: "Authorization", hint: "…abcd" }],
  state: "ready",
  error: null,
  tools: [{ name: "search", offered_as: "docs_search", description: "Search the docs." }],
  ...fields,
});

const device = (fields: Partial<DeviceInfo> = {}): DeviceInfo => ({
  id: "d1",
  name: "Phone",
  platform: "ios",
  created_at: 1 as unknown as bigint,
  last_seen: null,
  revoked_at: null,
  capabilities: ["chat"],
  policy: "ask_for_changes",
  ...fields,
});

describe("settings, part two", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("builds requests, addresses and labels", () => {
    expect(
      mcpRequest(" Docs ", true, "npx", "-y\n pkg \n", "", [
        { name: "TOKEN", value: "" },
        { name: " ", value: "x" },
      ]),
    ).toEqual({
      name: "Docs",
      transport: { type: "stdio", command: "npx", args: ["-y", "pkg"] },
      secrets: [{ name: "TOKEN", value: null }],
    });
    expect(logPath("", "", "")).toBe("/api/logs?limit=300");
    expect(logPath("WARN", "services::agent", "rate limit")).toBe(
      "/api/logs?limit=300&level=WARN&module=services%3A%3Aagent&q=rate%20limit",
    );
    expect(appPath("github", "key")).toBe("/api/connectors/github/key");
    expect(appPath("google-calendar")).toBe("/api/connectors/google-calendar");
    expect(sizeText(2048)).toBe("2.0 KB");
    expect(permissionText("fs.write")).toBe("Change your files");
    expect(platformLabel("toaster")).toBe("Other device");
  });

  it("adds an MCP server with a secret it never shows back, and removes one", async () => {
    let servers = [server()];
    const { host } = renderApp("/settings/mcp", {
      "GET /api/settings/mcp-servers": () => servers,
      "POST /api/settings/mcp-servers": ({ body }) => {
        const added = server({ id: "m2", name: (body as { name: string }).name, secrets: [] });
        servers = [...servers, added];
        return added;
      },
      "DELETE /api/settings/mcp-servers/m1": () => {
        servers = servers.filter((s) => s.id !== "m1");
      },
    });
    expect(await screen.findByText("docs_search")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Add MCP server" }));
    const form = screen.getByRole("form", { name: "Add an MCP server" });
    await userEvent.type(within(form).getByLabelText("Name"), "Tracker");
    await userEvent.type(within(form).getByLabelText("Command"), "npx");
    await userEvent.click(within(form).getByRole("button", { name: "Add sign-in value" }));
    await userEvent.type(within(form).getByRole("textbox", { name: "Sign-in name" }), "API_TOKEN");
    const value = within(form).getByLabelText("Value of API_TOKEN");
    expect(value).toHaveAttribute("type", "password");
    await userEvent.type(value, "s3cret");
    await userEvent.click(within(form).getByRole("button", { name: "Add server" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.method === "POST" && c.path === "/api/settings/mcp-servers")?.body,
      ).toEqual({
        name: "Tracker",
        transport: { type: "stdio", command: "npx", args: [] },
        secrets: [{ name: "API_TOKEN", value: "s3cret" }],
      }),
    );
    expect(screen.queryByText("s3cret")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Remove the Docs server" }));
    await userEvent.click(await screen.findByRole("button", { name: "Remove" }));
    await waitFor(() => expect(host.calls.some((c) => c.method === "DELETE")).toBe(true));
  });

  it("reloads servers and plugins", async () => {
    const { host } = renderApp("/settings/plugins", {
      "GET /api/settings/plugins": () => ({ folder: "/home/me/.ingenious/plugins", plugins: [] }),
      "GET /api/plugins/catalogue": () => ({ registry: null, problem: null, plugins: [] }),
      "POST /api/settings/extensions/reload": () => ({
        mcp_servers: [],
        plugins: { folder: "/p", plugins: [] },
      }),
    });
    await userEvent.click(
      await screen.findByRole("button", { name: "Reload servers and plugins" }),
    );
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/settings/extensions/reload")).toBe(true),
    );
  });

  it("shows paired devices and changes what one may do", async () => {
    let current = device();
    const { host } = renderApp("/settings/remote-control", {
      "GET /api/remote-control": () => ({ devices: [current], pending: [], audit: [], active: 0 }),
      "PUT /api/devices/d1/access": ({ body }) => {
        current = { ...current, ...(body as object) };
        return current;
      },
    });
    const terminal = await screen.findByRole("checkbox", { name: "Terminal for Phone" });
    expect(screen.getByRole("checkbox", { name: "Chat for Phone" })).toBeChecked();
    await userEvent.click(terminal);
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "PUT")?.body).toEqual({
        capabilities: ["chat", "terminal"],
        policy: "ask_for_changes",
      }),
    );
  });

  it("lists paired devices with their platform", async () => {
    renderApp("/settings/pairing", {
      "GET /api/pairing": () => ({
        link: "ingenious://pair?code=x",
        expires_at: Date.now() + 600_000,
        network: "loopback",
        addresses: [],
        devices: 1,
      }),
      "GET /api/devices": () => ({ devices: [device()] }),
    });
    expect(await screen.findByText("Phone")).toBeInTheDocument();
    expect(screen.getByText("iPhone or iPad")).toBeInTheDocument();
  });

  it("starts a backup and an export", async () => {
    const { host } = renderApp("/settings/backup-export", {
      "GET /api/settings/backup": () => ({
        settings: {
          folder: "/backups",
          schedule: "off",
          keep: 5,
          has_passphrase: true,
          s3: {
            enabled: false,
            endpoint: "",
            region: "",
            bucket: "",
            prefix: "",
            path_style: false,
            has_keys: false,
          },
        },
        last_at: null,
        last_error: null,
        running: false,
        files: [],
        remote: [],
        remote_error: null,
        pending: null,
      }),
      "POST /api/settings/backup/run": () => ({
        name: "b.ing",
        path: "/backups/b.ing",
        size: 10n,
        modified: 1n,
      }),
      "GET /api/settings/export": () => ({ files: [] }),
      "POST /api/settings/export": () => ({
        file: { name: "e.zip", path: "/e.zip", size: 10, created_at: 1 },
        counts: { chats: 3, projects: 1, settings: 1, secrets_redacted: 0 },
      }),
    });
    await userEvent.click(await screen.findByRole("button", { name: "Back up now" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.path === "/api/settings/backup/run")?.body).toEqual({
        passphrase: null,
      }),
    );
    await userEvent.click(screen.getByRole("button", { name: "Export now" }));
    expect(await screen.findByText(/Exported 3 chats/)).toBeInTheDocument();
  });

  it("shows host details and filters the log", async () => {
    const { host } = renderApp("/settings/diagnostics", {
      "GET /api/server": () => ({ version: "2.0.1", data_dir: "/home/me/.ingenious" }),
      "GET /api/logs": () => ({
        entries: [
          {
            ts: "2026-12-24T10:00:00Z",
            level: "WARN",
            target: "services::agent",
            message: "rate limited",
            fields: {},
          },
        ],
        modules: ["services"],
        dir: "/logs",
        truncated: false,
      }),
    });
    expect(await screen.findByText("2.0.1")).toBeInTheDocument();
    expect(await screen.findByText("rate limited")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Message contains"), "rate");
    await userEvent.click(screen.getByRole("button", { name: "Filter" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/logs" && c.method === "GET")).toBe(true),
    );
  });
});
