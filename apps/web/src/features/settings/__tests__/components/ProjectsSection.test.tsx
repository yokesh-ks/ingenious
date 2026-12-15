import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import ProjectsSection from "../../components/ProjectsSection";

afterEach(() => vi.unstubAllGlobals());

const now = Date.now();
const kept = { id: "p1", name: "ingenious", path: "/code/ingenious", last_opened_at: now };
const gone = { id: "p2", name: "old", path: "/code/old", last_opened_at: now - 86_400_000 };

describe("ProjectsSection", () => {
  it("lists every project with its path and last opened time, and marks a missing folder", async () => {
    const fetch = fakeFetch({
      "GET /api/projects": [
        { ...kept, missing: false },
        { ...gone, missing: true },
      ],
    });
    render(<ProjectsSection />);

    const items = await screen.findAllByRole("listitem");
    expect(items).toHaveLength(2);
    expect(items[0]).toHaveTextContent("ingenious");
    expect(items[0]).toHaveTextContent("/code/ingenious");
    expect(items[0]).toHaveTextContent(/Last opened less than a minute ago/);
    expect(items[0]).not.toHaveTextContent("Folder missing");
    expect(items[1]).toHaveTextContent("Folder missing");
    expect(items[1]).toHaveTextContent("1 day ago");
    // It asks for all projects, not just the recent ones.
    expect(String(fetch.mock.calls[0][0])).toBe("/api/projects?all=true");
  });

  it("opens a project from its row, but not one whose folder is gone", async () => {
    fakeFetch({
      "GET /api/projects": [
        { ...kept, missing: false },
        { ...gone, missing: true },
      ],
    });
    render(<ProjectsSection />);

    const buttons = await screen.findAllByRole("button", { name: "Open" });
    expect(buttons[1]).toBeDisabled();
    await userEvent.click(buttons[0]);
    expect(window.location.pathname).toBe("/projects/p1");
  });

  it("says when there are no projects and when loading fails", async () => {
    fakeFetch({ "GET /api/projects": [] });
    const { unmount } = render(<ProjectsSection />);
    expect(await screen.findByText("No projects yet.")).toBeInTheDocument();
    unmount();

    fakeFetch({ "GET /api/projects": () => ({ status: 500, body: { error: "boom" } }) });
    render(<ProjectsSection />);
    expect(await screen.findByText(/boom|500|failed/i)).toBeInTheDocument();
  });

  it("turns network access on for one project", async () => {
    const fetch = fakeFetch({
      "GET /api/projects": [{ ...kept, missing: false, allow_network: false }],
      "PUT /api/projects/p1/network": { ...kept, missing: false, allow_network: true },
    });
    render(<ProjectsSection />);

    const toggle = await screen.findByRole("switch", {
      name: "Allow network access in ingenious",
    });
    expect(toggle).not.toBeChecked();
    await userEvent.click(toggle);

    expect(await screen.findByRole("switch", { checked: true })).toBeInTheDocument();
    const put = fetch.mock.calls.find(([, init]) => init?.method === "PUT");
    expect(JSON.parse(String(put?.[1]?.body))).toEqual({ allow: true });
  });
});
