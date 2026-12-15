import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { HelperRun, ToolItem } from "@/features/session/session-reducer";
import ChatRow from "../../../components/ChatRow";
import HelperCalls from "../../../components/cards/HelperCalls";

const helper: HelperRun = {
  name: "Helper 2",
  calls: [
    {
      callId: "g1",
      name: "glob",
      args: { pattern: "*.txt" },
      status: "done",
      output: "a.txt",
    },
    {
      callId: "b1",
      name: "bash",
      args: { command: "cat nope" },
      status: "error",
      output: "no such file",
    },
    {
      callId: "r1",
      name: "read",
      args: { file_path: "a.txt" },
      status: "running",
      output: null,
    },
  ],
};

describe("HelperCalls", () => {
  it("names the helper on each call and shows each result", () => {
    render(<HelperCalls helper={helper} />);
    const list = screen.getByRole("list", { name: "Helper 2 calls" });
    const items = within(list).getAllByRole("listitem");
    expect(items).toHaveLength(3);
    expect(items[0]).toHaveTextContent("Helper 2 · Glob · *.txt");
    expect(items[0]).toHaveTextContent("a.txt");
    expect(items[1]).toHaveTextContent("Helper 2 · Bash · cat nope");
    expect(within(items[1]).getByText("no such file")).toHaveClass("text-destructive");
    expect(within(items[2]).getByRole("status")).toHaveTextContent("Running…");
  });

  it("shows nothing for a helper that made no calls", () => {
    const { container } = render(<HelperCalls helper={{ name: "Helper 1", calls: [] }} />);
    expect(container).toBeEmptyDOMElement();
  });
});

describe("a subagent row", () => {
  const tool: ToolItem = {
    id: "m1",
    role: "tool",
    callId: "h1",
    name: "subagent",
    args: { task: "look around" },
    status: "done",
    output: "Subagent completed:\nsaw a.txt",
    lines: [],
    hiddenLines: 0,
    exitCode: null,
    approval: null,
    meta: { helper: "Helper 2", task: "look around" },
    question: null,
    todos: null,
    helper,
  };

  it("is named after its helper", () => {
    render(<ChatRow item={tool} />);
    expect(screen.getByRole("button", { name: "Helper 2 · look around" })).toBeInTheDocument();
  });
});
