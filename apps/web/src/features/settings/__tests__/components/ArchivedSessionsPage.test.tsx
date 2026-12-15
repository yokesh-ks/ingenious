import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Session } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import ArchivedSessionsPage from "../../components/ArchivedSessionsPage";

afterEach(() => vi.unstubAllGlobals());

function chat(id: string, title: string, archived: boolean): Session {
  return {
    id,
    project_id: null,
    kind: "chat",
    folder: `/data/chats/${id}`,
    title,
    created_at: 1,
    updated_at: 1,
    running: false,
    model: null,
    approval_mode: "ask",
    pinned: false,
    archived,
  };
}

describe("ArchivedSessionsPage", () => {
  it("lists archived chats in a Chats group and restores one", async () => {
    const fetch = fakeFetch({
      "GET /api/projects": [],
      "GET /api/chats": [chat("c1", "Old notes", true), chat("c2", "Live", false)],
      "PATCH /api/sessions/c1": chat("c1", "Old notes", false),
    });
    render(<ArchivedSessionsPage />);

    expect(await screen.findByText("Old notes")).toBeInTheDocument();
    expect(screen.getByText("Chats")).toBeInTheDocument();
    expect(screen.queryByText("Live")).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: /restore/i }));

    await waitFor(() => expect(screen.queryByText("Old notes")).toBeNull());
    expect(fetch).toHaveBeenCalledWith(
      "/api/sessions/c1",
      expect.objectContaining({ method: "PATCH", body: JSON.stringify({ archived: false }) }),
    );
  });

  it("warns that deleting a chat deletes its files", async () => {
    fakeFetch({ "GET /api/projects": [], "GET /api/chats": [chat("c1", "Old notes", true)] });
    const confirm = vi.fn(() => false);
    vi.stubGlobal("confirm", confirm);
    render(<ArchivedSessionsPage />);

    await userEvent.click(await screen.findByRole("button", { name: /delete/i }));

    expect(confirm).toHaveBeenCalledWith(expect.stringContaining("every file in it"));
  });
});
