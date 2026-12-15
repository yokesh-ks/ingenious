import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Skill, SkillVersion } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import SkillsSection from "../../components/SkillsSection";

afterEach(() => vi.unstubAllGlobals());

const notes: Skill = {
  id: "user:notes",
  name: "notes",
  description: "Take meeting notes",
  source: "user",
  path: "/home/a/.agents/skills/notes",
  enabled: true,
  project_id: null,
  project: null,
};

const version = (over: Partial<SkillVersion>): SkillVersion => ({
  id: "1",
  saved_at: Date.UTC(2026, 10, 1, 9),
  session_id: null,
  session_title: null,
  restored_from: null,
  ...over,
});

const original = version({ id: "1" });
const table = version({
  id: "2",
  saved_at: Date.UTC(2026, 10, 2, 9),
  session_id: "s1",
  session_title: "Weekly sync notes",
});
const list = version({
  id: "3",
  saved_at: Date.UTC(2026, 10, 3, 9),
  session_id: "s2",
  session_title: "Planning",
});

const diffs: Record<string, string> = {
  "3:2": "--- a/notes/SKILL.md\n+++ b/notes/SKILL.md\n@@ -1 +1 @@\n-Use a table.\n+Use a list.\n",
  "3:1": "--- a/notes/SKILL.md\n+++ b/notes/SKILL.md\n@@ -1 +1 @@\n-Do it.\n+Use a list.\n",
  "2:1": "--- a/notes/SKILL.md\n+++ b/notes/SKILL.md\n@@ -1 +1 @@\n-Do it.\n+Use a table.\n",
};
const previous: Record<string, string | null> = { "1": null, "2": "1", "3": "2", "4": "3" };

function detail(_init: unknown, url: URL) {
  const id = url.pathname.split("/").pop() ?? "";
  const against = url.searchParams.get("against") ?? previous[id];
  return {
    body: {
      version: [original, table, list].find((v) => v.id === id) ?? version({ id }),
      files: [],
      compared_with: against,
      diff: diffs[`${id}:${against}`] ?? "",
    },
  };
}

async function openVersions() {
  await userEvent.click(await screen.findByRole("button", { name: "Versions of the notes skill" }));
  return screen.findByRole("region", { name: "Versions of the notes skill" });
}

describe("SkillVersions", () => {
  it("lists a skill's versions with their date and session, newest first", async () => {
    fakeFetch({
      "GET /api/skills": [notes],
      "GET /api/skills/user%3Anotes/versions": [original, table, list],
      "GET /api/skills/user%3Anotes/versions/3": detail,
    });
    render(<SkillsSection />);
    const panel = await openVersions();
    const rows = await within(panel).findAllByRole("listitem");
    expect(rows).toHaveLength(3);
    expect(rows[0]).toHaveTextContent("Planning");
    expect(rows[0]).toHaveTextContent("Current");
    expect(rows[0]).toHaveTextContent(new Date(list.saved_at).getFullYear().toString());
    expect(rows[1]).toHaveTextContent("Weekly sync notes");
    expect(rows[2]).toHaveTextContent("Original");
    expect(within(rows[0]).queryByRole("button", { name: /restore/i })).not.toBeInTheDocument();
    // The current version shows what changed from the one before it.
    expect(await within(panel).findByText("+Use a list.")).toBeInTheDocument();
    expect(within(panel).getByText("-Use a table.")).toBeInTheDocument();
  });

  it("compares two versions", async () => {
    const fetch = fakeFetch({
      "GET /api/skills": [notes],
      "GET /api/skills/user%3Anotes/versions": [original, table, list],
      "GET /api/skills/user%3Anotes/versions/3": detail,
    });
    render(<SkillsSection />);
    const panel = await openVersions();
    await within(panel).findByText("-Use a table.");
    await userEvent.selectOptions(within(panel).getByLabelText("Compare with"), "1");
    expect(await within(panel).findByText("-Do it.")).toBeInTheDocument();
    expect(fetch.mock.calls.map(([url]) => url)).toContain(
      "/api/skills/user%3Anotes/versions/3?against=1",
    );
  });

  it("restores an earlier version as a new current one", async () => {
    const restored = version({
      id: "4",
      saved_at: Date.UTC(2026, 10, 4, 9),
      restored_from: "1",
    });
    let versions = [original, table, list];
    const fetch = fakeFetch({
      "GET /api/skills": [notes],
      "GET /api/skills/user%3Anotes/versions": () => ({ body: versions }),
      "GET /api/skills/user%3Anotes/versions/3": detail,
      "GET /api/skills/user%3Anotes/versions/4": detail,
      "POST /api/skills/user%3Anotes/versions/1/restore": () => {
        versions = [...versions, restored];
        return { body: restored };
      },
    });
    render(<SkillsSection />);
    const panel = await openVersions();
    const rows = await within(panel).findAllByRole("listitem");
    await userEvent.click(within(rows[2]).getByRole("button", { name: /restore/i }));
    expect(fetch).toHaveBeenCalledWith(
      "/api/skills/user%3Anotes/versions/1/restore",
      expect.objectContaining({ method: "POST" }),
    );
    await waitFor(() => expect(within(panel).getAllByRole("listitem")).toHaveLength(4));
    const after = within(panel).getAllByRole("listitem");
    expect(after[0]).toHaveTextContent("Restored from");
    expect(after[0]).toHaveTextContent("Current");
    // The versions before it are all still there.
    expect(after[3]).toHaveTextContent("Original");
  });

  it("offers no versions for a built-in skill", async () => {
    fakeFetch({ "GET /api/skills": [{ ...notes, id: "built_in:notes", source: "built_in" }] });
    render(<SkillsSection />);
    await screen.findByRole("listitem");
    expect(screen.queryByRole("button", { name: /versions of/i })).not.toBeInTheDocument();
  });
});
