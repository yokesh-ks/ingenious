import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { SessionItem, ToolItem, TurnRecord } from "@/features/session/session-reducer";
import SessionView from "../../components/SessionView";

const conversation: SessionItem[] = [
  { id: "m0", role: "user", text: "hi" },
  { id: "m1", role: "assistant", text: "Hello there" },
];

describe("SessionView", () => {
  it("shows the empty state when there are no messages", () => {
    render(<SessionView messages={[]} running={false} error={null} />);
    expect(screen.getByText(/no messages yet/i)).toBeInTheDocument();
  });

  it("renders user and assistant messages in order", () => {
    render(<SessionView messages={conversation} running={false} error={null} />);
    const texts = screen.getAllByTestId("message-text").map((el) => el.textContent);
    expect(texts).toEqual(["hi", "Hello there"]);
  });

  it("renders assistant replies as Markdown and user text literally", () => {
    render(
      <SessionView
        messages={[
          { id: "u", role: "user", text: "**not bold**" },
          { id: "a", role: "assistant", text: "### Integration\n\nUses **two** parts." },
        ]}
        running={false}
        error={null}
      />,
    );
    expect(screen.getByRole("heading", { level: 3, name: "Integration" })).toBeInTheDocument();
    expect(screen.getByText("two").tagName).toBe("STRONG");
    expect(screen.getByText("**not bold**")).toBeInTheDocument();
  });

  it("names the images a user message carried", () => {
    const image = { media_type: "image/png", bytes: 8 };
    render(
      <SessionView
        messages={[
          { id: "u0", role: "user", text: "Like this", images: [{ name: "mockup.png", ...image }] },
          { id: "u1", role: "user", text: "", images: [{ name: "alone.png", ...image }] },
        ]}
        running={false}
        error={null}
      />,
    );
    const lists = screen.getAllByRole("list", { name: "Images sent" });
    expect(lists.map((list) => list.textContent)).toEqual(["mockup.png", "alone.png"]);
    // A message of images alone shows no empty bubble.
    const texts = screen.getAllByTestId("message-text").map((el) => el.textContent);
    expect(texts).toEqual(["Like this"]);
  });

  it("shows a thinking indicator while waiting for the first token", () => {
    render(<SessionView messages={conversation.slice(0, 1)} running error={null} />);
    expect(screen.getByRole("status")).toHaveTextContent(/thinking/i);
  });

  it("hides the thinking indicator once the reply is streaming", () => {
    render(<SessionView messages={conversation} running error={null} />);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("renders tool calls inline between messages", async () => {
    render(
      <SessionView
        messages={[
          ...conversation,
          {
            id: "m2",
            role: "tool",
            callId: "t1",
            name: "read_file",
            args: { path: "README.md" },
            status: "done",
            output: "# Ingenious",
            lines: [],
            hiddenLines: 0,
            exitCode: null,
            approval: null,
            question: null,
            todos: null,
            meta: null,
          },
        ]}
        running={false}
        error={null}
      />,
    );
    // The call sits in a closed group, as a row under its title.
    await userEvent.click(screen.getByRole("button", { name: "Read files" }));
    await userEvent.click(screen.getByRole("button", { name: "Read · README.md" }));
    expect(screen.getByRole("figure", { name: "README.md" })).toHaveTextContent("# Ingenious");
  });

  it("shows the thinking indicator after a tool finishes mid-turn", () => {
    render(
      <SessionView
        messages={[
          conversation[0],
          {
            id: "m1",
            role: "tool",
            callId: "t1",
            name: "list_directory",
            args: {},
            status: "done",
            output: "a",
            lines: [],
            hiddenLines: 0,
            exitCode: null,
            approval: null,
            question: null,
            todos: null,
            meta: null,
          },
        ]}
        running
        error={null}
      />,
    );
    expect(screen.getByRole("status")).toHaveTextContent(/thinking/i);
  });

  it("passes a question card's answers up with its call id", async () => {
    const onAnswerQuestion = vi.fn();
    render(
      <SessionView
        messages={[
          conversation[0],
          {
            id: "m1",
            role: "tool",
            callId: "q1",
            name: "ask_user_question",
            args: {},
            status: "running",
            output: null,
            lines: [],
            hiddenLines: 0,
            exitCode: null,
            approval: null,
            meta: null,
            question: {
              questions: [
                { id: "go", question: "Go on?", header: null, options: [], multi_select: false },
              ],
              answers: null,
              status: "pending",
            },
            todos: null,
          },
        ]}
        running
        error={null}
        onAnswerQuestion={onAnswerQuestion}
      />,
    );
    // The turn waits on the user, not the model.
    expect(screen.queryByText(/thinking/i)).not.toBeInTheDocument();
    await userEvent.type(screen.getByRole("textbox", { name: "Other answer" }), "yes");
    await userEvent.click(screen.getByRole("button", { name: "Submit answers" }));
    expect(onAnswerQuestion).toHaveBeenCalledWith("q1", [
      { id: "go", selected: [], custom: "yes" },
    ]);
  });

  it("offers to load earlier messages when older events exist", async () => {
    const onLoadOlder = vi.fn();
    const { rerender } = render(
      <SessionView
        messages={conversation}
        running={false}
        error={null}
        hasOlder
        onLoadOlder={onLoadOlder}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Load earlier messages" }));
    expect(onLoadOlder).toHaveBeenCalled();
    rerender(
      <SessionView
        messages={conversation}
        running={false}
        error={null}
        hasOlder
        loadingOlder
        onLoadOlder={onLoadOlder}
      />,
    );
    expect(screen.getByRole("button", { name: /Loading earlier messages/ })).toBeDisabled();
    rerender(<SessionView messages={conversation} running={false} error={null} />);
    expect(screen.queryByRole("button", { name: /earlier messages/ })).not.toBeInTheDocument();
  });

  it("shows a running turn's rows directly and its status below them", () => {
    render(
      <SessionView
        messages={[
          conversation[0],
          {
            id: "m1",
            role: "tool",
            callId: "t1",
            name: "bash",
            args: { command: "ls", description: "List files" },
            status: "running",
            output: null,
            lines: [],
            hiddenLines: 0,
            exitCode: null,
            approval: null,
            meta: null,
            question: null,
            todos: null,
          },
        ]}
        turns={[
          {
            turn: 1,
            start: 1,
            startedAt: null,
            endedAt: null,
            status: "running",
            failure: null,
            steps: 0,
            usage: null,
          },
        ]}
        running
        error={null}
      />,
    );
    expect(screen.getByRole("button", { name: "Bash · List files" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Running commands" })).not.toBeInTheDocument();
    // One status line: the turn's, not the generic one.
    expect(screen.getByRole("status")).toHaveTextContent(/^Deep diving/);
    expect(screen.queryByText(/thinking/i)).not.toBeInTheDocument();
  });

  describe("a finished turn", () => {
    function toolItem(id: string, name: string, args: ToolItem["args"]): ToolItem {
      return {
        id,
        role: "tool",
        callId: id,
        name,
        args,
        status: "done",
        output: "",
        lines: [],
        hiddenLines: 0,
        exitCode: 0,
        approval: null,
        meta: null,
        question: null,
        todos: null,
      };
    }
    const work: SessionItem[] = [
      { id: "m0", role: "user", text: "look around" },
      toolItem("m1", "bash", { command: "ls", description: "List files" }),
      toolItem("m2", "read", { file_path: "/p/README.md" }),
      { id: "m3", role: "assistant", text: "Found the README." },
      toolItem("m4", "bash", { command: "git log", description: "Show history" }),
      { id: "m5", role: "assistant", text: "All done." },
    ];
    const record = (status: TurnRecord["status"]): TurnRecord => ({
      turn: 1,
      start: 1,
      startedAt: 1_000,
      endedAt: 18_000,
      status,
      failure: status === "failed" ? { code: "PROVIDER_ERROR", message: "rate limited" } : null,
      steps: 2,
      usage: null,
    });

    it("folds under one title naming its work and opens to one row per call", async () => {
      render(
        <SessionView messages={work} turns={[record("completed")]} running={false} error={null} />,
      );
      const control = screen.getByRole("button", {
        name: "Ran commands and read files · Completed in 17s",
      });
      expect(control).toHaveAttribute("aria-expanded", "false");
      expect(screen.queryByRole("button", { name: "Bash · List files" })).not.toBeInTheDocument();
      // The replies stay visible while the work is folded.
      expect(screen.getByText("Found the README.")).toBeInTheDocument();
      expect(screen.getByText("All done.")).toBeInTheDocument();

      await userEvent.click(control);
      expect(control).toHaveAttribute("aria-expanded", "true");
      expect(screen.getByRole("button", { name: "Bash · List files" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Read · README.md" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Bash · Show history" })).toBeInTheDocument();
      // No second title per group.
      expect(screen.queryByRole("button", { name: "Ran commands" })).not.toBeInTheDocument();
    });

    it("stays open with its error when it failed", () => {
      render(
        <SessionView
          messages={work.slice(0, 3)}
          turns={[record("failed")]}
          running={false}
          error="rate limited"
        />,
      );
      expect(screen.getByTestId("turn-title")).toHaveTextContent("Ran commands and read files");
      expect(screen.getByText("Failed")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Bash · List files" })).toBeInTheDocument();
      expect(screen.getByRole("alert")).toHaveTextContent("rate limited");
    });
  });

  it("ends a failed turn with its reason once, not again as an alert", () => {
    render(
      <SessionView
        messages={[conversation[0]]}
        turns={[
          {
            turn: 1,
            start: 1,
            startedAt: null,
            endedAt: null,
            status: "failed",
            failure: { code: "PROVIDER_ERROR", message: "rate limited" },
            steps: 0,
            usage: null,
          },
        ]}
        running={false}
        error="rate limited"
      />,
    );
    expect(screen.getByText("Failed")).toBeInTheDocument();
    const alerts = screen.getAllByRole("alert");
    expect(alerts).toHaveLength(1);
    expect(alerts[0]).toHaveTextContent("This turn failed rate limited");
    expect(alerts[0]).toHaveTextContent("PROVIDER_ERROR");
  });

  it("puts the footer under a finished turn's last reply only", () => {
    render(
      <SessionView
        messages={[
          { id: "m0", role: "user", text: "hi", at: new Date().setHours(9, 15) },
          { id: "m1", role: "assistant", text: "First." },
          { id: "m2", role: "assistant", text: "Second." },
        ]}
        turns={[
          {
            turn: 1,
            start: 1,
            startedAt: 1_000,
            endedAt: new Date().setHours(14, 34),
            status: "completed",
            failure: null,
            steps: 2,
            usage: { input: 50_000, output: 900, cache_read: 9_000, cache_write: 0 },
          },
        ]}
        running={false}
        error={null}
      />,
    );
    expect(screen.getAllByRole("button", { name: "Copy reply" })).toHaveLength(1);
    expect(screen.getByText("Usage 59.9K tok")).toBeInTheDocument();
    expect(screen.getByText("14:34")).toBeInTheDocument();
    // The user's message shows when it was sent, with its own Copy.
    expect(screen.getByText("09:15")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy message" })).toBeInTheDocument();
  });

  it("shows notices such as an interrupted turn", () => {
    render(
      <SessionView
        messages={[...conversation, { id: "m2", role: "notice", text: "Turn interrupted" }]}
        running={false}
        error={null}
      />,
    );
    expect(screen.getByText("Turn interrupted")).toBeInTheDocument();
  });

  it("shows an error alert", () => {
    render(<SessionView messages={conversation} running={false} error="no key" />);
    expect(screen.getByRole("alert")).toHaveTextContent("no key");
  });

  it("shows an error even before any message exists", () => {
    render(<SessionView messages={[]} running={false} error="offline" />);
    expect(screen.getByRole("alert")).toHaveTextContent("offline");
  });

  it("offers Undo on the last typed message and runs it", async () => {
    const onUndo = vi.fn(() => true);
    render(
      <SessionView
        messages={[...conversation, { id: "m2", role: "user", text: "oops" }]}
        running={false}
        error={null}
        undo={{ messageId: "m2", reason: null }}
        onUndo={onUndo}
      />,
    );
    const buttons = screen.getAllByRole("button", { name: "Undo message" });
    expect(buttons).toHaveLength(1);
    await userEvent.click(buttons[0]);
    expect(onUndo).toHaveBeenCalledOnce();
  });

  it("says why the last message cannot be undone and does not undo it", async () => {
    const onUndo = vi.fn(() => true);
    const reason = "The agent already acted on this message: it changed files or ran commands";
    render(
      <SessionView
        messages={conversation}
        running={false}
        error={null}
        undo={{ messageId: "m0", reason }}
        onUndo={onUndo}
      />,
    );
    const button = screen.getByRole("button", { name: "Undo message" });
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(button).toHaveAttribute("title", reason);
    await userEvent.click(button);
    expect(onUndo).not.toHaveBeenCalled();
  });
});
