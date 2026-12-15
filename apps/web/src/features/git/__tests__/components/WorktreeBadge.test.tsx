import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import WorktreeBadge from "../../components/WorktreeBadge";

afterEach(() => vi.unstubAllGlobals());

const worktree = { path: "/data/worktrees/s1", branch: "ingenious/s1", removed: false };

describe("WorktreeBadge", () => {
  it("shows the worktree's path", () => {
    render(<WorktreeBadge sessionId="s1" worktree={worktree} />);
    expect(screen.getByRole("group", { name: "Worktree" })).toHaveTextContent("/data/worktrees/s1");
  });

  it("opens the worktree in the file manager through the session's folder", async () => {
    const fetch = fakeFetch({ "POST /api/sessions/s1/open-in": {} });
    render(<WorktreeBadge sessionId="s1" worktree={worktree} />);
    await userEvent.click(screen.getByRole("button", { name: /show the worktree in/i }));
    await waitFor(() => expect(fetch).toHaveBeenCalled());
    const [url, init] = fetch.mock.calls[0];
    expect(String(url)).toBe("/api/sessions/s1/open-in");
    expect(JSON.parse(String(init?.body))).toMatchObject({ app: "file_manager" });
  });

  it("says when the worktree was removed, with nothing to open", () => {
    render(<WorktreeBadge sessionId="s1" worktree={{ ...worktree, removed: true }} />);
    expect(screen.getByRole("group", { name: "Worktree" })).toHaveTextContent(
      "Worktree removed (branch ingenious/s1)",
    );
    expect(screen.queryByRole("button")).toBeNull();
  });
});
