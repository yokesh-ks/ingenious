import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { McpServer } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import McpServersSection from "../../components/McpServersSection";

afterEach(() => vi.unstubAllGlobals());

const docs: McpServer = {
  id: "docs",
  name: "Docs",
  transport: { type: "stdio", command: "npx", args: ["docs-mcp"] },
  secrets: [{ name: "API_TOKEN", hint: "sk-…7890" }],
  state: "ready",
  error: null,
  tools: [{ name: "search", offered_as: "mcp__docs__search", description: "Search the docs" }],
};

const broken: McpServer = {
  id: "tracker",
  name: "Tracker",
  transport: { type: "http", url: "https://mcp.example.com/mcp" },
  secrets: [],
  state: "failed",
  error: "cannot reach the server: connection refused",
  tools: [],
};

describe("McpServersSection", () => {
  it("lists each server with its state, its tools and why one failed", async () => {
    fakeFetch({ "GET /api/settings/mcp-servers": [docs, broken] });
    render(<McpServersSection />);
    const list = await screen.findByRole("list", { name: "MCP servers" });
    const servers = Array.from(list.children) as HTMLElement[];
    expect(servers).toHaveLength(2);
    const [first, second] = servers;
    expect(first).toHaveTextContent("Docs");
    expect(first).toHaveTextContent("Connected");
    expect(first).toHaveTextContent("npx docs-mcp");
    expect(within(first).getByRole("list", { name: "Tools of Docs" })).toHaveTextContent(
      "search — Search the docs",
    );
    expect(second).toHaveTextContent("Failed");
    expect(second).toHaveTextContent("connection refused");
  });

  it("adds a server by its command with a sign-in value", async () => {
    const fetch = fakeFetch({
      "GET /api/settings/mcp-servers": [],
      "POST /api/settings/mcp-servers": () => ({ status: 201, body: docs }),
    });
    render(<McpServersSection />);
    await userEvent.click(await screen.findByRole("button", { name: "Add MCP server" }));
    const form = screen.getByRole("form", { name: "Add an MCP server" });
    await userEvent.type(within(form).getByLabelText("Name"), "Docs");
    await userEvent.type(within(form).getByLabelText("Command"), "npx");
    await userEvent.type(within(form).getByLabelText("Arguments, one a line"), "docs-mcp");
    await userEvent.click(within(form).getByRole("button", { name: "Add sign-in value" }));
    await userEvent.type(within(form).getByLabelText("Sign-in name"), "API_TOKEN");
    await userEvent.type(within(form).getByLabelText("Value of API_TOKEN"), "sk-1234567890");
    await userEvent.click(within(form).getByRole("button", { name: "Add server" }));

    await waitFor(() => expect(screen.getByRole("list", { name: "MCP servers" })).toBeVisible());
    expect(fetch).toHaveBeenCalledWith(
      "/api/settings/mcp-servers",
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({
          name: "Docs",
          transport: { type: "stdio", command: "npx", args: ["docs-mcp"] },
          secrets: [{ name: "API_TOKEN", value: "sk-1234567890" }],
        }),
      }),
    );
  });

  it("keeps a saved sign-in value that is left blank when a server changes", async () => {
    const fetch = fakeFetch({
      "GET /api/settings/mcp-servers": [docs],
      "PUT /api/settings/mcp-servers/docs": { ...docs, name: "Docs v2" },
    });
    render(<McpServersSection />);
    await userEvent.click(await screen.findByRole("button", { name: "Edit" }));
    const form = screen.getByRole("form", { name: "Change Docs" });
    expect(within(form).getByLabelText("Value of API_TOKEN")).toHaveAttribute(
      "placeholder",
      "Saved: sk-…7890",
    );
    const name = within(form).getByLabelText("Name");
    await userEvent.clear(name);
    await userEvent.type(name, "Docs v2");
    await userEvent.click(within(form).getByRole("button", { name: "Save and restart" }));

    expect(await screen.findByText("Docs v2")).toBeInTheDocument();
    expect(fetch).toHaveBeenCalledWith(
      "/api/settings/mcp-servers/docs",
      expect.objectContaining({
        method: "PUT",
        body: JSON.stringify({
          name: "Docs v2",
          transport: docs.transport,
          secrets: [{ name: "API_TOKEN", value: null }],
        }),
      }),
    );
  });

  it("says why a server could not be added", async () => {
    fakeFetch({
      "GET /api/settings/mcp-servers": [],
      "POST /api/settings/mcp-servers": () => ({
        status: 400,
        body: { error: "give the command that starts the server" },
      }),
    });
    render(<McpServersSection />);
    await userEvent.click(await screen.findByRole("button", { name: "Add MCP server" }));
    const form = screen.getByRole("form", { name: "Add an MCP server" });
    await userEvent.type(within(form).getByLabelText("Name"), "x");
    await userEvent.click(within(form).getByRole("button", { name: "Add server" }));
    expect(await within(form).findByRole("alert")).toHaveTextContent("give the command");
  });

  it("reloads every server and shows one that failed beside its earlier connection", async () => {
    const fetch = fakeFetch({
      "GET /api/settings/mcp-servers": [docs, broken],
      "POST /api/settings/extensions/reload": {
        mcp_servers: [
          { ...docs, error: "the server stopped" },
          { ...broken, state: "ready", error: null },
        ],
        plugins: { folder: "/p", plugins: [] },
      },
    });
    render(<McpServersSection />);
    await screen.findByRole("list", { name: "MCP servers" });
    await userEvent.click(screen.getByRole("button", { name: "Reload servers and plugins" }));
    const list = screen.getByRole("list", { name: "MCP servers" });
    await waitFor(() =>
      expect(list).toHaveTextContent(
        "The last restart failed, so the earlier connection stays in use: the server stopped",
      ),
    );
    const [, second] = Array.from(list.children) as HTMLElement[];
    expect(second).toHaveTextContent("Connected");
    expect(fetch).toHaveBeenCalledWith(
      "/api/settings/extensions/reload",
      expect.objectContaining({ method: "POST" }),
    );
  });

  it("asks before removing a server", async () => {
    const fetch = fakeFetch({
      "GET /api/settings/mcp-servers": [docs],
      "DELETE /api/settings/mcp-servers/docs": null,
    });
    render(<McpServersSection />);
    await userEvent.click(await screen.findByRole("button", { name: "Remove the Docs server" }));
    const dialog = await screen.findByRole("alertdialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
    expect(await screen.findByText("No MCP servers yet.")).toBeInTheDocument();
    expect(fetch).toHaveBeenCalledWith(
      "/api/settings/mcp-servers/docs",
      expect.objectContaining({ method: "DELETE" }),
    );
  });
});
