import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import SessionView from "@/features/session/components/SessionView";
import type { ToolItem } from "@/features/session/session-reducer";
import { OpenFileContext } from "@/lib/open-file";
import ResultFileCards from "../../../components/cards/ResultFileCard";
import type { ChatTurn } from "../../../model/build-chat";
import { presentedFiles } from "../../../model/presented-files";

function present(overrides: Partial<ToolItem> = {}): ToolItem {
  return {
    id: "m1",
    role: "tool",
    callId: "t1",
    name: "present_files",
    args: { paths: ["out/report.csv", "notes.md"] },
    status: "done",
    output: "Presented 2 files to the user: out/report.csv, notes.md",
    lines: [],
    hiddenLines: 0,
    exitCode: null,
    approval: null,
    meta: {
      files: [
        { path: "out/report.csv", name: "report.csv" },
        { path: "notes.md", name: "notes.md" },
      ],
    },
    question: null,
    todos: null,
    ...overrides,
  };
}

function turnWith(items: ToolItem[]): ChatTurn {
  return {
    kind: "turn",
    turn: 1,
    status: "completed",
    startedAt: null,
    durationMs: null,
    collapsible: true,
    title: "Called tools",
    activity: "tools",
    failure: null,
    endedAt: null,
    usage: null,
    nodes: [
      {
        kind: "group",
        id: "g",
        items,
        activity: "tools",
        title: "Called tools",
        running: false,
        waiting: false,
      },
    ],
  };
}

describe("presentedFiles", () => {
  it("collects each presented file once, skipping failed calls and other tools", () => {
    const files = presentedFiles(
      turnWith([
        present(),
        present({
          id: "m2",
          callId: "t2",
          meta: { files: [{ path: "notes.md", name: "notes.md" }] },
        }),
        present({ id: "m3", callId: "t3", status: "error", meta: null }),
        present({ id: "m4", callId: "t4", name: "read", meta: { files: [] } }),
      ]),
    );
    expect(files.map((f) => f.path)).toEqual(["out/report.csv", "notes.md"]);
  });
});

describe("ResultFileCards", () => {
  it("shows each file's name and type, and opens its tab when chosen", async () => {
    const openFile = vi.fn();
    render(
      <OpenFileContext.Provider value={openFile}>
        <ResultFileCards
          files={[
            { path: "out/report.csv", name: "report.csv" },
            { path: "notes.md", name: "notes.md" },
          ]}
        />
      </OpenFileContext.Provider>,
    );
    const list = screen.getByRole("list", { name: "Result files" });
    const card = within(list).getByRole("button", { name: "Open report.csv" });
    expect(card).toHaveTextContent("report.csv");
    expect(card).toHaveTextContent("CSV file");
    expect(card.querySelector("svg")).not.toBeNull();

    await userEvent.click(card);
    expect(openFile).toHaveBeenCalledWith({ path: "out/report.csv" });
  });

  it("shows nothing when no file was presented", () => {
    const { container } = render(<ResultFileCards files={[]} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("sits under the reply of the turn that presented the files", async () => {
    const openFile = vi.fn();
    render(
      <OpenFileContext.Provider value={openFile}>
        <SessionView
          messages={[
            { id: "m0", role: "user", text: "make a report" },
            present(),
            { id: "m5", role: "assistant", text: "Here is the report." },
          ]}
          turns={[
            {
              turn: 1,
              start: 1,
              startedAt: null,
              endedAt: null,
              status: "completed",
              failure: null,
              steps: 2,
              usage: null,
            },
          ]}
          running={false}
          error={null}
        />
      </OpenFileContext.Provider>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Open notes.md" }));
    expect(openFile).toHaveBeenCalledWith({ path: "notes.md" });
  });
});
