import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "@/api/client";
import type { FoundSession } from "@/api/types";
import { setLocale } from "@/i18n";
import Composer from "../../components/Composer";

function setup(props: Partial<Parameters<typeof Composer>[0]> = {}) {
  const onSend = vi.fn(() => true);
  render(<Composer onSend={onSend} {...props} />);
  return {
    onSend: (props.onSend as typeof onSend | undefined) ?? onSend,
    input: screen.getByPlaceholderText(/ask ingenious/i),
    button: screen.getByRole("button", { name: /send message/i }),
  };
}

describe("Composer", () => {
  afterEach(() => setLocale("en"));

  it("speaks the language chosen in Settings", () => {
    setLocale("es");
    render(<Composer onSend={vi.fn(() => true)} />);
    expect(screen.getByPlaceholderText("Pide a Ingenious que haga algo…")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Enviar mensaje" })).toBeInTheDocument();
  });

  it("disables the send button until there is text", async () => {
    const { input, button } = setup();
    expect(button).toBeDisabled();
    await userEvent.type(input, "   ");
    expect(button).toBeDisabled();
    await userEvent.type(input, "x");
    expect(button).toBeEnabled();
  });

  it("sends the trimmed text on Enter and clears the box", async () => {
    const { input, onSend } = setup();
    await userEvent.type(input, "  fix the bug  {Enter}");
    expect(onSend).toHaveBeenCalledWith("fix the bug");
    expect(input).toHaveValue("");
  });

  it("inserts a newline on Shift+Enter instead of sending", async () => {
    const { input, onSend } = setup();
    await userEvent.type(input, "a{Shift>}{Enter}{/Shift}b");
    expect(onSend).not.toHaveBeenCalled();
    expect(input).toHaveValue("a\nb");
  });

  it("sends when the button is clicked", async () => {
    const { input, button, onSend } = setup();
    await userEvent.type(input, "go");
    await userEvent.click(button);
    expect(onSend).toHaveBeenCalledWith("go");
  });

  it("keeps the text when sending fails", async () => {
    const onSend = vi.fn(() => false);
    const { input } = setup({ onSend });
    await userEvent.type(input, "keep me{Enter}");
    expect(input).toHaveValue("keep me");
  });

  it("sends a steering message while a turn is running", async () => {
    const { input, onSend } = setup({ busy: true, onStop: vi.fn() });
    await userEvent.type(input, "use tests instead{Enter}");
    expect(onSend).toHaveBeenCalledWith("use tests instead");
    expect(input).toHaveValue("");
  });

  it("shows a Stop button while a turn is running", async () => {
    const onStop = vi.fn();
    setup({ busy: true, onStop });
    await userEvent.click(screen.getByRole("button", { name: /stop/i }));
    expect(onStop).toHaveBeenCalledOnce();
  });

  it("hides the Stop button when idle", () => {
    setup({ onStop: vi.fn() });
    expect(screen.queryByRole("button", { name: /stop/i })).not.toBeInTheDocument();
  });

  describe("slash commands", () => {
    it("lists /init when the text starts with a slash", async () => {
      const { input } = setup();
      await userEvent.type(input, "/");
      const menu = screen.getByRole("listbox", { name: /slash commands/i });
      expect(menu).toBeInTheDocument();
      expect(screen.getByRole("option", { name: /\/init/i })).toHaveTextContent(/agents\.md/i);
    });

    it("offers /review for /re and runs it without sending other text", async () => {
      const { input, onSend } = setup();
      await userEvent.type(input, "/re");
      expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([
        expect.stringMatching(/^\/review/),
      ]);
      await userEvent.type(input, "{Enter}");
      expect(onSend).toHaveBeenCalledExactlyOnceWith("/review");
    });

    it("dims /review outside a git repository", async () => {
      const { input, onSend } = setup({ gitRepository: false });
      await userEvent.type(input, "/re");
      const review = screen.getByRole("option", { name: /\/review/i });
      expect(review).toHaveAttribute("aria-disabled", "true");
      expect(review).toHaveTextContent(/needs a git repository/i);
      await userEvent.type(input, "{Enter}");
      expect(onSend).not.toHaveBeenCalled();
    });

    it("shows no menu for ordinary text or an unknown command", async () => {
      const { input } = setup();
      await userEvent.type(input, "hello /");
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
      await userEvent.clear(input);
      await userEvent.type(input, "/xyz");
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    });

    it("completes a partial command on Tab", async () => {
      const { input, onSend } = setup();
      await userEvent.type(input, "/in{Tab}");
      expect(input).toHaveValue("/init");
      expect(onSend).not.toHaveBeenCalled();
    });

    it("runs the chosen command on Enter, sending only the command", async () => {
      const { input, onSend } = setup();
      await userEvent.type(input, "/i{Enter}");
      expect(onSend).toHaveBeenCalledExactlyOnceWith("/init");
      expect(input).toHaveValue("");
    });

    it("sends a complete command on Enter", async () => {
      const { input, onSend } = setup();
      await userEvent.type(input, "/init{Enter}");
      expect(onSend).toHaveBeenCalledWith("/init");
      expect(input).toHaveValue("");
    });

    it("runs the command when its option is clicked", async () => {
      const { input, onSend } = setup();
      await userEvent.type(input, "/");
      await userEvent.click(screen.getByRole("option", { name: /\/init/i }));
      expect(onSend).toHaveBeenCalledExactlyOnceWith("/init");
      expect(input).toHaveValue("");
    });

    it("dims a command that does not apply while a turn runs", async () => {
      const { input, onSend } = setup({ busy: true, onStop: vi.fn() });
      await userEvent.type(input, "/");
      const init = screen.getByRole("option", { name: /\/init/i });
      expect(init).toHaveAttribute("aria-disabled", "true");
      expect(init).toHaveTextContent(/turn is running/i);
      await userEvent.click(init);
      await userEvent.type(input, "{Enter}");
      expect(onSend).not.toHaveBeenCalled();
      expect(input).toHaveValue("/");
    });

    it("does not send a command that does not apply, even typed in full", async () => {
      const { input, button, onSend } = setup({ busy: true, onStop: vi.fn() });
      await userEvent.type(input, "/init focus on tests");
      await userEvent.click(button);
      expect(onSend).not.toHaveBeenCalled();
      expect(screen.getByRole("status")).toHaveTextContent(/\/init: not while a turn is running/i);
      expect(input).toHaveValue("/init focus on tests");
    });

    it("hides the menu on Escape and keeps the text", async () => {
      const { input, onSend } = setup();
      await userEvent.type(input, "/in{Escape}");
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
      expect(input).toHaveValue("/in");
      await userEvent.type(input, "{Enter}");
      expect(onSend).toHaveBeenCalledWith("/in");
    });

    it("hides the menu once the command has arguments", async () => {
      const { input } = setup();
      await userEvent.type(input, "/init focus");
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    });
  });

  describe("/model", () => {
    it("is dimmed when the model cannot be chosen from here", async () => {
      const { input, onSend } = setup();
      await userEvent.type(input, "/");
      const model = screen.getByRole("option", { name: /\/model/i });
      expect(model).toHaveAttribute("aria-disabled", "true");
      await userEvent.click(model);
      expect(onSend).not.toHaveBeenCalled();
    });

    it("is listed with the other commands", async () => {
      const { input } = setup({ onModelCommand: vi.fn(() => true) });
      await userEvent.type(input, "/");
      expect(screen.getByRole("option", { name: /\/model/i })).toBeInTheDocument();
    });

    it("can be picked with the arrow keys", async () => {
      const onModelCommand = vi.fn(() => true);
      const { input, onSend } = setup({ onModelCommand });
      await userEvent.type(input, "/{ArrowDown}{ArrowDown}{ArrowDown}");
      expect(screen.getByRole("option", { name: /\/model/i })).toHaveAttribute(
        "aria-selected",
        "true",
      );
      await userEvent.type(input, "{Enter}");
      expect(onModelCommand).toHaveBeenCalledOnce();
      expect(onSend).not.toHaveBeenCalled();
    });

    it("wraps around the list with the arrow keys", async () => {
      const { input } = setup({ onModelCommand: vi.fn(() => true) });
      await userEvent.type(input, "/{ArrowUp}{Tab}");
      expect(input).toHaveValue("/undo");
    });

    it("opens the model list on Enter and sends nothing", async () => {
      const onModelCommand = vi.fn(() => true);
      const { input, onSend } = setup({ onModelCommand });
      await userEvent.type(input, "/model{Enter}");
      expect(onModelCommand).toHaveBeenCalledOnce();
      expect(onSend).not.toHaveBeenCalled();
      expect(input).toHaveValue("");
    });

    it("runs from a partial command chosen in the palette", async () => {
      const onModelCommand = vi.fn(() => true);
      const { input, onSend } = setup({ onModelCommand });
      await userEvent.type(input, "/mo{Enter}");
      expect(onModelCommand).toHaveBeenCalledOnce();
      expect(onSend).not.toHaveBeenCalled();
      expect(input).toHaveValue("");
    });

    it("is dimmed while a turn is running", async () => {
      const onModelCommand = vi.fn(() => true);
      const { input } = setup({ onModelCommand, busy: true, onStop: vi.fn() });
      await userEvent.type(input, "/mo{Enter}");
      expect(screen.getByRole("option", { name: /\/model/i })).toHaveAttribute(
        "aria-disabled",
        "true",
      );
      expect(onModelCommand).not.toHaveBeenCalled();
    });

    it("runs from the send button too", async () => {
      const onModelCommand = vi.fn(() => true);
      const { input, button, onSend } = setup({ onModelCommand });
      await userEvent.type(input, "/model");
      await userEvent.click(button);
      expect(onModelCommand).toHaveBeenCalledOnce();
      expect(onSend).not.toHaveBeenCalled();
    });

    it("keeps arguments in the box and still sends nothing", async () => {
      const onModelCommand = vi.fn(() => true);
      const { input, onSend } = setup({ onModelCommand });
      await userEvent.type(input, "/model opus{Enter}");
      expect(onModelCommand).toHaveBeenCalledOnce();
      expect(onSend).not.toHaveBeenCalled();
      expect(input).toHaveValue("/model opus");
    });

    it("keeps the text, unsent, when the list cannot open", async () => {
      const { input, onSend } = setup({ onModelCommand: vi.fn(() => false) });
      await userEvent.type(input, "/model{Enter}");
      expect(onSend).not.toHaveBeenCalled();
      expect(input).toHaveValue("/model");
    });
  });

  describe("/export", () => {
    it("runs while a turn is running and sends nothing", async () => {
      const onExportCommand = vi.fn(() => true);
      const { input, onSend } = setup({ onExportCommand, busy: true, onStop: vi.fn() });
      await userEvent.type(input, "/ex{Enter}");
      expect(onExportCommand).toHaveBeenCalledOnce();
      expect(onSend).not.toHaveBeenCalled();
      expect(input).toHaveValue("");
    });

    it("is dimmed where the transcript cannot be exported", async () => {
      const { input, onSend } = setup();
      await userEvent.type(input, "/ex");
      expect(screen.getByRole("option", { name: /\/export/i })).toHaveAttribute(
        "aria-disabled",
        "true",
      );
      await userEvent.type(input, "{Enter}");
      expect(onSend).not.toHaveBeenCalled();
    });
  });

  describe("/compact", () => {
    it("compacts the session and sends nothing", async () => {
      const onCompactCommand = vi.fn(() => true);
      const { input, onSend } = setup({ onCompactCommand });
      await userEvent.type(input, "/compact{Enter}");
      expect(onCompactCommand).toHaveBeenCalledOnce();
      expect(onSend).not.toHaveBeenCalled();
      expect(input).toHaveValue("");
    });

    it("is dimmed while a turn runs", async () => {
      const onCompactCommand = vi.fn(() => true);
      const { input } = setup({ onCompactCommand, busy: true, onStop: vi.fn() });
      await userEvent.type(input, "/comp");
      expect(screen.getByRole("option", { name: /\/compact/i })).toHaveAttribute(
        "aria-disabled",
        "true",
      );
      await userEvent.type(input, "{Enter}");
      expect(onCompactCommand).not.toHaveBeenCalled();
    });
  });

  describe("/undo", () => {
    it("undoes the last message and sends nothing", async () => {
      const onUndoCommand = vi.fn(() => true);
      const { input, onSend } = setup({ onUndoCommand });
      await userEvent.type(input, "/undo{Enter}");
      expect(onUndoCommand).toHaveBeenCalledOnce();
      expect(onSend).not.toHaveBeenCalled();
      expect(input).toHaveValue("");
    });

    it("is dimmed and says why when the last message cannot be undone", async () => {
      const onUndoCommand = vi.fn(() => true);
      const { input } = setup({
        onUndoCommand,
        undoBlocked: "The agent already acted on this message: it changed files or ran commands",
      });
      await userEvent.type(input, "/und");
      expect(screen.getByRole("option", { name: /\/undo/i })).toHaveAttribute(
        "aria-disabled",
        "true",
      );
      await userEvent.type(input, "{Enter}");
      expect(onUndoCommand).not.toHaveBeenCalled();
      expect(screen.getByText(/already acted on this message/i)).toBeInTheDocument();
    });
  });

  describe("search", () => {
    const found: FoundSession = {
      id: "s9",
      project_id: "p2",
      project_name: "Other app",
      kind: "project",
      folder: null,
      title: "Fix the login bug",
      created_at: 1,
      updated_at: 2,
      running: false,
      model: null,
      approval_mode: "full_auto",
      pinned: false,
      archived: false,
    };
    beforeEach(() => {
      vi.spyOn(api, "projectFiles").mockResolvedValue({
        files: ["apps/web/src/login.tsx", "server/main.rs"],
        truncated: false,
      });
      vi.spyOn(api, "searchSessions").mockResolvedValue([found]);
    });

    it("opens from /search and from Ctrl+P, listing files and sessions together", async () => {
      const { input } = setup({ projectId: "p1" });
      await userEvent.type(input, "/search{Enter}");
      const box = await screen.findByRole("combobox", { name: /search files and sessions/i });
      await userEvent.type(box, "login");
      expect(await screen.findByRole("option", { name: /login\.tsx/ })).toBeInTheDocument();
      expect(await screen.findByRole("option", { name: /fix the login bug/i })).toBeInTheDocument();
      await waitFor(() => expect(api.searchSessions).toHaveBeenLastCalledWith("login", 20));
      await userEvent.keyboard("{Escape}");

      await userEvent.type(input, "{Control>}p{/Control}");
      expect(
        await screen.findByRole("combobox", { name: /search files and sessions/i }),
      ).toBeInTheDocument();
    });

    it("inserts a chosen file's path into the prompt", async () => {
      const { input, onSend } = setup({ projectId: "p1" });
      await userEvent.type(input, "fix");
      await userEvent.type(input, "{Control>}p{/Control}");
      await userEvent.type(await screen.findByRole("combobox"), "main");
      await userEvent.click(await screen.findByRole("option", { name: /main\.rs/ }));
      expect(input).toHaveValue("fix @server/main.rs ");
      expect(onSend).not.toHaveBeenCalled();
    });

    it("opens a chosen session", async () => {
      window.history.pushState(null, "", "/");
      const { input } = setup({ projectId: "p1" });
      await userEvent.type(input, "{Control>}p{/Control}");
      await userEvent.click(await screen.findByRole("option", { name: /fix the login bug/i }));
      expect(window.location.pathname).toBe("/projects/p2/sessions/s9");
      window.history.pushState(null, "", "/");
    });
  });

  describe("skills", () => {
    beforeEach(() => {
      vi.spyOn(api, "sessionSkills").mockResolvedValue([
        {
          id: "user:weekly-report",
          name: "weekly-report",
          description: "Write the weekly report",
          source: "user",
          path: "/home/a/.agents/skills/weekly-report",
          enabled: true,
          project_id: null,
          project: null,
        },
      ]);
    });

    it("lists the session's skills beside the commands, with their descriptions", async () => {
      const { input } = setup({ sessionId: "s1" });
      await userEvent.type(input, "/");
      const option = await screen.findByRole("option", { name: /\/weekly-report/ });
      expect(option).toHaveTextContent("Write the weekly report");
      expect(screen.getByRole("option", { name: /\/init/ })).toBeInTheDocument();
      expect(api.sessionSkills).toHaveBeenCalledWith("s1");
    });

    it("runs a chosen skill with the next message", async () => {
      const { input, onSend } = setup({ sessionId: "s1" });
      await userEvent.type(input, "/week");
      await userEvent.click(await screen.findByRole("option", { name: /\/weekly-report/ }));
      expect(onSend).not.toHaveBeenCalled();
      expect(input).toHaveValue("/weekly-report ");
      await userEvent.type(input, "for May{Enter}");
      expect(onSend).toHaveBeenCalledWith("for May", { skill: "weekly-report" });
      expect(input).toHaveValue("");
    });

    it("runs a skill typed alone", async () => {
      const { input, onSend } = setup({ sessionId: "s1" });
      await userEvent.type(input, "/weekly-report");
      await screen.findByRole("option", { name: /\/weekly-report/ });
      await userEvent.type(input, " {Enter}");
      expect(onSend).toHaveBeenCalledWith("", { skill: "weekly-report" });
    });

    it("does not list skills without a session", async () => {
      const { input } = setup();
      await userEvent.type(input, "/");
      expect(screen.queryByRole("option", { name: /weekly-report/ })).not.toBeInTheDocument();
      expect(api.sessionSkills).not.toHaveBeenCalled();
    });
  });

  describe("file mentions", () => {
    beforeEach(() => {
      vi.spyOn(api, "projectFiles").mockResolvedValue({
        files: ["apps/web/src/App.tsx", "docs/App.tsx", "server/main.rs"],
        truncated: false,
      });
    });

    it("lists matching files with their folders as the user types after @", async () => {
      const { input } = setup({ projectId: "p1" });
      await userEvent.type(input, "@app");
      expect(await screen.findAllByRole("option")).toHaveLength(2);
      expect(screen.getByText("apps/web/src")).toBeInTheDocument();
      expect(screen.getByText("docs")).toBeInTheDocument();
    });

    it("inserts the chosen path and sends it with the message", async () => {
      const { input, onSend } = setup({ projectId: "p1" });
      await userEvent.type(input, "fix @main");
      await userEvent.click(await screen.findByRole("option", { name: /main\.rs/ }));
      expect(input).toHaveValue("fix @server/main.rs ");
      await userEvent.type(input, "now{Enter}");
      expect(onSend).toHaveBeenCalledWith("fix @server/main.rs now");
    });

    it("picks with Enter instead of sending, and closes on Escape", async () => {
      const { input, onSend } = setup({ projectId: "p1" });
      await userEvent.type(input, "@main");
      await screen.findByRole("option");
      await userEvent.type(input, "{Enter}");
      expect(onSend).not.toHaveBeenCalled();
      expect(input).toHaveValue("@server/main.rs ");
      await userEvent.type(input, "@ap");
      await screen.findAllByRole("option");
      await userEvent.type(input, "{Escape}");
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    });

    it("does nothing special without a project", async () => {
      const { input } = setup();
      await userEvent.type(input, "@app");
      expect(api.projectFiles).not.toHaveBeenCalled();
    });
  });

  describe("quick answer", () => {
    it("is offered only where the session asks for it, off by default", () => {
      setup();
      expect(screen.queryByRole("button", { name: "Quick answer" })).toBeNull();
    });

    it("sends the next message as a quick answer, then turns itself off", async () => {
      const { input, onSend } = setup({ quickAnswer: true });
      const toggle = screen.getByRole("button", { name: "Quick answer" });
      expect(toggle).toHaveAttribute("aria-pressed", "false");

      await userEvent.click(toggle);
      expect(toggle).toHaveAttribute("aria-pressed", "true");
      await userEvent.type(input, "capital of France?{Enter}");

      expect(onSend).toHaveBeenLastCalledWith("capital of France?", { quickAnswer: true });
      expect(toggle).toHaveAttribute("aria-pressed", "false");
      await userEvent.type(input, "and of Spain?{Enter}");
      expect(onSend).toHaveBeenLastCalledWith("and of Spain?");
    });

    it("stays on when the message could not be sent", async () => {
      const onSend = vi.fn(() => false);
      const { input } = setup({ onSend, quickAnswer: true });
      const toggle = screen.getByRole("button", { name: "Quick answer" });
      await userEvent.click(toggle);
      await userEvent.type(input, "hi{Enter}");
      expect(toggle).toHaveAttribute("aria-pressed", "true");
    });

    it("explains itself in a tooltip", async () => {
      setup({ quickAnswer: true });
      await userEvent.hover(screen.getByRole("button", { name: "Quick answer" }));
      expect(await screen.findByRole("tooltip")).toHaveTextContent(/no tools/i);
    });
  });
});
