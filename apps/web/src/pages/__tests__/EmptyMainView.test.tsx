import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import EmptyMainView from "../EmptyMainView";

beforeEach(() => localStorage.clear());
afterEach(() => vi.unstubAllGlobals());

const firstRun = {
  "GET /api/prerequisites": [{ kind: "git", ok: true, detail: "git version 2.43.0" }],
  "GET /api/settings/providers": [],
  "GET /api/projects": [],
};

describe("EmptyMainView", () => {
  it("shows the first-run guide when something is missing", async () => {
    fakeFetch(firstRun);
    render(<EmptyMainView />);
    expect(
      await screen.findByRole("heading", { name: "Get ready for your first task" }),
    ).toBeInTheDocument();
  });

  it("keeps the guide away once dismissed, even after a reload", async () => {
    fakeFetch(firstRun);
    const { unmount } = render(<EmptyMainView />);
    await userEvent.click(await screen.findByRole("button", { name: "Dismiss guide" }));
    expect(screen.getByText("Select a project or open a folder to get started.")).toBeVisible();
    unmount();

    // As on the next visit: nothing is set up still, yet the guide stays away.
    const fetch = fakeFetch(firstRun);
    render(<EmptyMainView />);
    expect(screen.getByText("Select a project or open a folder to get started.")).toBeVisible();
    expect(screen.queryByRole("heading", { name: "Get ready for your first task" })).toBeNull();
    expect(fetch).not.toHaveBeenCalled();
  });
});
