import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Skill } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import SkillsSection from "../../components/SkillsSection";

afterEach(() => vi.unstubAllGlobals());

const skill = (over: Partial<Skill>): Skill => ({
  id: "user:notes",
  name: "notes",
  description: "Take meeting notes",
  source: "user",
  path: "/home/a/.agents/skills/notes",
  enabled: true,
  project_id: null,
  project: null,
  ...over,
});

const notes = skill({});
const release = skill({
  id: "project:p1:release",
  name: "release",
  description: "Cut a release",
  source: "project",
  path: "/code/app/.agents/skills/release",
  project_id: "p1",
  project: "app",
});
const slides = skill({
  id: "built_in:slides",
  name: "slides",
  description: "Make a slide deck",
  source: "built_in",
  path: "/opt/ingenious/skills/slides",
});

describe("SkillsSection", () => {
  it("lists each skill with its source and description", async () => {
    fakeFetch({ "GET /api/skills": [notes, release, slides] });
    render(<SkillsSection />);
    const items = await screen.findAllByRole("listitem");
    expect(items).toHaveLength(3);
    expect(items[0]).toHaveTextContent("notes");
    expect(items[0]).toHaveTextContent("User");
    expect(items[0]).toHaveTextContent("Take meeting notes");
    expect(items[1]).toHaveTextContent("Project · app");
    expect(items[2]).toHaveTextContent("Built-in");
  });

  it("turns a skill off", async () => {
    const fetch = fakeFetch({
      "GET /api/skills": [notes],
      "PATCH /api/skills/user%3Anotes": { ...notes, enabled: false },
    });
    render(<SkillsSection />);
    const toggle = await screen.findByRole("switch", { name: /use the notes skill/i });
    expect(toggle).toBeChecked();
    await userEvent.click(toggle);
    await waitFor(() => expect(toggle).not.toBeChecked());
    expect(fetch).toHaveBeenCalledWith(
      "/api/skills/user%3Anotes",
      expect.objectContaining({ method: "PATCH", body: JSON.stringify({ enabled: false }) }),
    );
  });

  it("opens a skill's files", async () => {
    fakeFetch({
      "GET /api/skills": [notes],
      "GET /api/skills/user%3Anotes/files": {
        files: ["SKILL.md", "scripts/run.sh"],
        truncated: false,
      },
      "GET /api/skills/user%3Anotes/file": (_init: unknown, url: URL) => ({
        body: {
          path: url.searchParams.get("path"),
          content:
            url.searchParams.get("path") === "SKILL.md" ? "# Notes\n\nTake notes." : "echo hi\n",
        },
      }),
    });
    render(<SkillsSection />);
    await userEvent.click(await screen.findByRole("button", { name: "Open" }));
    const files = await screen.findByRole("region", { name: /files of the notes skill/i });
    expect(await within(files).findByText("Take notes.")).toBeInTheDocument();
    await userEvent.click(within(files).getByRole("tab", { name: "scripts/run.sh" }));
    await waitFor(() => expect(files).toHaveTextContent("echo hi"));
  });

  it("asks before deleting a skill, and offers no delete for a built-in one", async () => {
    const fetch = fakeFetch({
      "GET /api/skills": [notes, slides],
      "DELETE /api/skills/user%3Anotes": null,
    });
    render(<SkillsSection />);
    await screen.findAllByRole("listitem");
    expect(screen.queryByRole("button", { name: /delete the slides skill/i })).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: /delete the notes skill/i }));
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent(/can't be undone/);
    expect(fetch).not.toHaveBeenCalledWith(
      "/api/skills/user%3Anotes",
      expect.objectContaining({ method: "DELETE" }),
    );
    await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(1));
    expect(fetch).toHaveBeenCalledWith(
      "/api/skills/user%3Anotes",
      expect.objectContaining({ method: "DELETE" }),
    );
  });
});
