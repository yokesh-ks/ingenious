import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { api } from "@/api/client";
import type { FoundSession } from "@/api/types";
import ComposerSearch, { MAX_SEARCH_RESULTS, sessionPath } from "../../components/ComposerSearch";

function session(id: string, title: string, project: string | null): FoundSession {
  return {
    id,
    project_id: project,
    project_name: project ? `Project ${project}` : null,
    kind: project ? "project" : "chat",
    folder: null,
    title,
    created_at: 1,
    updated_at: 1,
    running: false,
    model: null,
    approval_mode: "full_auto",
    pinned: false,
    archived: false,
  };
}

function setup(files: string[] | null, sessions: FoundSession[]) {
  vi.spyOn(api, "searchSessions").mockResolvedValue(sessions);
  const onChooseFile = vi.fn();
  const onChooseSession = vi.fn();
  const onOpenChange = vi.fn();
  render(
    <ComposerSearch
      open
      onOpenChange={onOpenChange}
      files={files}
      onChooseFile={onChooseFile}
      onChooseSession={onChooseSession}
    />,
  );
  return { onChooseFile, onChooseSession, onOpenChange, box: screen.getByRole("combobox") };
}

describe("ComposerSearch", () => {
  it("lists a capped number of files and sessions however many there are", async () => {
    const files = Array.from({ length: 20_000 }, (_, i) => `src/file${i}.ts`);
    const sessions = Array.from({ length: MAX_SEARCH_RESULTS }, (_, i) =>
      session(`s${i}`, `Session ${i}`, "p1"),
    );
    const { box } = setup(files, sessions);
    await screen.findByRole("option", { name: /session 0/i });
    expect(screen.getAllByRole("option")).toHaveLength(2 * MAX_SEARCH_RESULTS);

    await userEvent.type(box, "file1999");
    const names = screen
      .getAllByRole("option")
      .map((o) => o.textContent)
      .filter((t) => t?.startsWith("file"));
    expect(names.length).toBeGreaterThan(0);
    expect(names.length).toBeLessThanOrEqual(MAX_SEARCH_RESULTS);
    expect(names.every((name) => name?.includes("file1999"))).toBe(true);
  });

  it("shows each session's project, or Chat, and hands back the choice", async () => {
    const chat = session("c1", "Plan a trip", null);
    const { onChooseSession, onOpenChange } = setup([], [session("s1", "Fix it", "p1"), chat]);
    expect(await screen.findByRole("option", { name: /fix it.*project p1/i })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("option", { name: /plan a trip.*chat/i }));
    expect(onChooseSession).toHaveBeenCalledWith(chat);
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it("hands back a chosen file", async () => {
    const { onChooseFile, box } = setup(["docs/README.md", "src/main.rs"], []);
    await userEvent.type(box, "readme");
    await userEvent.click(await screen.findByRole("option", { name: /README\.md/ }));
    expect(onChooseFile).toHaveBeenCalledWith("docs/README.md");
  });

  it("says when nothing matches", async () => {
    const { box } = setup(["src/main.rs"], []);
    await userEvent.type(box, "zzz");
    expect(await screen.findByText(/no files or sessions match/i)).toBeInTheDocument();
  });
});

describe("sessionPath", () => {
  it("opens a project's session in its project and a chat under chats", () => {
    expect(sessionPath(session("s1", "t", "p1"))).toBe("/projects/p1/sessions/s1");
    expect(sessionPath(session("c1", "t", null))).toBe("/chats/c1");
  });
});
