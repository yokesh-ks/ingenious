import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { ruleText } from "../scheduled/rule";

const bot = {
  id: "b1",
  name: "Scout",
  persona: "Finds things",
  model: null,
  folder: "/bots/scout",
  approval_mode: "ask",
  engine: "ingenious",
  connected_apps: ["github"],
  state: "idle",
  session_id: null,
  created_at: 1,
  updated_at: 1,
  computer: "container",
  computer_image: null,
};

const base = {
  "GET /api/bots": () => [bot],
  "GET /api/bots/engines": () => [{ id: "ingenious", name: "Ingenious", available: true }],
  "GET /api/bots/computers": () => ({
    docker_available: true,
    default_image: "ubuntu",
    idle_minutes: 10,
  }),
  "GET /api/models": () => ({ providers: [], default: null }),
};

describe("bots", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("describes schedule rules", () => {
    expect(ruleText({ kind: "every", seconds: 7200 })).toBe("Every 2 hours");
    expect(ruleText({ kind: "weekly", weekday: 1, hour: 9, minute: 0 })).toMatch(
      /^Every Monday at 9:00/,
    );
  });

  it("creates a bot from the roster", async () => {
    const { host } = renderApp("/bots", {
      ...base,
      "POST /api/bots": ({ body }) => ({ ...bot, id: "b2", ...(body as object) }),
    });
    expect(await screen.findByRole("link", { name: "Scout" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "New bot" }));
    const form = screen.getByRole("form", { name: "New bot" });
    await userEvent.type(within(form).getByRole("textbox", { name: "Name" }), "Helper");
    await userEvent.type(within(form).getByRole("textbox", { name: "Persona" }), "Kind and brief");
    await userEvent.click(within(form).getByRole("button", { name: "New bot" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.method === "POST" && c.path === "/api/bots")?.body,
      ).toMatchObject({
        name: "Helper",
        persona: "Kind and brief",
        computer: "container",
        host_ok: false,
      }),
    );
  });

  it("needs the host warning ticked before a bot runs on this computer", async () => {
    renderApp("/bots", base);
    await userEvent.click(await screen.findByRole("button", { name: "New bot" }));
    const form = screen.getByRole("form", { name: "New bot" });
    await userEvent.type(within(form).getByRole("textbox", { name: "Name" }), "Local");
    await userEvent.click(within(form).getByRole("radio", { name: "This computer" }));
    const save = within(form).getByRole("button", { name: "New bot" });
    expect(save).toBeDisabled();
    await userEvent.click(
      within(form).getByRole("checkbox", { name: "I understand, let this bot use this computer" }),
    );
    expect(save).toBeEnabled();
  });

  it("opens the bot's chat and its audit log", async () => {
    const { host } = renderApp("/bots/b1", {
      ...base,
      "POST /api/bots/b1/chat": () => ({ id: "s9", title: "Scout", kind: "chat" }),
      "GET /api/sessions/s9": () => ({
        id: "s9",
        title: "Chat with Scout",
        kind: "chat",
        running: false,
      }),
      "GET /api/sessions/s9/events": () => [],
      "GET /api/bots/b1/audit": () => [
        {
          id: 3,
          session_id: "s9",
          actor: "bot",
          action: "tool_call",
          target: "bash",
          detail: "ls -la",
          at: Date.now(),
        },
        {
          id: 2,
          session_id: null,
          actor: "bot",
          action: "message_sent",
          target: "telegram",
          detail: "hi",
          at: Date.now(),
        },
      ],
    });
    expect(await screen.findByRole("heading", { name: "Chat with Scout" })).toBeInTheDocument();
    expect(host.calls.some((c) => c.method === "POST" && c.path === "/api/bots/b1/chat")).toBe(
      true,
    );
    await userEvent.click(screen.getByRole("tab", { name: "Audit log" }));
    const table = await screen.findByRole("table");
    expect(await within(table).findByText("Used a tool")).toBeInTheDocument();
    expect(within(table).getByText("Sent a message")).toBeInTheDocument();
  });

  it("adds a routine and pauses it", async () => {
    const routine = {
      id: "r1",
      name: "Morning",
      prompt: "Summarise",
      rule: { kind: "daily", hour: 9, minute: 0 },
      paused: false,
    };
    const { host } = renderApp("/bots/b1", {
      ...base,
      "POST /api/bots/b1/chat": () => ({ id: "s9" }),
      "GET /api/sessions/s9": () => ({ id: "s9", title: "Chat", kind: "chat", running: false }),
      "GET /api/sessions/s9/events": () => [],
      "GET /api/bots/b1/routines": () => [routine],
      "POST /api/bots/b1/routines": ({ body }) => ({ ...routine, id: "r2", ...(body as object) }),
      "POST /api/schedules/r1/pause": () => ({ ...routine, paused: true }),
    });
    await userEvent.click(await screen.findByRole("tab", { name: "Routines" }));
    const form = await screen.findByRole("form", { name: "New routine" });
    await userEvent.type(within(form).getByRole("textbox", { name: "Name" }), "Evening");
    await userEvent.type(within(form).getByRole("textbox", { name: "Prompt" }), "Wrap up");
    await userEvent.click(within(form).getByRole("button", { name: "New routine" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.path === "/api/bots/b1/routines" && c.method === "POST")?.body,
      ).toEqual({
        name: "Evening",
        prompt: "Wrap up",
        rule: { kind: "daily", hour: 9, minute: 0 },
      }),
    );
    await userEvent.click(screen.getByRole("button", { name: "Pause" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/schedules/r1/pause")).toBe(true),
    );
  });

  it("edits channels and messages one", async () => {
    const channel = {
      id: "c1",
      name: "Work",
      instructions: "",
      folder: "",
      roster: ["b1"],
      rules: [],
      default_bot: null,
      answering: null,
      auto: false,
      turn_limit: 6,
      created_at: 1,
      updated_at: 1,
    };
    const { host } = renderApp("/bot-channels/c1", {
      ...base,
      "GET /api/bot-channels": () => [channel],
      "GET /api/bot-channels/c1/messages": () => [
        {
          id: 1,
          author: "bot",
          bot_id: "b1",
          bot_name: "Scout",
          text: "Ready when you are",
          session_id: null,
          created_at: Date.now(),
        },
      ],
      "POST /api/bot-channels/c1/messages": () => ({ id: 2 }),
    });
    expect(await screen.findByText("Ready when you are")).toBeInTheDocument();
    await userEvent.type(
      screen.getByRole("textbox", { name: "Message the channel, or @mention a bot" }),
      "Plan the week",
    );
    await userEvent.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.path === "/api/bot-channels/c1/messages" && c.method === "POST")
          ?.body,
      ).toEqual({ text: "Plan the week" }),
    );
  });

  it("adds an email gateway with its settings", async () => {
    const { host } = renderApp("/bot-gateways", {
      ...base,
      "GET /api/gateways": () => [],
      "POST /api/gateways": ({ body }) => ({ id: "g1", ...(body as object) }),
    });
    await userEvent.click(await screen.findByRole("button", { name: "Add gateway" }));
    const form = screen.getByRole("form", { name: "Add gateway" });
    await userEvent.click(within(form).getByRole("combobox", { name: "Messaging app" }));
    await userEvent.click(await screen.findByRole("option", { name: "Email" }));
    await userEvent.type(within(form).getByRole("textbox", { name: "Name" }), "Support");
    await userEvent.click(within(form).getByRole("combobox", { name: "Bot that answers" }));
    await userEvent.click(await screen.findByRole("option", { name: "Scout" }));
    await userEvent.type(
      within(form).getByRole("textbox", { name: "Email address" }),
      "help@example.com",
    );
    await userEvent.type(
      within(form).getByRole("textbox", { name: "IMAP server" }),
      "imap.example.com",
    );
    await userEvent.type(
      within(form).getByRole("textbox", { name: "SMTP server" }),
      "smtp.example.com",
    );
    await userEvent.type(within(form).getByLabelText("Password"), "app-pass");
    await userEvent.click(within(form).getByRole("button", { name: "Add gateway" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.path === "/api/gateways" && c.method === "POST")?.body,
      ).toMatchObject({
        platform: "email",
        name: "Support",
        bot_id: "b1",
        token: "app-pass",
        settings: {
          address: "help@example.com",
          imap_host: "imap.example.com",
          smtp_host: "smtp.example.com",
        },
      }),
    );
  });
});
